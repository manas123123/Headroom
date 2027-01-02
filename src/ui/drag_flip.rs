use gpui::{
    AnyElement, App, Bounds, DispatchPhase, Element, ElementId, GlobalElementId,
    InspectorElementId, IntoElement, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, ScrollHandle, Size, Window, point, px,
};
use std::{cell::RefCell, collections::HashMap, rc::Rc, time::Instant};

/// Cubic-Bezier easing curve matching CSS `cubic-bezier(x1, y1, x2, y2)` with zero allocations.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CubicBezier(pub f32, pub f32, pub f32, pub f32);

impl CubicBezier {
    #[inline]
    fn sample_x(&self, t: f32) -> f32 {
        let u = 1.0 - t;
        3.0 * u * u * t * self.0 + 3.0 * u * t * t * self.2 + t * t * t
    }

    #[inline]
    fn sample_dx(&self, t: f32) -> f32 {
        let u = 1.0 - t;
        3.0 * u * u * self.0 + 6.0 * u * t * (self.2 - self.0) + 3.0 * t * t * (1.0 - self.2)
    }

    #[inline]
    fn sample_y(&self, t: f32) -> f32 {
        let u = 1.0 - t;
        3.0 * u * u * t * self.1 + 3.0 * u * t * t * self.3 + t * t * t
    }

    /// Evaluates the easing curve for normalized progress `x` in `[0.0, 1.0]`.
    pub fn eval(&self, x: f32) -> f32 {
        let x = x.clamp(0.0, 1.0);
        if x <= 0.0 {
            return 0.0;
        }
        if x >= 1.0 {
            return 1.0;
        }

        // Solve sample_x(t) = x via Newton-Raphson with [lo, hi] bisection fallback.
        let mut lo = 0.0_f32;
        let mut hi = 1.0_f32;
        let mut t = x;
        for _ in 0..6 {
            let err = self.sample_x(t) - x;
            if err.abs() < 1e-4 {
                return self.sample_y(t);
            }
            if err < 0.0 {
                lo = t;
            } else {
                hi = t;
            }
            let dx = self.sample_dx(t);
            if dx.abs() < 1e-5 {
                break;
            }
            let next = t - err / dx;
            if next <= lo || next >= hi {
                break;
            }
            t = next;
        }

        for _ in 0..10 {
            let mid = (lo + hi) * 0.5;
            let err = self.sample_x(mid) - x;
            if err.abs() < 1e-4 {
                return self.sample_y(mid);
            }
            if err < 0.0 {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        self.sample_y((lo + hi) * 0.5)
    }
}

/// HTML drag reflow curve: `cubic-bezier(0.2, 0.8, 0.2, 1.0)`.
pub const EASE_DRAG_REFLOW: CubicBezier = CubicBezier(0.2, 0.8, 0.2, 1.0);
/// HTML spring-out curve: `cubic-bezier(0.22, 1.0, 0.36, 1.0)`.
pub const EASE_SPRING_OUT: CubicBezier = CubicBezier(0.22, 1.0, 0.36, 1.0);

pub const DRAG_THRESHOLD_PX: f32 = 4.0;
pub const REORDER_COOLDOWN_MS: u64 = 160;
pub const MS_DRAG_REFLOW: u64 = 240;
pub const MS_TOGGLE_FLIP: u64 = 320;
pub const MS_DRAG_LIFT: u64 = 140;
pub const MS_DRAG_SETTLE: u64 = 200;
pub const AUTO_SCROLL_ZONE_PX: f32 = 56.0;
pub const AUTO_SCROLL_MAX_PX_PER_SEC: f32 = 520.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DragMoveOutcome {
    Ignored,
    Repaint,
    Reorder { from: usize, to: usize },
    FinishDrop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceholderState {
    None,
    DraggingSlot,
    SettlingHidden,
}

#[derive(Clone, Copy, Debug)]
pub struct GhostRenderInfo {
    pub key: usize,
    pub origin: Point<Pixels>,
    pub size: Size<Pixels>,
    pub elevation: f32,
    #[allow(dead_code)]
    pub is_settling: bool,
}

#[derive(Clone, Debug)]
enum DragPhase {
    Idle,
    Pending {
        key: usize,
        start_pos: Point<Pixels>,
        grab_offset: Point<Pixels>,
        card_size: Size<Pixels>,
        initial_order: Vec<usize>,
    },
    Dragging {
        key: usize,
        grab_offset: Point<Pixels>,
        pointer: Point<Pixels>,
        card_size: Size<Pixels>,
        lift_start: Instant,
        last_reorder_at: Option<Instant>,
        initial_order: Vec<usize>,
    },
    Settling {
        key: usize,
        from_origin: Point<Pixels>,
        card_size: Size<Pixels>,
        settle_start: Instant,
        duration_ms: u64,
    },
}

#[derive(Clone, Copy, Debug)]
struct SlotRecord {
    window_bounds: Bounds<Pixels>,
    local_origin: Point<Pixels>,
    reorderable: bool,
}

#[derive(Clone, Copy, Debug)]
struct FlipFlight {
    from_dx: f32,
    from_dy: f32,
    start: Instant,
    duration_ms: u64,
    easing: CubicBezier,
}

impl FlipFlight {
    fn offset_at(&self, now: Instant) -> Option<(f32, f32)> {
        if self.duration_ms == 0 {
            return None;
        }
        let elapsed_ms = now.saturating_duration_since(self.start).as_secs_f32() * 1000.0;
        let t = elapsed_ms / self.duration_ms as f32;
        if t >= 1.0 {
            return None;
        }
        let remain = 1.0 - self.easing.eval(t);
        Some((self.from_dx * remain, self.from_dy * remain))
    }
}

struct DragFlipInner {
    phase: DragPhase,
    slots: HashMap<usize, SlotRecord>,
    flights: HashMap<usize, FlipFlight>,
    container_origin: Point<Pixels>,
    container_width: f32,
    initialized: bool,
    suppress_flip_this_frame: bool,
    pending_toggle_key: Option<usize>,
    reduced_motion: bool,
    last_auto_scroll_at: Option<Instant>,
    last_viewport: Size<Pixels>,
}

impl Default for DragFlipInner {
    fn default() -> Self {
        Self {
            phase: DragPhase::Idle,
            slots: HashMap::new(),
            flights: HashMap::new(),
            container_origin: Point::default(),
            container_width: 0.0,
            initialized: false,
            suppress_flip_this_frame: false,
            pending_toggle_key: None,
            reduced_motion: false,
            last_auto_scroll_at: None,
            last_viewport: Size::default(),
        }
    }
}

impl DragFlipInner {
    fn clamp_ghost_origin(
        pointer: Point<Pixels>,
        grab_offset: Point<Pixels>,
        card_size: Size<Pixels>,
        lift_t: f32,
        viewport: Size<Pixels>,
    ) -> Point<Pixels> {
        let raw_x = f32::from(pointer.x - grab_offset.x);
        let raw_y = f32::from(pointer.y - grab_offset.y) - 3.0 * lift_t;
        let vw = f32::from(viewport.width);
        let vh = f32::from(viewport.height);
        if vw <= 1.0 || vh <= 1.0 {
            return point(px(raw_x), px(raw_y));
        }
        let card_w = f32::from(card_size.width);
        let max_x = (vw - card_w - 4.0).max(4.0);
        let max_y = (vh - 32.0).max(42.0);
        point(px(raw_x.clamp(4.0, max_x)), px(raw_y.clamp(42.0, max_y)))
    }

    fn lift_progress(&self, lift_start: Instant, now: Instant) -> f32 {
        if self.reduced_motion {
            return 1.0;
        }
        let elapsed_ms = now.saturating_duration_since(lift_start).as_secs_f32() * 1000.0;
        let t = (elapsed_ms / MS_DRAG_LIFT as f32).clamp(0.0, 1.0);
        EASE_SPRING_OUT.eval(t)
    }

    fn hit_test_reorder_target(&self, dragging_key: usize, pointer: Point<Pixels>) -> Option<usize> {
        // Direct hit test against all other reorderable slots.
        for (&other_key, slot) in &self.slots {
            if slot.reorderable && other_key != dragging_key && slot.window_bounds.contains(&pointer)
            {
                return Some(other_key);
            }
        }

        // Tail-slot fallback: if dragging past the rightmost card on the bottom-most row.
        let mut last_key: Option<usize> = None;
        let mut last_row_y = f32::NEG_INFINITY;
        let mut last_x = f32::NEG_INFINITY;
        for (&k, slot) in &self.slots {
            if !slot.reorderable {
                continue;
            }
            let sy = f32::from(slot.window_bounds.origin.y);
            let sx = f32::from(slot.window_bounds.origin.x);
            if sy > last_row_y + 12.0 || ((sy - last_row_y).abs() <= 12.0 && sx > last_x) {
                last_row_y = sy;
                last_x = sx;
                last_key = Some(k);
            }
        }
        let last_k = last_key?;
        if last_k == dragging_key {
            return None;
        }
        let last_slot = self.slots.get(&last_k)?;
        let row_top = f32::from(last_slot.window_bounds.origin.y);
        let row_bottom = row_top + f32::from(last_slot.window_bounds.size.height);
        let rightmost = f32::from(last_slot.window_bounds.origin.x)
            + f32::from(last_slot.window_bounds.size.width);
        let py = f32::from(pointer.y);
        let px_v = f32::from(pointer.x);
        if py >= row_top && py <= row_bottom && px_v > rightmost {
            Some(last_k)
        } else {
            None
        }
    }

    fn current_dragging_origin(
        &self,
        pointer: Point<Pixels>,
        grab_offset: Point<Pixels>,
        card_size: Size<Pixels>,
        lift_start: Instant,
        now: Instant,
        viewport: Size<Pixels>,
    ) -> (Point<Pixels>, f32) {
        let lift_t = self.lift_progress(lift_start, now);
        let origin = Self::clamp_ghost_origin(pointer, grab_offset, card_size, lift_t, viewport);
        (origin, lift_t)
    }
}

#[derive(Clone, Default)]
pub struct DragFlipController {
    inner: Rc<RefCell<DragFlipInner>>,
}

impl DragFlipController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn begin_pending(&self, key: usize, pointer: Point<Pixels>, initial_order: Vec<usize>) {
        let mut inner = self.inner.borrow_mut();
        let Some(slot) = inner.slots.get(&key).copied() else {
            return;
        };
        if !slot.reorderable {
            return;
        }
        // Cancel any active settling smoothly so rapid consecutive drags never glitch.
        let grab_offset = pointer - slot.window_bounds.origin;
        inner.phase = DragPhase::Pending {
            key,
            start_pos: pointer,
            grab_offset,
            card_size: slot.window_bounds.size,
            initial_order,
        };
    }

    pub fn on_pointer_move(
        &self,
        pointer: Point<Pixels>,
        left_pressed: bool,
        now: Instant,
    ) -> DragMoveOutcome {
        let mut inner = self.inner.borrow_mut();
        if !left_pressed {
            return match inner.phase {
                DragPhase::Pending { .. } => {
                    inner.phase = DragPhase::Idle;
                    DragMoveOutcome::Ignored
                }
                DragPhase::Dragging { .. } => {
                    drop(inner);
                    let _ = self.finish_drop(now);
                    DragMoveOutcome::FinishDrop
                }
                _ => DragMoveOutcome::Ignored,
            };
        }

        match &mut inner.phase {
            DragPhase::Pending {
                key,
                start_pos,
                grab_offset,
                card_size,
                initial_order,
            } => {
                let dx = f32::from(pointer.x - start_pos.x);
                let dy = f32::from(pointer.y - start_pos.y);
                if (dx * dx + dy * dy).sqrt() < DRAG_THRESHOLD_PX {
                    return DragMoveOutcome::Ignored;
                }
                let next_phase = DragPhase::Dragging {
                    key: *key,
                    grab_offset: *grab_offset,
                    pointer,
                    card_size: *card_size,
                    lift_start: now,
                    last_reorder_at: None,
                    initial_order: std::mem::take(initial_order),
                };
                inner.phase = next_phase;
                DragMoveOutcome::Repaint
            }
            DragPhase::Dragging {
                key,
                pointer: prev_ptr,
                lift_start,
                last_reorder_at,
                ..
            } => {
                let key_val = *key;
                let lift_start_val = *lift_start;
                let prev = *prev_ptr;
                *prev_ptr = pointer;

                let cooldown_ok = last_reorder_at.is_none_or(|last| {
                    now.saturating_duration_since(last).as_millis() as u64 >= REORDER_COOLDOWN_MS
                });
                if cooldown_ok && let Some(target) = inner.hit_test_reorder_target(key_val, pointer)
                {
                    if let DragPhase::Dragging {
                        last_reorder_at, ..
                    } = &mut inner.phase
                    {
                        *last_reorder_at = Some(now);
                    }
                    return DragMoveOutcome::Reorder {
                        from: key_val,
                        to: target,
                    };
                }

                let lift_active = !inner.reduced_motion
                    && (now.saturating_duration_since(lift_start_val).as_secs_f32() * 1000.0)
                        < MS_DRAG_LIFT as f32;
                let mdx = f32::from(pointer.x - prev.x).abs();
                let mdy = f32::from(pointer.y - prev.y).abs();
                if mdx < 0.25 && mdy < 0.25 && !lift_active {
                    DragMoveOutcome::Ignored
                } else {
                    DragMoveOutcome::Repaint
                }
            }
            _ => DragMoveOutcome::Ignored,
        }
    }

    pub fn finish_drop(&self, now: Instant) -> bool {
        let mut inner = self.inner.borrow_mut();
        inner.last_auto_scroll_at = None;
        match std::mem::replace(&mut inner.phase, DragPhase::Idle) {
            DragPhase::Pending { .. } | DragPhase::Idle => false,
            DragPhase::Settling { .. } => false,
            DragPhase::Dragging {
                key,
                grab_offset,
                pointer,
                card_size,
                lift_start,
                ..
            } => {
                let viewport = inner.last_viewport;
                let (from_origin, _) = inner.current_dragging_origin(
                    pointer,
                    grab_offset,
                    card_size,
                    lift_start,
                    now,
                    viewport,
                );
                let target_origin = inner
                    .slots
                    .get(&key)
                    .map_or(from_origin, |s| s.window_bounds.origin);
                let dist_sq = {
                    let dx = f32::from(from_origin.x - target_origin.x);
                    let dy = f32::from(from_origin.y - target_origin.y);
                    dx * dx + dy * dy
                };
                if !inner.reduced_motion && dist_sq >= 1.0 {
                    inner.phase = DragPhase::Settling {
                        key,
                        from_origin,
                        card_size,
                        settle_start: now,
                        duration_ms: MS_DRAG_SETTLE,
                    };
                }
                true
            }
        }
    }

    pub fn cancel_drag(&self, now: Instant) -> Option<Vec<usize>> {
        let mut inner = self.inner.borrow_mut();
        inner.last_auto_scroll_at = None;
        match std::mem::replace(&mut inner.phase, DragPhase::Idle) {
            DragPhase::Pending { .. } | DragPhase::Idle => None,
            DragPhase::Settling { .. } => None,
            DragPhase::Dragging {
                key,
                grab_offset,
                pointer,
                card_size,
                lift_start,
                initial_order,
                ..
            } => {
                let viewport = inner.last_viewport;
                let (from_origin, _) = inner.current_dragging_origin(
                    pointer,
                    grab_offset,
                    card_size,
                    lift_start,
                    now,
                    viewport,
                );
                if !inner.reduced_motion {
                    inner.phase = DragPhase::Settling {
                        key,
                        from_origin,
                        card_size,
                        settle_start: now,
                        duration_ms: MS_DRAG_SETTLE,
                    };
                }
                Some(initial_order)
            }
        }
    }

    pub fn ghost_render_info(&self, now: Instant, viewport: Size<Pixels>) -> Option<GhostRenderInfo> {
        let mut inner = self.inner.borrow_mut();
        inner.last_viewport = viewport;
        match inner.phase {
            DragPhase::Dragging {
                key,
                grab_offset,
                pointer,
                card_size,
                lift_start,
                ..
            } => {
                let (origin, lift_t) = inner.current_dragging_origin(
                    pointer,
                    grab_offset,
                    card_size,
                    lift_start,
                    now,
                    viewport,
                );
                Some(GhostRenderInfo {
                    key,
                    origin,
                    size: card_size,
                    elevation: lift_t,
                    is_settling: false,
                })
            }
            DragPhase::Settling {
                key,
                from_origin,
                card_size,
                settle_start,
                duration_ms,
            } => {
                if duration_ms == 0 || inner.reduced_motion {
                    inner.phase = DragPhase::Idle;
                    return None;
                }
                let elapsed_ms = now.saturating_duration_since(settle_start).as_secs_f32() * 1000.0;
                let t = elapsed_ms / duration_ms as f32;
                if t >= 1.0 {
                    inner.phase = DragPhase::Idle;
                    return None;
                }
                let e = EASE_SPRING_OUT.eval(t);
                let target = inner
                    .slots
                    .get(&key)
                    .map_or(from_origin, |s| s.window_bounds.origin);
                let ox = f32::from(from_origin.x) + (f32::from(target.x) - f32::from(from_origin.x)) * e;
                let oy = f32::from(from_origin.y) + (f32::from(target.y) - f32::from(from_origin.y)) * e;
                Some(GhostRenderInfo {
                    key,
                    origin: point(px(ox), px(oy)),
                    size: card_size,
                    elevation: (1.0 - e).clamp(0.0, 1.0),
                    is_settling: true,
                })
            }
            _ => None,
        }
    }

    pub fn placeholder_state(&self, key: usize) -> PlaceholderState {
        let inner = self.inner.borrow();
        match inner.phase {
            DragPhase::Dragging { key: k, .. } if k == key => PlaceholderState::DraggingSlot,
            DragPhase::Settling { key: k, .. } if k == key => PlaceholderState::SettlingHidden,
            _ => PlaceholderState::None,
        }
    }

    pub fn is_dragging(&self) -> bool {
        matches!(self.inner.borrow().phase, DragPhase::Dragging { .. })
    }

    pub fn is_active(&self) -> bool {
        !matches!(self.inner.borrow().phase, DragPhase::Idle)
    }

    pub fn mark_toggle(&self, key: usize) {
        self.inner.borrow_mut().pending_toggle_key = Some(key);
    }

    pub fn reset_layout_snapshots(&self) {
        let mut inner = self.inner.borrow_mut();
        inner.slots.clear();
        inner.slots.shrink_to_fit();
        inner.flights.clear();
        inner.flights.shrink_to_fit();
        inner.initialized = false;
        inner.suppress_flip_this_frame = false;
        inner.pending_toggle_key = None;
        inner.last_auto_scroll_at = None;
        if matches!(inner.phase, DragPhase::Pending { .. } | DragPhase::Settling { .. }) {
            inner.phase = DragPhase::Idle;
        }
    }

    pub fn tick_auto_scroll(&self, scroll_handle: &ScrollHandle, now: Instant) -> bool {
        let mut inner = self.inner.borrow_mut();
        let DragPhase::Dragging { pointer, .. } = inner.phase else {
            inner.last_auto_scroll_at = None;
            return false;
        };
        let max_scroll = f32::from(scroll_handle.max_offset().height);
        if max_scroll <= 0.5 {
            inner.last_auto_scroll_at = None;
            return false;
        }
        let sb = scroll_handle.bounds();
        let top = f32::from(sb.origin.y);
        let bottom = top + f32::from(sb.size.height);
        if bottom <= top + AUTO_SCROLL_ZONE_PX * 0.5 {
            inner.last_auto_scroll_at = None;
            return false;
        }
        let py = f32::from(pointer.y);
        let speed_frac = if py < top + AUTO_SCROLL_ZONE_PX && py >= top - 40.0 {
            let d = ((top + AUTO_SCROLL_ZONE_PX) - py).clamp(0.0, AUTO_SCROLL_ZONE_PX);
            d / AUTO_SCROLL_ZONE_PX
        } else if py > bottom - AUTO_SCROLL_ZONE_PX && py <= bottom + 40.0 {
            let d = (py - (bottom - AUTO_SCROLL_ZONE_PX)).clamp(0.0, AUTO_SCROLL_ZONE_PX);
            -(d / AUTO_SCROLL_ZONE_PX)
        } else {
            inner.last_auto_scroll_at = None;
            return false;
        };
        let dt = inner
            .last_auto_scroll_at
            .map_or(1.0 / 60.0, |prev| {
                now.saturating_duration_since(prev).as_secs_f32().clamp(0.001, 0.05)
            });
        inner.last_auto_scroll_at = Some(now);
        let cur = scroll_handle.offset();
        let next_y = (f32::from(cur.y) + speed_frac * AUTO_SCROLL_MAX_PX_PER_SEC * dt)
            .clamp(-max_scroll, 0.0);
        if (next_y - f32::from(cur.y)).abs() < 0.1 {
            return false;
        }
        scroll_handle.set_offset(point(cur.x, px(next_y)));
        true
    }

    fn needs_animation_frame(&self, now: Instant) -> bool {
        let mut inner = self.inner.borrow_mut();
        inner.flights.retain(|_, f| f.offset_at(now).is_some());
        if !inner.flights.is_empty() {
            return true;
        }
        match inner.phase {
            DragPhase::Settling {
                settle_start,
                duration_ms,
                ..
            } => {
                if inner.reduced_motion || duration_ms == 0 {
                    inner.phase = DragPhase::Idle;
                    false
                } else {
                    let elapsed = now.saturating_duration_since(settle_start).as_secs_f32() * 1000.0;
                    if elapsed >= duration_ms as f32 {
                        inner.phase = DragPhase::Idle;
                        false
                    } else {
                        true
                    }
                }
            }
            DragPhase::Dragging { lift_start, .. } => {
                if inner.reduced_motion {
                    false
                } else {
                    let elapsed = now.saturating_duration_since(lift_start).as_secs_f32() * 1000.0;
                    elapsed < MS_DRAG_LIFT as f32
                }
            }
            _ => false,
        }
    }
}

/// Container element that anchors scroll-invariant local slot coordinates and drives FLIP frames.
pub struct FlipContainerElement {
    controller: DragFlipController,
    scroll_handle: ScrollHandle,
    reduced_motion: bool,
    child: AnyElement,
}

pub fn flip_container(
    controller: DragFlipController,
    scroll_handle: ScrollHandle,
    reduced_motion: bool,
    child: impl IntoElement,
) -> FlipContainerElement {
    FlipContainerElement {
        controller,
        scroll_handle,
        reduced_motion,
        child: child.into_any_element(),
    }
}

impl IntoElement for FlipContainerElement {
    type Element = Self;
    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for FlipContainerElement {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let now = Instant::now();
        {
            let mut inner = self.controller.inner.borrow_mut();
            let width = f32::from(bounds.size.width);
            if inner.initialized && (width - inner.container_width).abs() > 1.0 {
                inner.flights.clear();
                inner.suppress_flip_this_frame = true;
            }
            inner.container_origin = bounds.origin;
            inner.container_width = width;
            inner.reduced_motion = self.reduced_motion;
            inner.last_viewport = window.viewport_size();
        }

        self.child.prepaint(window, cx);

        {
            let mut inner = self.controller.inner.borrow_mut();
            inner.pending_toggle_key = None;
            inner.suppress_flip_this_frame = false;
            inner.initialized = true;
        }

        let scrolled = self.controller.tick_auto_scroll(&self.scroll_handle, now);
        if scrolled || self.controller.needs_animation_frame(now) {
            #[cfg(windows)]
            crate::tray::mark_drag_active_ms(40);
            window.request_animation_frame();
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

/// Slot element that applies pure prepaint-time visual FLIP offsets without mutating Taffy layout.
pub struct FlipSlotElement {
    controller: DragFlipController,
    key: usize,
    reorderable: bool,
    child: AnyElement,
}

pub fn flip_slot(
    controller: DragFlipController,
    key: usize,
    reorderable: bool,
    child: impl IntoElement,
) -> FlipSlotElement {
    FlipSlotElement {
        controller,
        key,
        reorderable,
        child: child.into_any_element(),
    }
}

impl IntoElement for FlipSlotElement {
    type Element = Self;
    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for FlipSlotElement {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        let now = Instant::now();
        let (ox, oy) = {
            let mut inner = self.controller.inner.borrow_mut();
            let local_origin = bounds.origin - inner.container_origin;
            if inner.initialized && !inner.suppress_flip_this_frame && !inner.reduced_motion {
                if let Some(prev) = inner.slots.get(&self.key).copied() {
                    let (cur_fx, cur_fy) = inner
                        .flights
                        .get(&self.key)
                        .and_then(|f| f.offset_at(now))
                        .unwrap_or((0.0, 0.0));
                    let prev_visual_x = f32::from(prev.local_origin.x) + cur_fx;
                    let prev_visual_y = f32::from(prev.local_origin.y) + cur_fy;
                    let dx = prev_visual_x - f32::from(local_origin.x);
                    let dy = prev_visual_y - f32::from(local_origin.y);
                    if dx.abs() >= 1.0 || dy.abs() >= 1.0 {
                        let is_drag = matches!(inner.phase, DragPhase::Dragging { .. });
                        let (duration_ms, easing) = if is_drag {
                            (MS_DRAG_REFLOW, EASE_DRAG_REFLOW)
                        } else {
                            (MS_TOGGLE_FLIP, EASE_SPRING_OUT)
                        };
                        inner.flights.insert(
                            self.key,
                            FlipFlight {
                                from_dx: dx,
                                from_dy: dy,
                                start: now,
                                duration_ms,
                                easing,
                            },
                        );
                    }
                }
            } else if inner.suppress_flip_this_frame || inner.reduced_motion {
                inner.flights.remove(&self.key);
            }

            inner.slots.insert(
                self.key,
                SlotRecord {
                    window_bounds: bounds,
                    local_origin,
                    reorderable: self.reorderable,
                },
            );

            match inner.flights.get(&self.key).and_then(|f| f.offset_at(now)) {
                Some(off) => off,
                None => {
                    inner.flights.remove(&self.key);
                    (0.0, 0.0)
                }
            }
        };

        if ox.abs() > 0.05 || oy.abs() > 0.05 {
            window.with_element_offset(point(px(ox), px(oy)), |w| {
                self.child.prepaint(w, cx);
            });
        } else {
            self.child.prepaint(window, cx);
        }
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

/// Window-level pointer listener layer registered only while a drag/pending/settle is active.
pub struct DragEventLayerElement<FStart, FReorder, FDrop, FCancel> {
    controller: DragFlipController,
    on_drag_start: FStart,
    on_reorder: FReorder,
    on_drop_commit: FDrop,
    on_cancel_restore: FCancel,
    child: AnyElement,
}

pub fn drag_event_layer<FStart, FReorder, FDrop, FCancel>(
    controller: DragFlipController,
    on_drag_start: FStart,
    on_reorder: FReorder,
    on_drop_commit: FDrop,
    on_cancel_restore: FCancel,
    child: impl IntoElement,
) -> DragEventLayerElement<FStart, FReorder, FDrop, FCancel>
where
    FStart: Fn(&mut Window, &mut App) + 'static + Clone,
    FReorder: Fn(usize, usize, &mut Window, &mut App) + 'static + Clone,
    FDrop: Fn(&mut Window, &mut App) + 'static + Clone,
    FCancel: Fn(Vec<usize>, &mut Window, &mut App) + 'static + Clone,
{
    DragEventLayerElement {
        controller,
        on_drag_start,
        on_reorder,
        on_drop_commit,
        on_cancel_restore,
        child: child.into_any_element(),
    }
}

impl<FStart, FReorder, FDrop, FCancel> IntoElement
    for DragEventLayerElement<FStart, FReorder, FDrop, FCancel>
where
    FStart: Fn(&mut Window, &mut App) + 'static + Clone,
    FReorder: Fn(usize, usize, &mut Window, &mut App) + 'static + Clone,
    FDrop: Fn(&mut Window, &mut App) + 'static + Clone,
    FCancel: Fn(Vec<usize>, &mut Window, &mut App) + 'static + Clone,
{
    type Element = Self;
    fn into_element(self) -> Self::Element {
        self
    }
}

impl<FStart, FReorder, FDrop, FCancel> Element
    for DragEventLayerElement<FStart, FReorder, FDrop, FCancel>
where
    FStart: Fn(&mut Window, &mut App) + 'static + Clone,
    FReorder: Fn(usize, usize, &mut Window, &mut App) + 'static + Clone,
    FDrop: Fn(&mut Window, &mut App) + 'static + Clone,
    FCancel: Fn(Vec<usize>, &mut Window, &mut App) + 'static + Clone,
{
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.child.prepaint(window, cx);
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.controller.is_active() {
            let ctrl_move = self.controller.clone();
            let on_start = self.on_drag_start.clone();
            let on_reorder = self.on_reorder.clone();
            let on_drop_lost = self.on_drop_commit.clone();
            window.on_mouse_event(move |ev: &MouseMoveEvent, phase, w, cx| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                let was_dragging = ctrl_move.is_dragging();
                let left_down = ev.pressed_button == Some(MouseButton::Left);
                match ctrl_move.on_pointer_move(ev.position, left_down, Instant::now()) {
                    DragMoveOutcome::Ignored => {}
                    DragMoveOutcome::Repaint => {
                        #[cfg(windows)]
                        crate::tray::mark_drag_active_ms(120);
                        if !was_dragging && ctrl_move.is_dragging() {
                            on_start(w, cx);
                            w.refresh();
                        } else {
                            w.request_animation_frame();
                        }
                    }
                    DragMoveOutcome::Reorder { from, to } => {
                        #[cfg(windows)]
                        crate::tray::mark_drag_active_ms(300);
                        if !was_dragging && ctrl_move.is_dragging() {
                            on_start(w, cx);
                        }
                        on_reorder(from, to, w, cx);
                    }
                    DragMoveOutcome::FinishDrop => {
                        #[cfg(windows)]
                        crate::tray::mark_drag_active_ms(260);
                        on_drop_lost(w, cx);
                        w.refresh();
                    }
                }
            });

            let ctrl_up = self.controller.clone();
            let on_drop = self.on_drop_commit.clone();
            window.on_mouse_event(move |ev: &MouseUpEvent, phase, w, cx| {
                if phase != DispatchPhase::Capture || ev.button != MouseButton::Left {
                    return;
                }
                let was_dragging = ctrl_up.finish_drop(Instant::now());
                if was_dragging {
                    #[cfg(windows)]
                    crate::tray::mark_drag_active_ms(260);
                    on_drop(w, cx);
                    w.refresh();
                    cx.stop_propagation();
                }
            });

            let ctrl_cancel = self.controller.clone();
            let on_cancel = self.on_cancel_restore.clone();
            window.on_mouse_event(move |ev: &MouseDownEvent, phase, w, cx| {
                if phase != DispatchPhase::Capture || ev.button != MouseButton::Right {
                    return;
                }
                if let Some(orig) = ctrl_cancel.cancel_drag(Instant::now()) {
                    #[cfg(windows)]
                    crate::tray::mark_drag_active_ms(260);
                    on_cancel(orig, w, cx);
                    w.refresh();
                    cx.stop_propagation();
                }
            });
        }

        self.child.paint(window, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::size;
    use std::time::Duration;

    fn seed_three_slots(ctrl: &DragFlipController) {
        let mut inner = ctrl.inner.borrow_mut();
        let origin = point(px(100.), px(200.));
        inner.container_origin = origin;
        inner.container_width = 1020.;
        inner.initialized = true;
        inner.last_viewport = size(px(1280.), px(920.));
        for (i, x) in [(0usize, 100.0_f32), (1, 440.0), (2, 780.0)] {
            let b = Bounds::new(point(px(x), px(200.)), size(px(320.), px(180.)));
            inner.slots.insert(
                i,
                SlotRecord {
                    window_bounds: b,
                    local_origin: b.origin - origin,
                    reorderable: true,
                },
            );
        }
    }

    #[test]
    fn cubic_bezier_boundaries_and_monotonicity() {
        for curve in [EASE_DRAG_REFLOW, EASE_SPRING_OUT] {
            assert_eq!(curve.eval(0.0), 0.0);
            assert_eq!(curve.eval(1.0), 1.0);
            assert_eq!(curve.eval(-0.5), 0.0);
            assert_eq!(curve.eval(1.5), 1.0);
            let mut prev = -0.001_f32;
            for i in 0..=20 {
                let x = i as f32 / 20.0;
                let y = curve.eval(x);
                assert!(y >= prev - 1e-4, "curve {curve:?} decreased at x={x}: {y} < {prev}");
                assert!(y <= 1.001, "curve {curve:?} overshot > 1 at x={x}: {y}");
                prev = y;
            }
        }
    }

    #[test]
    fn drag_threshold_distinguishes_click_from_drag() {
        let ctrl = DragFlipController::new();
        seed_three_slots(&ctrl);
        let t0 = Instant::now();
        ctrl.begin_pending(0, point(px(150.), px(250.)), vec![0, 1, 2]);
        assert!(!ctrl.is_dragging());
        assert!(ctrl.is_active());

        // Sub-threshold movement stays Pending.
        assert_eq!(
            ctrl.on_pointer_move(point(px(152.), px(252.)), true, t0),
            DragMoveOutcome::Ignored
        );
        assert!(!ctrl.is_dragging());

        // Releasing before threshold behaves as normal click (returns false).
        assert!(!ctrl.finish_drop(t0));
        assert!(!ctrl.is_active());

        // >= 4px movement enters Dragging.
        ctrl.begin_pending(0, point(px(150.), px(250.)), vec![0, 1, 2]);
        assert_eq!(
            ctrl.on_pointer_move(point(px(155.), px(250.)), true, t0),
            DragMoveOutcome::Repaint
        );
        assert!(ctrl.is_dragging());
    }

    #[test]
    fn reorder_cooldown_gates_rapid_swaps() {
        let ctrl = DragFlipController::new();
        seed_three_slots(&ctrl);
        let t0 = Instant::now();
        ctrl.begin_pending(0, point(px(150.), px(250.)), vec![0, 1, 2]);
        assert_eq!(
            ctrl.on_pointer_move(point(px(160.), px(250.)), true, t0),
            DragMoveOutcome::Repaint
        );
        // Move over slot 1 -> triggers Reorder.
        assert_eq!(
            ctrl.on_pointer_move(point(px(500.), px(250.)), true, t0 + Duration::from_millis(10)),
            DragMoveOutcome::Reorder { from: 0, to: 1 }
        );
        // Move over slot 2 within cooldown -> does NOT reorder yet.
        let outcome =
            ctrl.on_pointer_move(point(px(850.), px(250.)), true, t0 + Duration::from_millis(80));
        assert_ne!(outcome, DragMoveOutcome::Reorder { from: 0, to: 2 });

        // After 160ms cooldown -> reorders to slot 2.
        assert_eq!(
            ctrl.on_pointer_move(point(px(850.), px(250.)), true, t0 + Duration::from_millis(180)),
            DragMoveOutcome::Reorder { from: 0, to: 2 }
        );
    }

    #[test]
    fn flip_retargeting_preserves_continuous_visual_origin() {
        let t0 = Instant::now();
        let flight = FlipFlight {
            from_dx: 340.0,
            from_dy: 0.0,
            start: t0,
            duration_ms: 240,
            easing: EASE_DRAG_REFLOW,
        };
        let mid = t0 + Duration::from_millis(120);
        let (fx, fy) = flight.offset_at(mid).expect("flight still active at midpoint");
        assert!(fx > 0.0 && fx < 340.0, "expected midpoint dx in (0, 340), got {fx}");
        assert_eq!(fy, 0.0);

        // If target slot shifts by +340 while visual is at (0 + fx), new delta = fx - 340.
        let prev_local_x = 0.0_f32;
        let next_local_x = 340.0_f32;
        let new_dx = (prev_local_x + fx) - next_local_x;
        let new_visual_x = next_local_x + new_dx;
        assert!((new_visual_x - (prev_local_x + fx)).abs() < 1e-3);
        assert!(flight.offset_at(t0 + Duration::from_millis(250)).is_none());
    }

    #[test]
    fn local_origin_is_scroll_invariant() {
        let c1 = point(px(32.), px(120.));
        let s1 = point(px(372.), px(120.));
        let local1 = s1 - c1;

        // Scroll down by 260px: both container and slot shift by -260px.
        let c2 = point(px(32.), px(-140.));
        let s2 = point(px(372.), px(-140.));
        let local2 = s2 - c2;

        assert_eq!(local1, local2);
    }

    #[test]
    fn cancel_restores_initial_order_and_starts_settle() {
        let ctrl = DragFlipController::new();
        seed_three_slots(&ctrl);
        let t0 = Instant::now();
        ctrl.begin_pending(0, point(px(150.), px(250.)), vec![0, 1, 2]);
        let _ = ctrl.on_pointer_move(point(px(500.), px(250.)), true, t0);
        assert!(ctrl.is_dragging());

        let restored = ctrl.cancel_drag(t0 + Duration::from_millis(50));
        assert_eq!(restored, Some(vec![0, 1, 2]));
        assert!(!ctrl.is_dragging());
        assert_eq!(ctrl.placeholder_state(0), PlaceholderState::SettlingHidden);
        let ghost = ctrl
            .ghost_render_info(t0 + Duration::from_millis(80), size(px(1280.), px(920.)))
            .expect("ghost settling");
        assert!(ghost.is_settling);
        assert!(ghost.elevation > 0.0 && ghost.elevation < 1.0);
    }

    #[test]
    fn lost_capture_finishes_drag_safely() {
        let ctrl = DragFlipController::new();
        seed_three_slots(&ctrl);
        let t0 = Instant::now();
        ctrl.begin_pending(0, point(px(150.), px(250.)), vec![0, 1, 2]);
        let _ = ctrl.on_pointer_move(point(px(500.), px(250.)), true, t0);
        assert!(ctrl.is_dragging());

        // Mouse moved with left button no longer pressed (e.g. Alt-Tab lost capture).
        assert_eq!(
            ctrl.on_pointer_move(point(px(510.), px(250.)), false, t0 + Duration::from_millis(20)),
            DragMoveOutcome::FinishDrop
        );
        assert!(!ctrl.is_dragging());
    }
}
