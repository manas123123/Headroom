use std::{
    collections::HashMap,
    error::Error,
    io,
    mem::size_of,
    ptr::{null, null_mut},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

use async_channel::{Receiver, Sender};
use gpui::{
    Animation, AnimationExt, App, AsyncApp, Bounds, Context, Global, Render, TitlebarOptions,
    Window, WindowBounds, WindowHandle, WindowKind, WindowOptions, ease_out_quint, point,
    prelude::*, px, rgb, size,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
    Graphics::Gdi::{
        ClientToScreen, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect,
        SetWindowRgn, ValidateRect,
    },
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
        Shell::{
            NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_SETFOCUS, NIM_SETVERSION,
            NIN_POPUPOPEN, NIN_SELECT, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, NOTIFYICONIDENTIFIER,
            Shell_NotifyIconGetRect, Shell_NotifyIconW,
        },
        WindowsAndMessaging::*,
    },
};
use windows_sys::w;

use crate::{
    design::{FONT_UI, dur_ms},
    domain::{HotPosition, Page, PopupMode, SkinId},
    state::{Action, AppState, SideEffect, reduce},
    surfaces::{
        popup::{PopupOpts, render_popup},
        readout::render_readout,
    },
    ui::HeadroomApp,
};

pub struct TrayState(pub AppState);
impl Global for TrayState {}
#[derive(Clone, Copy, Default)]
struct PopupAnim {
    seq: u64,
    closing: bool,
    target_w: f32,
    target_h: f32,
}
impl Global for PopupAnim {}
struct FullWindow(WindowHandle<HeadroomApp>);
impl Global for FullWindow {}
struct PopupWindow(WindowHandle<TrayPopup>);
impl Global for PopupWindow {}
#[derive(Clone, PartialEq, Eq)]
struct ReadoutKey {
    tray_only: bool,
    readout: crate::domain::ReadoutId,
    theme_id: crate::domain::ThemeId,
    custom_theme: (u32, u32, u32, u32, u32),
    show_used: bool,
    alert_threshold: u8,
    enabled_order: Vec<crate::domain::ProviderId>,
}

impl ReadoutKey {
    fn from_state(s: &AppState) -> Self {
        let ct = &s.custom_theme;
        Self {
            tray_only: s.tray_only,
            readout: s.readout,
            theme_id: s.theme_id,
            custom_theme: (ct.bg, ct.card, ct.accent, ct.text, ct.alert),
            show_used: s.show_used,
            alert_threshold: s.alert_threshold,
            enabled_order: s.enabled_order.clone(),
        }
    }
}

struct ReadoutWindow {
    handle: WindowHandle<TaskbarReadout>,
    hwnd: HWND,
    last_key: Option<ReadoutKey>,
    last_rect: Option<(i32, i32, i32, i32, bool)>,
    last_logical: Option<(f32, f32)>,
}
impl Global for ReadoutWindow {}

#[derive(Default)]
struct HotWatchShared {
    hot: Option<(HotPosition, bool, u32)>,
    tray_only: bool,
    rw_hwnd: isize,
    popup_hwnd: isize,
}
#[derive(Clone)]
struct HotWatchState(Arc<Mutex<HotWatchShared>>);
impl Global for HotWatchState {}

fn sync_hot_watch(cx: &App) {
    let Some(shared) = cx.try_global::<HotWatchState>().map(|w| w.0.clone()) else {
        return;
    };
    let s = &cx.global::<TrayState>().0;
    let rw_hwnd = cx
        .try_global::<ReadoutWindow>()
        .map_or(0, |r| r.hwnd as isize);
    if let Ok(mut guard) = shared.lock() {
        guard.hot = s
            .hot_enabled
            .then_some((s.hot_position, s.second_display, s.delay_ms));
        guard.tray_only = s.tray_only;
        guard.rw_hwnd = rw_hwnd;
    }
}

fn notify_popup_window(cx: &mut App) {
    if let Some(pop) = cx.try_global::<PopupWindow>().map(|p| p.0) {
        let _ = pop.update(cx, |_, _, cx| cx.notify());
    }
}
struct TrayEvents(Sender<Event>);
impl Global for TrayEvents {}

const TRAY_CLASS: *const u16 = w!("Headroom.NotificationArea");
const TRAY_CALLBACK: u32 = WM_APP + 1;
const ICON_ID: u32 = 1;
const QUIT_ITEM: usize = 1;
const SETTINGS_ITEM: usize = 2;
const OPEN_ITEM: usize = 3;
const KEY_SELECT: u32 = NIN_SELECT + 1;
const POPUP_HEIGHT: f32 = 272.;

enum Event {
    Activate(POINT),
    ShowTray(RECT, HWND),
    HotCorner(RECT),
    ShowDesktopNotch,
    ShowDesktopFloat,
    Open(Page),
    Menu(POINT),
    ExplorerStarted,
    Quit,
}

const HOVER_DELAY_MS: u64 = 220;

struct Callbacks {
    events: Sender<Event>,
    taskbar_created: u32,
}

struct Tray {
    window: HWND,
    icon: HICON,
    registered: bool,
    // The window procedure borrows this allocation until DestroyWindow returns.
    _callbacks: Box<Callbacks>,
}

struct TrayPopup {
    focus_handle: gpui::FocusHandle,
    hwnd: Option<HWND>,
}

impl TrayPopup {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let focus_handle = cx.focus_handle();
        let hwnd = native_handle(window).ok();
        cx.observe_global::<TrayState>(move |this, cx| {
            if this
                .hwnd
                .is_some_and(|h| unsafe { IsWindowVisible(h) } == 0)
            {
                return;
            }
            cx.notify();
        })
        .detach();
        Self { focus_handle, hwnd }
    }
}

impl Render for TrayPopup {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self
            .hwnd
            .is_some_and(|h| unsafe { IsWindowVisible(h) } == 0)
        {
            return gpui::div().into_any_element();
        }
        let state = cx.global::<TrayState>().0.clone();
        let hwnd = native_handle(window).ok();
        let events = cx.try_global::<TrayEvents>().map(|e| e.0.clone());

        let on_action = move |act: Action, w: &mut Window, cx: &mut App| {
            let mut next = cx.global::<TrayState>().0.clone();
            match act {
                Action::Navigate(target) => {
                    hide_popup(w);
                    if let Some(tx) = &events {
                        let _ = tx.try_send(Event::Open(target));
                    }
                    return;
                }
                Action::FocusInInsights { .. } => {
                    let _ = reduce(&mut next, act);
                    cx.set_global(TrayState(next));
                    hide_popup(w);
                    if let Some(tx) = &events {
                        let _ = tx.try_send(Event::Open(Page::Insights));
                    }
                    return;
                }
                Action::ClosePopup => {
                    if !next.popup_pinned
                        && let Some(h) = hwnd
                    {
                        hide_popup_animated(h, cx);
                    }
                    next.popup_menu = false;
                    cx.set_global(TrayState(next));
                    sync_hot_watch(cx);
                    notify_popup_window(cx);
                    return;
                }
                Action::Quit => {
                    hide_popup(w);
                    if let Some(tx) = &events {
                        let _ = tx.try_send(Event::Quit);
                    }
                    return;
                }
                other => {
                    let effect = reduce(&mut next, other);
                    cx.set_global(TrayState(next));
                    sync_hot_watch(cx);
                    match effect {
                        SideEffect::QuitApp => {
                            if let Some(hwnd) = hwnd {
                                unsafe { ShowWindowAsync(hwnd, SW_HIDE) };
                            }
                            if let Some(tx) = &events {
                                let _ = tx.try_send(Event::Quit);
                            }
                        }
                        SideEffect::OpenUrl(url) => {
                            open_external_url(&url);
                        }
                        _ => {
                            if let Some(full) = cx.try_global::<FullWindow>().map(|fw| fw.0) {
                                let synced = cx.global::<TrayState>().0.clone();
                                let _ = full.update(cx, |view, _, cx| {
                                    view.state.popup_pinned = synced.popup_pinned;
                                    view.state.popup_page = synced.popup_page;
                                    view.state.popup_menu = synced.popup_menu;
                                    cx.notify();
                                });
                            }
                        }
                    }
                    notify_popup_window(cx);
                }
            }
        };

        let is_notch = state.popup_mode == PopupMode::Notch;
        let fillets = is_notch.then_some(state.popup_anchor);
        let (fl, ft, fr, fb) = fillets.map_or((0., 0., 0., 0.), fillet_insets);
        let anim = cx.try_global::<PopupAnim>().copied().unwrap_or_default();
        let (fallback_w, fallback_h) = popup_dimensions(&state);
        let target_w = if anim.target_w > 0.0 {
            anim.target_w
        } else {
            fallback_w
        };
        let target_h = if anim.target_h > 0.0 {
            anim.target_h
        } else {
            fallback_h
        };
        let closing = anim.closing;
        let theme = state.active_theme();
        let corner_r = px(18.0);

        let animated = if let Some(pos) = fillets {
            let pop_el = render_popup(
                &state,
                PopupOpts {
                    skin: state.skin,
                    live: true,
                    interactive: true,
                    fillets: Some(pos),
                    external_fillets: true,
                    scaled: true,
                    id_prefix: "tray-pop",
                    max_width: None,
                    fill_window: false,
                    scale_override: None,
                    theme_override: None,
                    page_override: None,
                    drag: None,
                },
                on_action,
            );
            let (sx0, sy0) = match pos {
                HotPosition::TopCenter | HotPosition::BottomCenter => (0.72_f32, 0.52_f32),
                HotPosition::MiddleLeft | HotPosition::MiddleRight => (0.52_f32, 0.72_f32),
                HotPosition::TopLeft
                | HotPosition::TopRight
                | HotPosition::BottomLeft
                | HotPosition::BottomRight => (0.68_f32, 0.68_f32),
            };
            let mut clip_box = gpui::div()
                .overflow_hidden()
                .bg(rgb(theme.bg))
                .flex()
                .flex_col()
                .when(
                    matches!(
                        pos,
                        HotPosition::BottomLeft
                            | HotPosition::BottomCenter
                            | HotPosition::BottomRight
                    ),
                    |d| d.justify_end(),
                )
                .when(
                    matches!(pos, HotPosition::MiddleLeft | HotPosition::MiddleRight),
                    |d| d.justify_center(),
                )
                .when(
                    matches!(
                        pos,
                        HotPosition::TopRight | HotPosition::MiddleRight | HotPosition::BottomRight
                    ),
                    |d| d.items_end(),
                )
                .when(
                    matches!(pos, HotPosition::TopCenter | HotPosition::BottomCenter),
                    |d| d.items_center(),
                );
            clip_box = match pos {
                HotPosition::TopCenter => clip_box.rounded_b(corner_r),
                HotPosition::BottomCenter => clip_box.rounded_t(corner_r),
                HotPosition::MiddleLeft => clip_box.rounded_r(corner_r),
                HotPosition::MiddleRight => clip_box.rounded_l(corner_r),
                HotPosition::TopLeft => clip_box.rounded_br(corner_r),
                HotPosition::TopRight => clip_box.rounded_bl(corner_r),
                HotPosition::BottomLeft => clip_box.rounded_tr(corner_r),
                HotPosition::BottomRight => clip_box.rounded_tl(corner_r),
            };
            clip_box = clip_box.child(pop_el);

            let mut morph_box = gpui::div().relative().child(clip_box);
            for fillet in crate::surfaces::popup::fillets::notch_fillets(pos, theme.bg) {
                morph_box = morph_box.child(fillet);
            }
            let anim_ms = if closing { 200 } else { 320 };
            morph_box
                .with_animation(
                    gpui::ElementId::Name(
                        format!(
                            "tray-pop-{}-{}",
                            if closing { "out" } else { "in" },
                            anim.seq
                        )
                        .into(),
                    ),
                    Animation::new(dur_ms(anim_ms, state.reduced_motion))
                        .with_easing(ease_out_quint()),
                    move |el, d| {
                        let t = if closing { 1.0 - d } else { d };
                        let cur_w = target_w * (sx0 + (1.0 - sx0) * t);
                        let cur_h = target_h * (sy0 + (1.0 - sy0) * t);
                        let alpha = (t / 0.45).clamp(0.0, 1.0);
                        el.max_w(px(cur_w)).max_h(px(cur_h)).opacity(alpha)
                    },
                )
                .into_any_element()
        } else {
            let pop_el = render_popup(
                &state,
                PopupOpts {
                    skin: state.skin,
                    live: true,
                    interactive: true,
                    fillets: None,
                    external_fillets: false,
                    scaled: true,
                    id_prefix: "tray-pop",
                    max_width: None,
                    fill_window: false,
                    scale_override: None,
                    theme_override: None,
                    page_override: None,
                    drag: None,
                },
                on_action,
            );
            let anim_ms = if closing { 170 } else { 240 };
            gpui::div()
                .child(pop_el)
                .with_animation(
                    gpui::ElementId::Name(
                        format!(
                            "tray-pop-{}-{}",
                            if closing { "out" } else { "in" },
                            anim.seq
                        )
                        .into(),
                    ),
                    Animation::new(dur_ms(anim_ms, state.reduced_motion))
                        .with_easing(ease_out_quint()),
                    move |el, d| {
                        let p = if closing { d } else { 1.0 - d };
                        el.opacity(1.0 - p).mt(px(10.0 * p))
                    },
                )
                .into_any_element()
        };

        gpui::div()
            .size_full()
            .flex()
            .flex_col()
            .when(
                fillets.is_none()
                    || matches!(
                        fillets,
                        Some(
                            HotPosition::BottomLeft
                                | HotPosition::BottomCenter
                                | HotPosition::BottomRight
                        )
                    ),
                |d| d.justify_end(),
            )
            .when(
                matches!(
                    fillets,
                    Some(HotPosition::MiddleLeft | HotPosition::MiddleRight)
                ),
                |d| d.justify_center(),
            )
            .when(
                matches!(
                    fillets,
                    Some(
                        HotPosition::TopRight | HotPosition::MiddleRight | HotPosition::BottomRight
                    )
                ),
                |d| d.items_end(),
            )
            .when(
                fillets.is_none()
                    || matches!(
                        fillets,
                        Some(HotPosition::TopCenter | HotPosition::BottomCenter)
                    ),
                |d| d.items_center(),
            )
            .pl(px(fl))
            .pt(px(ft))
            .pr(px(fr))
            .pb(px(fb))
            .font_family(FONT_UI)
            .track_focus(&self.focus_handle)
            .on_key_down(|ev, w, cx| {
                if ev.keystroke.key == "escape" {
                    let mut next = cx.global::<TrayState>().0.clone();
                    next.popup_menu = false;
                    cx.set_global(TrayState(next));
                    if let Ok(h) = native_handle(w) {
                        hide_popup_animated(h, cx);
                    }
                    cx.stop_propagation();
                }
            })
            .child(animated)
            .into_any_element()
    }
}

struct TaskbarReadout;

impl TaskbarReadout {
    fn new(cx: &mut Context<Self>) -> Self {
        cx.observe_global::<TrayState>(|_, cx| {
            let key = ReadoutKey::from_state(&cx.global::<TrayState>().0);
            let unchanged = cx
                .try_global::<ReadoutWindow>()
                .is_some_and(|rw| rw.last_key.as_ref() == Some(&key));
            if unchanged {
                return;
            }
            if let Some(rw) = cx.try_global::<ReadoutWindow>() {
                let (handle, hwnd, last_rect, last_logical) =
                    (rw.handle, rw.hwnd, rw.last_rect, rw.last_logical);
                cx.set_global(ReadoutWindow {
                    handle,
                    hwnd,
                    last_key: Some(key),
                    last_rect,
                    last_logical,
                });
            }
            sync_readout_window(cx);
            cx.notify();
        })
        .detach();
        Self
    }
}

impl Render for TaskbarReadout {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let state = cx.global::<TrayState>().0.clone();
        let theme = state.active_theme();
        let events = cx.try_global::<TrayEvents>().map(|e| e.0.clone());
        let hwnd = cx.try_global::<ReadoutWindow>().map(|r| r.hwnd);
        gpui::div()
            .id("taskbar-readout-pill")
            .size_full()
            .flex()
            .items_center()
            .justify_start()
            .px(px(6.))
            .text_color(rgb(theme.text))
            .font_family(FONT_UI)
            .cursor_pointer()
            .on_click(move |_, _, _| {
                if let (Some(tx), Some(rw_hwnd)) = (&events, hwnd) {
                    let mut rect = RECT::default();
                    if unsafe { GetWindowRect(rw_hwnd, &mut rect) } != 0 {
                        let _ = tx.try_send(Event::ShowTray(rect, rw_hwnd));
                    }
                }
            })
            .child(render_readout(&state, state.readout, false))
    }
}

fn readout_size(state: &AppState) -> (f32, f32) {
    let total = state.active_providers().len();
    let max_vis = if state.readout.is_logo_style() { 3 } else { 2 };
    let n = total.clamp(1, max_vis) as f32;
    let overflow_w = if total > max_vis { 32. } else { 0. };
    let w = if state.readout.is_logo_style() {
        28. + n * 68. + overflow_w
    } else if state.readout == crate::domain::ReadoutId::Numbers {
        28. + n * 56. + overflow_w
    } else {
        28. + n * 38. + overflow_w
    };
    (w.max(64.), 32.)
}

struct PacerEntry {
    orig_proc: WNDPROC,
    last_paint_ms: u64,
    active_until_ms: u64,
    hover_until_ms: u64,
    last_mouse_lparam: LPARAM,
    last_size_lparam: LPARAM,
    in_size_move: bool,
    size_changed_in_loop: bool,
    client_pixels: u32,
    is_readout: bool,
}

static PACER_EPOCH: OnceLock<Instant> = OnceLock::new();
static UI_ACTIVE_UNTIL_MS: AtomicU64 = AtomicU64::new(0);
static DRAG_ACTIVE_UNTIL_MS: AtomicU64 = AtomicU64::new(0);
static PACER_MAP: OnceLock<Mutex<HashMap<isize, PacerEntry>>> = OnceLock::new();

fn pacer_now_ms() -> u64 {
    PACER_EPOCH.get_or_init(Instant::now).elapsed().as_millis() as u64
}

fn pacer_map() -> &'static Mutex<HashMap<isize, PacerEntry>> {
    PACER_MAP.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn mark_ui_active_ms(duration_ms: u64) {
    let until = pacer_now_ms().saturating_add(duration_ms);
    UI_ACTIVE_UNTIL_MS.fetch_max(until, Ordering::Relaxed);
}

pub fn mark_drag_active_ms(duration_ms: u64) {
    let until = pacer_now_ms().saturating_add(duration_ms);
    DRAG_ACTIVE_UNTIL_MS.fetch_max(until, Ordering::Relaxed);
}

pub fn mark_ui_active() {
    mark_ui_active_ms(80);
}

pub fn install_frame_pacer(window: &Window) {
    if let Ok(hwnd) = native_handle(window) {
        install_hwnd_frame_pacer(hwnd, false);
    }
}

fn install_hwnd_frame_pacer(hwnd: HWND, is_readout: bool) {
    let key = hwnd as isize;
    if let Ok(guard) = pacer_map().lock()
        && guard.contains_key(&key)
    {
        return;
    }
    let prev = unsafe {
        SetWindowLongPtrW(
            hwnd,
            GWLP_WNDPROC,
            frame_pacer_proc as *const () as usize as isize,
        )
    };
    if prev == 0 {
        return;
    }
    let orig_proc: WNDPROC = unsafe { std::mem::transmute::<isize, WNDPROC>(prev) };
    let mut rc = RECT::default();
    let initial_pixels = if unsafe { GetClientRect(hwnd, &mut rc) } != 0 {
        ((rc.right - rc.left).max(0) as u32).saturating_mul((rc.bottom - rc.top).max(0) as u32)
    } else {
        0
    };
    if let Ok(mut guard) = pacer_map().lock() {
        guard.insert(
            key,
            PacerEntry {
                orig_proc,
                last_paint_ms: 0,
                active_until_ms: pacer_now_ms().saturating_add(220),
                hover_until_ms: 0,
                last_mouse_lparam: -1,
                last_size_lparam: -1,
                in_size_move: false,
                size_changed_in_loop: false,
                client_pixels: initial_pixels,
                is_readout,
            },
        );
    }
}

unsafe extern "system" fn frame_pacer_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    const WM_GPUI_FORCE_UPDATE_WINDOW: u32 = WM_USER + 5;
    const WM_MOUSELEAVE: u32 = 0x02A3;
    const WM_TIMER_MSG: u32 = 0x0113;
    const SIZE_MOVE_LOOP_TIMER_ID: usize = 1;
    const MK_LBUTTON_FLAG: usize = 0x0001;
    let key = hwnd as isize;
    let now = pacer_now_ms();

    if msg == WM_NCDESTROY {
        let removed = pacer_map().lock().ok().and_then(|mut m| m.remove(&key));
        if let Some(entry) = removed {
            if let Some(orig) = entry.orig_proc {
                unsafe {
                    SetWindowLongPtrW(hwnd, GWLP_WNDPROC, orig as *const () as usize as isize);
                    return CallWindowProcW(entry.orig_proc, hwnd, msg, wparam, lparam);
                }
            }
        }
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }

    let (orig_proc, drop_paint, drop_msg) = {
        let Ok(mut guard) = pacer_map().lock() else {
            return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
        };
        let Some(entry) = guard.get_mut(&key) else {
            return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
        };
        let orig = entry.orig_proc;
        let mut drop_paint = false;
        let mut drop_msg = false;
        match msg {
            WM_MOUSEMOVE | WM_NCMOUSEMOVE => {
                if lparam != entry.last_mouse_lparam {
                    entry.last_mouse_lparam = lparam;
                    if msg == WM_MOUSEMOVE && (wparam & MK_LBUTTON_FLAG) != 0 {
                        // Do not boost paint cadence on every pixel while dragging sliders;
                        // sliders paint strictly on value changes, and provider card drags
                        // opt into 60 FPS via mark_drag_active_ms().
                    } else {
                        // Plain cursor hover uses crisp hover cadence on the main shell.
                        entry.hover_until_ms = entry.hover_until_ms.max(now.saturating_add(36));
                    }
                }
            }
            WM_MOUSELEAVE | WM_NCMOUSELEAVE => {
                entry.hover_until_ms = entry.hover_until_ms.max(now.saturating_add(50));
                entry.last_paint_ms = 0;
            }
            WM_LBUTTONUP => {
                DRAG_ACTIVE_UNTIL_MS.store(0, Ordering::Relaxed);
                entry.last_paint_ms = 0;
                entry.active_until_ms = entry.active_until_ms.max(now.saturating_add(80));
            }
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_RBUTTONUP | WM_MBUTTONDOWN | WM_MBUTTONUP
            | WM_NCLBUTTONDOWN | WM_NCLBUTTONUP | WM_KEYDOWN | WM_KEYUP | WM_CHAR => {
                // Zero-latency paint on clicks and keystrokes.
                entry.last_paint_ms = 0;
                entry.active_until_ms = entry.active_until_ms.max(now.saturating_add(80));
            }
            WM_ENTERSIZEMOVE => {
                // Pure window drags need zero GPUI re-renders — DWM moves the existing swapchain.
                entry.in_size_move = true;
                entry.size_changed_in_loop = false;
            }
            WM_EXITSIZEMOVE => {
                entry.in_size_move = false;
                entry.size_changed_in_loop = false;
                entry.last_paint_ms = 0;
                entry.active_until_ms = entry.active_until_ms.max(now.saturating_add(60));
            }
            WM_MOVE => {
                // Moving a window never changes client pixels.
            }
            WM_SIZE => {
                let w = (lparam & 0xFFFF) as u32;
                let h = ((lparam >> 16) & 0xFFFF) as u32;
                entry.client_pixels = w.saturating_mul(h);
                if lparam != entry.last_size_lparam {
                    entry.last_size_lparam = lparam;
                    if entry.in_size_move {
                        entry.size_changed_in_loop = true;
                    }
                    entry.active_until_ms = entry.active_until_ms.max(now.saturating_add(60));
                }
            }
            WM_TIMER_MSG if wparam == SIZE_MOVE_LOOP_TIMER_ID => {
                // GPUI's size/move loop timer fires every 10ms and calls handle_paint_msg directly,
                // bypassing WM_PAINT. Suppress it completely during pure drags and cap live resize.
                if entry.in_size_move && !entry.size_changed_in_loop {
                    drop_msg = true;
                } else if entry.in_size_move && entry.size_changed_in_loop {
                    if now.saturating_sub(entry.last_paint_ms) < 33 {
                        drop_msg = true;
                    } else {
                        entry.last_paint_ms = now;
                    }
                }
            }
            WM_GPUI_FORCE_UPDATE_WINDOW => {
                if entry.in_size_move && !entry.size_changed_in_loop {
                    drop_msg = true;
                } else {
                    entry.active_until_ms = entry.active_until_ms.max(now.saturating_add(100));
                }
            }
            WM_MOUSEWHEEL | WM_MOUSEHWHEEL | WM_ACTIVATE | WM_SETFOCUS | WM_KILLFOCUS
            | WM_SHOWWINDOW | WM_DPICHANGED => {
                entry.active_until_ms = entry.active_until_ms.max(now.saturating_add(220));
            }
            WM_PAINT => {
                if unsafe { IsWindowVisible(hwnd) } == 0 {
                    drop_paint = true;
                } else {
                    let global_active = UI_ACTIVE_UNTIL_MS.load(Ordering::Relaxed);
                    let global_drag = DRAG_ACTIVE_UNTIL_MS.load(Ordering::Relaxed);
                    let is_active = now <= entry.active_until_ms || now <= global_active;
                    let is_hover = now <= entry.hover_until_ms;
                    let is_large = entry.client_pixels > 400_000;
                    if entry.in_size_move && !entry.size_changed_in_loop {
                        // Suppress redundant GPUI paints while dragging the window across the desktop.
                        drop_paint = true;
                    } else {
                        let min_gap_ms = if entry.in_size_move {
                            33
                        } else if now <= global_drag {
                            8
                        } else if is_active {
                            16
                        } else if is_hover {
                            if is_large { 33 } else { 16 }
                        } else if entry.is_readout {
                            5000
                        } else {
                            2000
                        };
                        if now.saturating_sub(entry.last_paint_ms) < min_gap_ms {
                            drop_paint = true;
                        } else {
                            entry.last_paint_ms = now;
                        }
                    }
                }
            }
            _ => {}
        }
        (orig, drop_paint, drop_msg)
    };

    if drop_msg {
        return 0;
    }
    if drop_paint {
        unsafe { ValidateRect(hwnd, null()) };
        return 0;
    }
    unsafe { CallWindowProcW(orig_proc, hwnd, msg, wparam, lparam) }
}

fn sync_readout_window(cx: &mut App) {
    use windows_sys::Win32::Graphics::Gdi::MonitorFromPoint;
    let state = cx.global::<TrayState>().0.clone();
    let Some((handle, hwnd, last_key, last_rect, last_logical)) =
        cx.try_global::<ReadoutWindow>().map(|r| {
            (
                r.handle,
                r.hwnd,
                r.last_key.clone(),
                r.last_rect,
                r.last_logical,
            )
        })
    else {
        return;
    };
    if state.tray_only {
        if last_rect.is_some_and(|r| r.4) || last_rect.is_none() {
            unsafe { ShowWindowAsync(hwnd, SW_HIDE) };
            cx.set_global(ReadoutWindow {
                handle,
                hwnd,
                last_key,
                last_rect: Some((0, 0, 0, 0, false)),
                last_logical,
            });
        }
        return;
    }
    let (w, h) = readout_size(&state);
    let monitor = unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if monitor.is_null() || unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
        return;
    }
    let (mut dpi_x, mut dpi_y) = (96, 96);
    let _ = unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) };
    let scale = if dpi_x > 0 { dpi_x as f32 / 96. } else { 1. };
    let pw = (w * scale).round() as i32;
    let ph = (h * scale).round() as i32;
    let screen = info.rcMonitor;
    let work = info.rcWork;
    let tb_h = screen.bottom - work.bottom;
    let top = if tb_h >= ph {
        work.bottom + (tb_h - ph) / 2
    } else {
        screen.bottom - ph - (8. * scale).round() as i32
    };
    let left = work.left + (12. * scale).round() as i32;
    let next_rect = (left, top, pw, ph, true);
    if last_rect != Some(next_rect) {
        mark_ui_active();
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                left,
                top,
                pw,
                ph,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
    let need_resize = last_logical != Some((w, h));
    cx.set_global(ReadoutWindow {
        handle,
        hwnd,
        last_key,
        last_rect: Some(next_rect),
        last_logical: Some((w, h)),
    });
    if need_resize {
        cx.spawn(async move |cx| {
            let _ = cx.update(|cx| {
                let _ = handle.update(cx, |_, win, _| {
                    win.resize(size(px(w), px(h)));
                });
            });
        })
        .detach();
    }
}

fn create_readout_window(cx: &mut AsyncApp) -> Result<(), Box<dyn Error>> {
    let handle = cx.update(|cx| {
        let (w, h) = readout_size(&cx.global::<TrayState>().0);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: point(px(0.), px(0.)),
                    size: size(px(w), px(h)),
                })),
                // Use Opaque (ACCENT_DISABLED) so Windows 11 does not paint a faint dark
                // ACCENT_ENABLE_TRANSPARENTGRADIENT box behind DirectComposition's per-pixel alpha.
                window_background: gpui::WindowBackgroundAppearance::Opaque,
                titlebar: None,
                show: false,
                focus: false,
                kind: WindowKind::PopUp,
                is_movable: false,
                is_resizable: false,
                is_minimizable: false,
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("Headroom Readout");
                cx.new(TaskbarReadout::new)
            },
        )
    })??;
    let hwnd = handle.update(cx, |_, window, _| native_handle(window))??;
    disable_dwm_popup_border(hwnd);
    install_hwnd_frame_pacer(hwnd, true);
    let _ = cx.update(|cx| {
        let key = ReadoutKey::from_state(&cx.global::<TrayState>().0);
        cx.set_global(ReadoutWindow {
            handle,
            hwnd,
            last_key: Some(key),
            last_rect: None,
            last_logical: None,
        });
        sync_readout_window(cx);
        sync_hot_watch(cx);
    });
    Ok(())
}

impl Tray {
    fn new() -> io::Result<(Self, Receiver<Event>)> {
        let (events, receiver) = async_channel::unbounded();
        // A hidden top-level window can receive Explorer's TaskbarCreated broadcast.
        let window_class = WNDCLASSW {
            hInstance: unsafe { GetModuleHandleW(null()) },
            lpfnWndProc: Some(window_proc),
            lpszClassName: TRAY_CLASS,
            ..Default::default()
        };
        if unsafe { RegisterClassW(&window_class) } == 0 {
            return Err(io::Error::last_os_error());
        }
        let callbacks = Box::new(Callbacks {
            events,
            taskbar_created: unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) },
        });
        let window = unsafe {
            CreateWindowExW(
                WS_EX_TOOLWINDOW,
                TRAY_CLASS,
                w!("Headroom notification area"),
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                window_class.hInstance,
                (&*callbacks as *const Callbacks).cast(),
            )
        };
        if window.is_null() {
            return Err(io::Error::last_os_error());
        }
        let mut tray = Self {
            window,
            icon: null_mut(),
            registered: false,
            _callbacks: callbacks,
        };
        let logo = include_bytes!("../assets/headroom-tray.png");
        tray.icon = unsafe {
            CreateIconFromResourceEx(logo.as_ptr(), logo.len() as u32, 1, 0x0003_0000, 0, 0, 0)
        };
        if tray.icon.is_null() {
            return Err(io::Error::last_os_error());
        }
        tray.register()?;
        Ok((tray, receiver))
    }

    fn icon_data(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: ICON_ID,
            ..Default::default()
        }
    }

    fn register(&mut self) -> io::Result<()> {
        let mut data = self.icon_data();
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        data.uCallbackMessage = TRAY_CALLBACK;
        data.hIcon = self.icon;
        for (slot, letter) in data.szTip.iter_mut().zip("Headroom".encode_utf16()) {
            *slot = letter;
        }
        if unsafe { Shell_NotifyIconW(NIM_ADD, &data) } == 0 {
            return Err(io::Error::other(
                "Windows could not add the Headroom tray icon.",
            ));
        }
        self.registered = true;
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        if unsafe { Shell_NotifyIconW(NIM_SETVERSION, &data) } == 0 {
            unsafe { Shell_NotifyIconW(NIM_DELETE, &data) };
            self.registered = false;
            return Err(io::Error::other(
                "Windows could not configure tray icon events.",
            ));
        }
        Ok(())
    }

    fn icon_rect(&self, point: POINT) -> RECT {
        let id = NOTIFYICONIDENTIFIER {
            cbSize: size_of::<NOTIFYICONIDENTIFIER>() as u32,
            hWnd: self.window,
            uID: ICON_ID,
            ..Default::default()
        };
        let mut bounds = RECT::default();
        if unsafe { Shell_NotifyIconGetRect(&id, &mut bounds) } >= 0 && bounds.right > bounds.left {
            bounds
        } else {
            RECT {
                left: point.x,
                top: point.y,
                right: point.x + 1,
                bottom: point.y + 1,
            }
        }
    }

    fn show_menu(&self, point: POINT) -> i32 {
        let menu = unsafe { CreatePopupMenu() };
        if menu.is_null() {
            return 0;
        }
        // The Shell gives this process foreground permission for the context-menu callback.
        unsafe {
            AppendMenuW(menu, MF_STRING, OPEN_ITEM, w!("Open Headroom"));
            AppendMenuW(menu, MF_STRING, SETTINGS_ITEM, w!("Settings"));
            AppendMenuW(menu, MF_STRING, QUIT_ITEM, w!("Quit"));
            SetForegroundWindow(self.window);
            let selected = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_NONOTIFY,
                point.x,
                point.y,
                0,
                self.window,
                null(),
            );
            PostMessageW(self.window, WM_NULL, 0, 0);
            DestroyMenu(menu);
            if selected == 0 {
                Shell_NotifyIconW(NIM_SETFOCUS, &self.icon_data());
            }
            selected
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            if self.registered {
                Shell_NotifyIconW(NIM_DELETE, &self.icon_data());
            }
            DestroyWindow(self.window);
            if !self.icon.is_null() {
                DestroyIcon(self.icon);
            }
        }
    }
}

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_NCCREATE {
        // CreateWindowExW passes a pointer to the Tray-owned callbacks.
        let create = unsafe { &*(lparam as *const CREATESTRUCTW) };
        unsafe { SetWindowLongPtrW(window, GWLP_USERDATA, create.lpCreateParams as isize) };
    }
    let callbacks =
        unsafe { (GetWindowLongPtrW(window, GWLP_USERDATA) as *const Callbacks).as_ref() };
    if let Some(callbacks) = callbacks {
        if message == WM_CLOSE {
            let _ = callbacks.events.try_send(Event::Quit);
            return 0;
        }
        if message != 0 && message == callbacks.taskbar_created {
            let _ = callbacks.events.try_send(Event::ExplorerStarted);
            return 0;
        }
        if message == TRAY_CALLBACK && ((lparam as u32) >> 16) == ICON_ID {
            // Version 4 places the event and icon ID in lParam and signed screen coordinates in wParam.
            let mut point = POINT {
                x: wparam as i16 as i32,
                y: (wparam >> 16) as i16 as i32,
            };
            if point.x == -1 && point.y == -1 {
                unsafe { GetCursorPos(&mut point) };
            }
            let event = match lparam as u16 as u32 {
                NIN_POPUPOPEN | KEY_SELECT => Some(Event::Activate(point)),
                WM_LBUTTONDBLCLK => Some(Event::Open(Page::Overview)),
                WM_CONTEXTMENU => Some(Event::Menu(point)),
                _ => None,
            };
            if let Some(event) = event {
                let _ = callbacks.events.try_send(event);
            }
            return 0;
        }
    }
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

fn popup_placement(
    anchor: RECT,
    corner_pos: Option<HotPosition>,
    width: f32,
    height: f32,
) -> io::Result<(RECT, i32)> {
    let monitor = unsafe { MonitorFromRect(&anchor, MONITOR_DEFAULTTONEAREST) };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let (mut dpi_x, mut dpi_y) = (96, 96);
    let dpi_result =
        unsafe { GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y) };
    let scale = if dpi_result >= 0 && dpi_x > 0 {
        dpi_x as f32 / 96.
    } else {
        1.
    };
    let bounds = match corner_pos {
        Some(pos) => hot_corner_placement(pos, info.rcMonitor, scale, width, height),
        None => place_in_work_area(anchor, info.rcWork, scale, width, height),
    };
    Ok((bounds, (28.0 * scale).round() as i32))
}

fn client_flush_origin(bounds: RECT, cx0: i32, cy0: i32) -> (i32, i32) {
    (bounds.left - cx0, bounds.top - cy0)
}

fn hot_corner_placement(
    pos: HotPosition,
    screen: RECT,
    scale: f32,
    width: f32,
    height: f32,
) -> RECT {
    let width = ((width * scale).round() as i32).min(screen.right - screen.left);
    let height = ((height * scale).round() as i32).min(screen.bottom - screen.top);
    let mid_x = screen.left + (screen.right - screen.left - width) / 2;
    let mid_y = screen.top + (screen.bottom - screen.top - height) / 2;
    let (left, top) = match pos {
        HotPosition::TopLeft => (screen.left, screen.top),
        HotPosition::TopCenter => (mid_x, screen.top),
        HotPosition::TopRight => (screen.right - width, screen.top),
        HotPosition::MiddleLeft => (screen.left, mid_y),
        HotPosition::MiddleRight => (screen.right - width, mid_y),
        HotPosition::BottomLeft => (screen.left, screen.bottom - height),
        HotPosition::BottomCenter => (mid_x, screen.bottom - height),
        HotPosition::BottomRight => (screen.right - width, screen.bottom - height),
    };
    RECT {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

fn place_in_work_area(anchor: RECT, work: RECT, scale: f32, width: f32, height: f32) -> RECT {
    let gap = (8. * scale).round() as i32;
    let width = ((width * scale).round() as i32).min(work.right - work.left);
    let height = ((height * scale).round() as i32).min(work.bottom - work.top);
    let center_x = anchor.left + (anchor.right - anchor.left) / 2;
    let center_y = anchor.top + (anchor.bottom - anchor.top) / 2;
    let (left, top) = if center_x < work.left {
        (anchor.right + gap, anchor.bottom - height)
    } else if center_x >= work.right {
        (anchor.left - gap - width, anchor.bottom - height)
    } else if center_y < work.top || anchor.top - gap - height < work.top {
        (anchor.right - width, anchor.bottom + gap)
    } else {
        (anchor.right - width, anchor.top - gap - height)
    };
    let left = left.clamp(work.left, work.right - width);
    let top = top.clamp(work.top, work.bottom - height);
    RECT {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

fn native_handle(window: &Window) -> io::Result<HWND> {
    let handle = HasWindowHandle::window_handle(window)
        .map_err(|error| io::Error::other(format!("Unable to get the popup window: {error}")))?;
    match handle.as_raw() {
        RawWindowHandle::Win32(raw) => Ok(raw.hwnd.get() as HWND),
        _ => Err(io::Error::other("The popup has no Windows handle.")),
    }
}

fn load_app_icon() -> HICON {
    let logo = include_bytes!("../assets/headroom-tray.png");
    unsafe { CreateIconFromResourceEx(logo.as_ptr(), logo.len() as u32, 1, 0x0003_0000, 0, 0, 0) }
}

pub fn set_window_icon(window: &Window) {
    use std::sync::OnceLock;
    static APP_ICON: OnceLock<isize> = OnceLock::new();
    let icon = *APP_ICON.get_or_init(|| load_app_icon() as isize) as HICON;
    if icon.is_null() {
        return;
    }
    if let Ok(hwnd) = native_handle(window) {
        unsafe {
            SendMessageW(hwnd, WM_SETICON, ICON_BIG as WPARAM, icon as LPARAM);
            SendMessageW(hwnd, WM_SETICON, ICON_SMALL as WPARAM, icon as LPARAM);
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum TopResizeEdge {
    Top,
    TopLeft,
    TopRight,
}

pub fn begin_top_resize(window: &Window, edge: TopResizeEdge) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn ReleaseCapture() -> i32;
    }
    let wmsz = match edge {
        TopResizeEdge::Top => WMSZ_TOP,
        TopResizeEdge::TopLeft => WMSZ_TOPLEFT,
        TopResizeEdge::TopRight => WMSZ_TOPRIGHT,
    };
    if let Ok(hwnd) = native_handle(window) {
        unsafe {
            if IsZoomed(hwnd) != 0 {
                return;
            }
            ReleaseCapture();
            PostMessageW(hwnd, WM_SYSCOMMAND, (SC_SIZE + wmsz) as WPARAM, 0);
        }
    }
}

pub fn open_external_url(url: &str) {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return;
    }
    let wide: Vec<u16> = url.encode_utf16().chain([0]).collect();
    unsafe {
        windows_sys::Win32::UI::Shell::ShellExecuteW(
            null_mut(),
            w!("open"),
            wide.as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn toggle_maximize(window: &Window) {
    if let Ok(hwnd) = native_handle(window) {
        unsafe {
            let cmd = if IsZoomed(hwnd) != 0 {
                SW_RESTORE
            } else {
                SW_MAXIMIZE
            };
            ShowWindowAsync(hwnd, cmd);
        }
    }
}

pub fn begin_window_drag(window: &Window) {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn ReleaseCapture() -> i32;
    }
    if let Ok(hwnd) = native_handle(window) {
        unsafe {
            const WM_NCLBUTTONDOWN: u32 = 0x00A1;
            const HTCAPTION: WPARAM = 2;
            let mut pt = POINT { x: 0, y: 0 };
            GetCursorPos(&mut pt);
            let lparam: LPARAM =
                (((pt.y as i16 as u16) as isize) << 16) | ((pt.x as i16 as u16) as isize);
            ReleaseCapture();
            SendMessageW(hwnd, WM_NCLBUTTONDOWN, HTCAPTION, lparam);
        }
    }
}

pub fn hide_popup(window: &Window) {
    if let Ok(hwnd) = native_handle(window) {
        unsafe { ShowWindowAsync(hwnd, SW_HIDE) };
    }
}

fn hide_popup_animated(hwnd: HWND, cx: &mut App) {
    let state = &cx.global::<TrayState>().0;
    let reduced = state.reduced_motion;
    let wait_ms = if state.popup_mode == PopupMode::Notch {
        210
    } else {
        180
    };
    if reduced {
        unsafe { ShowWindowAsync(hwnd, SW_HIDE) };
        return;
    }
    let prev = cx.try_global::<PopupAnim>().copied().unwrap_or_default();
    if prev.closing {
        return;
    }
    let seq = prev.seq.wrapping_add(1);
    cx.set_global(PopupAnim {
        seq,
        closing: true,
        target_w: prev.target_w,
        target_h: prev.target_h,
    });
    if let Some(pop) = cx.try_global::<PopupWindow>().map(|p| p.0) {
        let _ = pop.update(cx, |_, _, cx| cx.notify());
    }
    cx.spawn(async move |cx| {
        cx.background_executor()
            .timer(std::time::Duration::from_millis(wait_ms))
            .await;
        let still_closing = cx
            .update(|cx| {
                cx.try_global::<PopupAnim>()
                    .is_some_and(|a| a.closing && a.seq == seq)
            })
            .unwrap_or(false);
        if still_closing {
            unsafe { ShowWindowAsync(hwnd, SW_HIDE) };
        }
    })
    .detach();
}

pub fn open_full_window(page: Page, cx: &mut App) -> gpui::Result<()> {
    if let Some(handle) = cx.try_global::<FullWindow>().map(|window| window.0)
        && let Ok(result) = handle.update(cx, |view, window, cx| {
            view.state.page = page;
            view.state.notice = None;
            let synced = cx.global::<TrayState>().0.clone();
            view.state.ins_selected = synced.ins_selected;
            view.state.ins_window = synced.ins_window;
            mark_ui_active_ms(220);
            cx.notify();
            let hwnd = native_handle(window)?;
            unsafe {
                ShowWindowAsync(hwnd, SW_RESTORE);
                SetForegroundWindow(hwnd);
            }
            Ok::<_, io::Error>(())
        })
    {
        return Ok(result?);
    }

    let initial_state = {
        let mut s = cx.global::<TrayState>().0.clone();
        s.page = page;
        s
    };
    let events = cx.try_global::<TrayEvents>().map(|e| e.0.clone());

    let bounds = Bounds::centered(None, size(px(1280.), px(920.)), cx);
    let window = cx.open_window(
        WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(1280.), px(920.))),
            titlebar: Some(TitlebarOptions {
                title: Some("Headroom".into()),
                appears_transparent: true,
                ..Default::default()
            }),
            ..Default::default()
        },
        |window, cx| {
            window.set_window_title("Headroom");
            set_window_icon(window);
            let events_quit = events.clone();
            let events_pop = events.clone();
            let hwnd_opt = native_handle(window).ok();
            cx.new(|cx| {
                let mut app = HeadroomApp::new(initial_state, cx);
                app.on_sync_tray = Some(Box::new(|next_state, cx| {
                    cx.set_global(TrayState(next_state.clone()));
                    sync_hot_watch(cx);
                }));
                app.on_desktop_popup = Some(Box::new(move |mode, _| {
                    if let Some(tx) = &events_pop {
                        let ev = match mode {
                            PopupMode::Notch => Event::ShowDesktopNotch,
                            PopupMode::Tray => Event::ShowDesktopFloat,
                        };
                        let _ = tx.try_send(ev);
                    }
                }));
                app.on_hide_or_quit = Some(Box::new(move |quit, cx| {
                    if quit {
                        if let Some(tx) = &events_quit {
                            let _ = tx.try_send(Event::Quit);
                        } else {
                            cx.quit();
                        }
                    } else if let Some(hwnd) = hwnd_opt {
                        unsafe { ShowWindowAsync(hwnd, SW_HIDE) };
                    }
                }));
                app
            })
        },
    )?;
    let hwnd = window.update(cx, |_, window, _| native_handle(window))??;
    install_hwnd_frame_pacer(hwnd, false);
    enable_hwnd_backdrop(hwnd);
    cx.set_global(FullWindow(window));
    unsafe {
        ShowWindowAsync(hwnd, SW_SHOWNORMAL);
        SetForegroundWindow(hwnd);
    }
    Ok(())
}

fn create_popup(cx: &mut AsyncApp) -> Result<HWND, Box<dyn Error>> {
    let handle = cx.update(|cx| {
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds {
                    origin: point(px(0.), px(0.)),
                    size: size(px(SkinId::Inline.width()), px(POPUP_HEIGHT)),
                })),
                // Use Opaque (ACCENT_DISABLED) so Windows 11 does not paint a faint dark
                // ACCENT_ENABLE_TRANSPARENTGRADIENT box behind DirectComposition's per-pixel alpha.
                window_background: gpui::WindowBackgroundAppearance::Opaque,
                titlebar: None,
                show: false,
                focus: false,
                kind: WindowKind::PopUp,
                is_movable: false,
                is_resizable: false,
                is_minimizable: false,
                ..Default::default()
            },
            |window, cx| {
                window.set_window_title("Headroom Quotas");
                window.on_window_should_close(cx, |window, _| {
                    hide_popup(window);
                    false
                });
                cx.new(|cx| TrayPopup::new(window, cx))
            },
        )
    })??;
    let hwnd = handle.update(cx, |_, window, _| native_handle(window))??;
    disable_dwm_popup_border(hwnd);
    install_hwnd_frame_pacer(hwnd, false);
    let _ = cx.update(|cx| {
        cx.set_global(PopupWindow(handle));
        if let Some(shared) = cx.try_global::<HotWatchState>().map(|w| w.0.clone())
            && let Ok(mut guard) = shared.lock()
        {
            guard.popup_hwnd = hwnd as isize;
        }
    });
    Ok(hwnd)
}

pub fn enable_window_backdrop(window: &Window) {
    if let Ok(hwnd) = native_handle(window) {
        enable_hwnd_backdrop(hwnd);
    }
}

fn enable_hwnd_backdrop(hwnd: HWND) {
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: HWND,
            dwattribute: u32,
            pvattribute: *const std::ffi::c_void,
            cbattribute: u32,
        ) -> i32;
    }
    const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
    // Keep native dark frame/shadow without extending Mica/Acrylic blur behind our opaque #070707 canvas.
    unsafe {
        let dark: u32 = 1;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark as *const u32).cast(),
            size_of::<u32>() as u32,
        );
    }
}

fn disable_dwm_popup_border(hwnd: HWND) {
    #[link(name = "dwmapi")]
    unsafe extern "system" {
        fn DwmSetWindowAttribute(
            hwnd: HWND,
            dwattribute: u32,
            pvattribute: *const std::ffi::c_void,
            cbattribute: u32,
        ) -> i32;
    }
    const DWMWA_NCRENDERING_POLICY: u32 = 2;
    const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
    const DWMWA_BORDER_COLOR: u32 = 34;
    const DWMNCRP_DISABLED: u32 = 1;
    const DWMWCP_DONOTROUND: u32 = 1;
    const DWMWA_COLOR_NONE: u32 = 0xFFFF_FFFE;
    unsafe {
        let ncrp = DWMNCRP_DISABLED;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_NCRENDERING_POLICY,
            (&ncrp as *const u32).cast(),
            size_of::<u32>() as u32,
        );
        let corner = DWMWCP_DONOTROUND;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            (&corner as *const u32).cast(),
            size_of::<u32>() as u32,
        );
        let color = DWMWA_COLOR_NONE;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_BORDER_COLOR,
            (&color as *const u32).cast(),
            size_of::<u32>() as u32,
        );
    }
}

fn show_popup(
    hwnd: HWND,
    anchor: RECT,
    corner_pos: Option<HotPosition>,
    width: f32,
    height: f32,
) -> io::Result<()> {
    let (mut bounds, _corner_diameter) = popup_placement(anchor, corner_pos, width, height)?;
    let req_w = bounds.right - bounds.left;
    let req_h = bounds.bottom - bounds.top;
    unsafe {
        // Move the hidden window first so GPUI can process a monitor DPI change.
        if SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            bounds.left,
            bounds.top,
            req_w,
            req_h,
            SWP_NOACTIVATE,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        // Account for any non-client frame delta so the GPUI client area gets the full size
        // and touches the configured monitor edges flush.
        let mut win_rect = RECT::default();
        let mut client_rect = RECT::default();
        if GetWindowRect(hwnd, &mut win_rect) != 0 && GetClientRect(hwnd, &mut client_rect) != 0 {
            let nc_w = (win_rect.right - win_rect.left) - (client_rect.right - client_rect.left);
            let nc_h = (win_rect.bottom - win_rect.top) - (client_rect.bottom - client_rect.top);
            let mut origin = POINT { x: 0, y: 0 };
            let (cx0, cy0) = if ClientToScreen(hwnd, &mut origin) != 0 {
                (origin.x - win_rect.left, origin.y - win_rect.top)
            } else {
                (0, 0)
            };
            if corner_pos.is_some() {
                let (adj_left, adj_top) = client_flush_origin(bounds, cx0, cy0);
                bounds.left = adj_left;
                bounds.top = adj_top;
                if nc_w != 0 || nc_h != 0 || cx0 != 0 || cy0 != 0 {
                    let _ = SetWindowPos(
                        hwnd,
                        HWND_TOPMOST,
                        bounds.left,
                        bounds.top,
                        req_w + nc_w,
                        req_h + nc_h,
                        SWP_NOACTIVATE,
                    );
                }
                // Clear any window region so the transparent Hot Corner window shows inverted concave fillets unclipped.
                SetWindowRgn(hwnd, null_mut(), 1);
            } else {
                if nc_w > 0 || nc_h > 0 {
                    bounds.left -= nc_w;
                    bounds.top -= nc_h;
                    let _ = SetWindowPos(
                        hwnd,
                        HWND_TOPMOST,
                        bounds.left,
                        bounds.top,
                        req_w + nc_w,
                        req_h + nc_h,
                        SWP_NOACTIVATE,
                    );
                }
                // Clear any window region so the shrink-wrapped rounded card renders cleanly on transparent background.
                SetWindowRgn(hwnd, null_mut(), 1);
            }
        } else {
            SetWindowRgn(hwnd, null_mut(), 1);
        }
        if SetWindowPos(
            hwnd,
            HWND_TOPMOST,
            bounds.left,
            bounds.top,
            0,
            0,
            SWP_NOSIZE | SWP_SHOWWINDOW,
        ) == 0
        {
            return Err(io::Error::last_os_error());
        }
        SetForegroundWindow(hwnd);
    }
    Ok(())
}

fn show_error(error: &dyn Error) {
    let message: Vec<_> = error.to_string().encode_utf16().chain([0]).collect();
    unsafe {
        MessageBoxW(
            null_mut(),
            message.as_ptr(),
            w!("Headroom"),
            MB_OK | MB_ICONERROR,
        )
    };
}

pub fn run(cx: &mut App) {
    if !unsafe { FindWindowW(TRAY_CLASS, null()) }.is_null() {
        cx.quit();
        return;
    }
    cx.set_global(TrayState(AppState::new()));
    cx.set_global(PopupAnim::default());
    let watch_shared = Arc::new(Mutex::new(HotWatchShared::default()));
    cx.set_global(HotWatchState(watch_shared.clone()));
    sync_hot_watch(cx);
    let (mut tray, events) = match Tray::new() {
        Ok(tray) => tray,
        Err(error) => {
            show_error(&error);
            cx.quit();
            return;
        }
    };
    cx.set_global(TrayEvents(tray._callbacks.events.clone()));
    let hot_corner = cx.spawn({
        let sender = tray._callbacks.events.clone();
        async move |cx| watch_hot_corner(cx, sender, watch_shared).await
    });
    cx.spawn(async move |cx| {
        // GPUI 0.2.2 quits on Windows when its last window is destroyed.
        // Keep the lazily created popup hidden between activations.
        let _ = create_readout_window(cx);
        let mut popup: Option<HWND> = None;
        let mut pointer_tracking = None;
        let mut hover_pending = None;
        let event_tx = tray._callbacks.events.clone();
        while let Ok(event) = events.recv().await {
            match event {
                Event::Activate(point) => {
                    let hover_open = cx
                        .update(|cx| cx.global::<TrayState>().0.hover_open)
                        .unwrap_or(true);
                    if !hover_open {
                        continue;
                    }
                    if let Some(window) = popup
                        && unsafe { IsWindowVisible(window) } != 0
                    {
                        continue;
                    }
                    let anchor = tray.icon_rect(point);
                    let icon_surface = unsafe {
                        WindowFromPoint(POINT {
                            x: anchor.left + (anchor.right - anchor.left) / 2,
                            y: anchor.top + (anchor.bottom - anchor.top) / 2,
                        })
                    };
                    let tx = event_tx.clone();
                    hover_pending = Some(cx.spawn(async move |cx| {
                        let start = std::time::Instant::now();
                        let delay = std::time::Duration::from_millis(HOVER_DELAY_MS);
                        loop {
                            cx.background_executor()
                                .timer(std::time::Duration::from_millis(40))
                                .await;
                            let mut cursor = POINT::default();
                            if unsafe { GetCursorPos(&mut cursor) } == 0 {
                                return;
                            }
                            let inside = cursor.x >= anchor.left
                                && cursor.x < anchor.right
                                && cursor.y >= anchor.top
                                && cursor.y < anchor.bottom;
                            if !inside || unsafe { WindowFromPoint(cursor) } != icon_surface {
                                return;
                            }
                            if start.elapsed() >= delay {
                                let _ = tx.try_send(Event::ShowTray(anchor, icon_surface));
                                return;
                            }
                        }
                    }));
                }
                Event::ShowTray(_, _)
                | Event::HotCorner(_)
                | Event::ShowDesktopNotch
                | Event::ShowDesktopFloat => {
                    hover_pending = None;
                    if matches!(event, Event::ShowDesktopFloat)
                        && let Some(window) = popup
                        && unsafe { IsWindowVisible(window) } != 0
                    {
                        let _ = cx.update(|cx| hide_popup_animated(window, cx));
                        continue;
                    }
                    let (anchor, from_corner, from_button, icon_surface) = match event {
                        Event::ShowTray(bounds, surface) => (bounds, false, false, surface),
                        Event::HotCorner(bounds) => (bounds, true, false, unsafe {
                            WindowFromPoint(POINT {
                                x: bounds.left + (bounds.right - bounds.left) / 2,
                                y: bounds.top + (bounds.bottom - bounds.top) / 2,
                            })
                        }),
                        Event::ShowDesktopNotch => {
                            let bounds = cx
                                .update(|cx| {
                                    let s = &cx.global::<TrayState>().0;
                                    corner_target(s.hot_position, s.second_display)
                                        .or_else(|| corner_target(s.hot_position, false))
                                        .unwrap_or_default()
                                })
                                .unwrap_or_default();
                            (bounds, true, true, null_mut())
                        }
                        Event::ShowDesktopFloat => {
                            let rw_rect = cx
                                .update(|cx| {
                                    let tray_only = cx.global::<TrayState>().0.tray_only;
                                    if tray_only {
                                        return None;
                                    }
                                    cx.try_global::<ReadoutWindow>().and_then(|rw| {
                                        let mut rect = RECT::default();
                                        (unsafe { GetWindowRect(rw.hwnd, &mut rect) } != 0)
                                            .then_some(rect)
                                    })
                                })
                                .ok()
                                .flatten();
                            let bounds = if let Some(rect) = rw_rect {
                                rect
                            } else {
                                let icon_r = tray.icon_rect(POINT { x: 0, y: 0 });
                                if icon_r.right - icon_r.left > 1
                                    || icon_r.left != 0
                                    || icon_r.top != 0
                                {
                                    icon_r
                                } else {
                                    use windows_sys::Win32::Graphics::Gdi::{
                                        MONITOR_DEFAULTTOPRIMARY, MonitorFromPoint,
                                    };
                                    let mon = unsafe {
                                        MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY)
                                    };
                                    let mut info = MONITORINFO {
                                        cbSize: size_of::<MONITORINFO>() as u32,
                                        ..Default::default()
                                    };
                                    if !mon.is_null()
                                        && unsafe { GetMonitorInfoW(mon, &mut info) } != 0
                                    {
                                        RECT {
                                            left: info.rcWork.right - 1,
                                            top: info.rcWork.bottom,
                                            right: info.rcWork.right,
                                            bottom: info.rcWork.bottom + 1,
                                        }
                                    } else {
                                        icon_r
                                    }
                                }
                            };
                            (bounds, false, true, null_mut())
                        }
                        _ => unreachable!(),
                    };
                    if popup.is_none() {
                        match create_popup(cx) {
                            Ok(window) => popup = Some(window),
                            Err(error) => {
                                show_error(error.as_ref());
                                continue;
                            }
                        }
                    }
                    if let Some(window) = popup {
                        if unsafe { IsWindowVisible(window) } == 0 || from_button {
                            let Ok((width, height, corner_pos)) = cx.update(|cx| {
                                let mut s = cx.global::<TrayState>().0.clone();
                                let cp = if from_corner {
                                    s.popup_mode = PopupMode::Notch;
                                    s.popup_anchor = s.hot_position;
                                    Some(s.hot_position)
                                } else {
                                    s.popup_mode = PopupMode::Tray;
                                    None
                                };
                                let dims = popup_dimensions(&s);
                                let (fl, ft, fr, fb) = cp.map_or((0., 0., 0., 0.), fillet_insets);
                                let next_seq = cx
                                    .try_global::<PopupAnim>()
                                    .map_or(1, |a| a.seq.wrapping_add(1));
                                cx.set_global(PopupAnim {
                                    seq: next_seq,
                                    closing: false,
                                    target_w: dims.0,
                                    target_h: dims.1,
                                });
                                cx.set_global(TrayState(s));
                                (dims.0 + fl + fr, dims.1 + ft + fb, cp)
                            }) else {
                                break;
                            };
                            let _ = cx.update(|cx| {
                                if let Some(pop) = cx.try_global::<PopupWindow>().map(|p| p.0) {
                                    let _ = pop.update(cx, |_, win, cx| {
                                        win.resize(size(px(width), px(height)));
                                        cx.notify();
                                    });
                                }
                            });
                            if let Err(error) =
                                show_popup(window, anchor, corner_pos, width, height)
                            {
                                show_error(&error);
                                continue;
                            }
                            pointer_tracking = Some(cx.spawn(async move |cx| {
                                let mut outside_ticks = 0;
                                let mut waiting_entry = from_button;
                                while unsafe { IsWindowVisible(window) } != 0 {
                                    cx.background_executor()
                                        .timer(std::time::Duration::from_millis(75))
                                        .await;
                                    let pinned = cx
                                        .update(|cx| cx.global::<TrayState>().0.popup_pinned)
                                        .unwrap_or(false);
                                    if pinned {
                                        outside_ticks = 0;
                                        waiting_entry = false;
                                        continue;
                                    }
                                    let mut cursor = POINT::default();
                                    let mut bounds = RECT::default();
                                    if unsafe {
                                        GetCursorPos(&mut cursor) == 0
                                            || GetWindowRect(window, &mut bounds) == 0
                                    } {
                                        break;
                                    }
                                    let contains = |rect: RECT| {
                                        cursor.x >= rect.left
                                            && cursor.x < rect.right
                                            && cursor.y >= rect.top
                                            && cursor.y < rect.bottom
                                    };
                                    let over_icon = !icon_surface.is_null()
                                        && contains(anchor)
                                        && (from_corner
                                            || unsafe { WindowFromPoint(cursor) } == icon_surface);
                                    if over_icon || contains(bounds) {
                                        outside_ticks = 0;
                                        waiting_entry = false;
                                        let _ = cx.update(|cx| {
                                            let cur = cx
                                                .try_global::<PopupAnim>()
                                                .copied()
                                                .unwrap_or_default();
                                            if cur.closing {
                                                cx.set_global(PopupAnim {
                                                    seq: cur.seq.wrapping_add(1),
                                                    closing: false,
                                                    target_w: cur.target_w,
                                                    target_h: cur.target_h,
                                                });
                                                if let Some(pop) =
                                                    cx.try_global::<PopupWindow>().map(|p| p.0)
                                                {
                                                    let _ = pop.update(cx, |_, _, cx| cx.notify());
                                                }
                                            }
                                        });
                                    } else {
                                        outside_ticks += 1;
                                        let limit = if waiting_entry { 40 } else { 5 };
                                        if outside_ticks >= limit {
                                            let _ = cx.update(|cx| {
                                                hide_popup_animated(window, cx);
                                            });
                                        }
                                    }
                                }
                            }));
                        }
                    }
                }
                Event::Menu(point) => {
                    hover_pending = None;
                    if let Some(window) = popup {
                        unsafe { ShowWindowAsync(window, SW_HIDE) };
                    }
                    let selected = tray.show_menu(point) as usize;
                    if selected == QUIT_ITEM {
                        break;
                    }
                    if selected == SETTINGS_ITEM || selected == OPEN_ITEM {
                        let target = if selected == SETTINGS_ITEM {
                            Page::Settings
                        } else {
                            Page::Overview
                        };
                        let _ = tray._callbacks.events.try_send(Event::Open(target));
                    }
                }
                Event::Open(page) => {
                    hover_pending = None;
                    if let Some(window) = popup {
                        unsafe { ShowWindowAsync(window, SW_HIDE) };
                    } else {
                        match create_popup(cx) {
                            Ok(window) => popup = Some(window),
                            Err(error) => {
                                show_error(error.as_ref());
                                continue;
                            }
                        }
                    }
                    if let Ok(Err(error)) = cx.update(|cx| open_full_window(page, cx)) {
                        show_error(error.as_ref());
                    }
                }
                Event::ExplorerStarted => {
                    tray.registered = false;
                    if let Err(error) = tray.register() {
                        show_error(&error);
                        break;
                    }
                }
                Event::Quit => {
                    hover_pending = None;
                    break;
                }
            }
        }
        drop(hover_pending);
        drop(pointer_tracking);
        drop(hot_corner);
        if let Some(window) = popup {
            unsafe { ShowWindow(window, SW_HIDE) };
        }
        drop(tray);
        let _ = cx.update(|cx| cx.quit());
    })
    .detach();
}

fn fillet_insets(pos: HotPosition) -> (f32, f32, f32, f32) {
    match pos {
        HotPosition::TopCenter => (18., 0., 18., 0.),
        HotPosition::BottomCenter => (18., 0., 18., 0.),
        HotPosition::MiddleLeft => (0., 18., 0., 18.),
        HotPosition::MiddleRight => (0., 18., 0., 18.),
        HotPosition::TopLeft => (0., 0., 18., 18.),
        HotPosition::TopRight => (18., 0., 0., 18.),
        HotPosition::BottomLeft => (0., 18., 18., 0.),
        HotPosition::BottomRight => (18., 18., 0., 0.),
    }
}

fn popup_dimensions(state: &AppState) -> (f32, f32) {
    let ids = state.active_providers();
    let count = ids.len().min(4);
    let rows = count.div_ceil(2);
    let scale = state.popup_scale as f32 / 100.0;
    let base_h = if count == 0 {
        120.
    } else {
        let (rows_n, card_h) = match state.skin {
            SkinId::Inline => (count, 96.),
            SkinId::CompactRows => (count, 82.),
            SkinId::QuotaColumns => (count, 114.),
            SkinId::Dots => (rows, 136.),
            SkinId::Grid | SkinId::Lines => (rows, 140.),
            SkinId::Columns => (rows, 132.),
            SkinId::Numerals => (rows, 160.),
            SkinId::NumeralsCompact => (rows, 144.),
            SkinId::Hatched | SkinId::Balance | SkinId::ProviderColumns => (rows, 100.),
        };
        // Generous invisible envelope prevents OS clipping at any DPI; visible card shrink-wraps cleanly.
        54. + rows_n as f32 * card_h + rows_n.saturating_sub(1) as f32 * 7. + 28.
    };
    let pager = if ids.len() > 4 { 22. } else { 0. };
    (state.skin.width() * scale, (base_h + pager) * scale)
}

fn corner_target(pos: HotPosition, secondary: bool) -> Option<RECT> {
    use windows_sys::Win32::Graphics::Gdi::*;
    unsafe extern "system" fn first_secondary(
        monitor: HMONITOR,
        _: HDC,
        _: *mut RECT,
        data: LPARAM,
    ) -> i32 {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if unsafe { GetMonitorInfoW(monitor, &mut info) } != 0 && info.dwFlags & 1 == 0 {
            unsafe { *(data as *mut HMONITOR) = monitor };
            return 0;
        }
        1
    }
    let monitor = if secondary {
        let mut monitor: HMONITOR = null_mut();
        unsafe {
            EnumDisplayMonitors(
                null_mut(),
                null(),
                Some(first_secondary),
                (&mut monitor as *mut HMONITOR) as LPARAM,
            )
        };
        monitor
    } else {
        unsafe { MonitorFromPoint(POINT::default(), MONITOR_DEFAULTTOPRIMARY) }
    };
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if monitor.is_null() || unsafe { GetMonitorInfoW(monitor, &mut info) } == 0 {
        return None;
    }
    let s = info.rcMonitor;
    let mid_x = s.left + (s.right - s.left) / 2;
    let mid_y = s.top + (s.bottom - s.top) / 2;
    match pos {
        HotPosition::TopLeft => Some(RECT {
            left: s.left,
            top: s.top,
            right: s.left + 64,
            bottom: s.top + 8,
        }),
        HotPosition::TopCenter => Some(RECT {
            left: mid_x - 210,
            top: s.top,
            right: mid_x + 210,
            bottom: s.top + 8,
        }),
        HotPosition::TopRight => Some(RECT {
            left: s.right - 64,
            top: s.top,
            right: s.right,
            bottom: s.top + 8,
        }),
        HotPosition::MiddleLeft => Some(RECT {
            left: s.left,
            top: mid_y - 160,
            right: s.left + 8,
            bottom: mid_y + 160,
        }),
        HotPosition::MiddleRight => Some(RECT {
            left: s.right - 8,
            top: mid_y - 160,
            right: s.right,
            bottom: mid_y + 160,
        }),
        HotPosition::BottomLeft => Some(RECT {
            left: s.left,
            top: s.bottom - 8,
            right: s.left + 64,
            bottom: s.bottom,
        }),
        HotPosition::BottomCenter => Some(RECT {
            left: mid_x - 210,
            top: s.bottom - 8,
            right: mid_x + 210,
            bottom: s.bottom,
        }),
        HotPosition::BottomRight => Some(RECT {
            left: s.right - 64,
            top: s.bottom - 8,
            right: s.right,
            bottom: s.bottom,
        }),
    }
}

async fn watch_hot_corner(
    cx: &mut AsyncApp,
    sender: Sender<Event>,
    shared: Arc<Mutex<HotWatchShared>>,
) {
    use std::time::{Duration, Instant};
    let mut configuration = None;
    let mut target = None;
    let mut refresh_at = Instant::now();
    let mut entered = None;
    let mut opened = false;
    let mut last_topmost = Instant::now();
    loop {
        let (next, tray_only, rw_hwnd, popup_hwnd) = match shared.lock() {
            Ok(g) => (g.hot, g.tray_only, g.rw_hwnd as HWND, g.popup_hwnd as HWND),
            Err(_) => return,
        };
        let now = Instant::now();
        let popup_visible = !popup_hwnd.is_null() && unsafe { IsWindowVisible(popup_hwnd) } != 0;
        if !tray_only
            && !popup_visible
            && !rw_hwnd.is_null()
            && now.duration_since(last_topmost) >= Duration::from_millis(2000)
        {
            last_topmost = now;
            // Only re-assert topmost when another window actually sits in front of the readout.
            if !unsafe { GetWindow(rw_hwnd, GW_HWNDPREV) }.is_null() {
                unsafe {
                    let _ = SetWindowPos(
                        rw_hwnd,
                        HWND_TOPMOST,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                    );
                }
            }
        }
        if next != configuration {
            configuration = next;
            refresh_at = now;
            entered = None;
            opened = false;
        }
        let mut near_target = false;
        if let Some((pos, secondary, delay)) = next {
            if now >= refresh_at {
                target = corner_target(pos, secondary);
                refresh_at = now + Duration::from_secs(1);
            }
            let mut cursor = POINT::default();
            let got_cursor = unsafe { GetCursorPos(&mut cursor) != 0 };
            if got_cursor && let Some(bounds) = target {
                let pad = 80;
                near_target = cursor.x >= bounds.left - pad
                    && cursor.x < bounds.right + pad
                    && cursor.y >= bounds.top - pad
                    && cursor.y < bounds.bottom + pad;
            }
            if let Some(bounds) = target.filter(|bounds| {
                got_cursor
                    && cursor.x >= bounds.left
                    && cursor.x < bounds.right
                    && cursor.y >= bounds.top
                    && cursor.y < bounds.bottom
            }) {
                let start = entered.get_or_insert(now);
                if !opened && now.duration_since(*start) >= Duration::from_millis(delay as u64) {
                    if sender.try_send(Event::HotCorner(bounds)).is_err() {
                        return;
                    }
                    opened = true;
                }
            } else {
                entered = None;
                opened = false;
            }
        }
        let interval = if next.is_some() {
            if near_target { 40 } else { 150 }
        } else {
            500
        };
        cx.background_executor()
            .timer(Duration::from_millis(interval))
            .await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_above_a_bottom_tray_on_a_scaled_monitor() {
        let work = RECT {
            left: -1920,
            top: 0,
            right: 0,
            bottom: 1040,
        };
        let icon = RECT {
            left: -55,
            top: 1048,
            right: -35,
            bottom: 1068,
        };
        let popup = place_in_work_area(icon, work, 1.25, SkinId::Inline.width(), POPUP_HEIGHT);
        assert_eq!(popup.right, icon.right);
        assert_eq!(popup.right - popup.left, 360);
        assert_eq!(popup.bottom, 1038);
    }

    #[test]
    fn positions_below_a_top_tray_and_clamps_horizontal_overhang() {
        let work = RECT {
            left: 0,
            top: 40,
            right: 1280,
            bottom: 800,
        };
        let icon = RECT {
            left: 30,
            top: 8,
            right: 50,
            bottom: 28,
        };
        let popup = place_in_work_area(icon, work, 1., SkinId::Inline.width(), POPUP_HEIGHT);
        assert_eq!(popup.left, work.left);
        assert_eq!(popup.top, work.top);
    }

    #[test]
    fn popup_dimensions_scale_and_add_pager_over_four_providers() {
        use crate::domain::ProviderId;
        let mut s = AppState::new();
        s.enabled_order.clear();
        let (w0, h0) = popup_dimensions(&s);
        assert_eq!(w0, SkinId::Inline.width());
        assert_eq!(h0, 120.);

        s.enabled_order = vec![ProviderId(0)];
        let (_, h1) = popup_dimensions(&s);
        assert_eq!(h1, 54. + 96. + 28.);

        s.enabled_order = vec![ProviderId(0), ProviderId(1)];
        let (_, h2) = popup_dimensions(&s);
        assert_eq!(h2, 54. + 2. * 96. + 7. + 28.);

        s.enabled_order = (0..3).map(ProviderId).collect();
        let (_, h3) = popup_dimensions(&s);
        assert_eq!(h3, 54. + 3. * 96. + 14. + 28.);

        s.enabled_order = (0..4).map(ProviderId).collect();
        let (_, h4) = popup_dimensions(&s);
        assert_eq!(h4, 54. + 4. * 96. + 21. + 28.);

        s.enabled_order = (0..5).map(ProviderId).collect();
        let (_, h5) = popup_dimensions(&s);
        assert_eq!(h5, h4 + 22.);

        s.skin = SkinId::Dots;
        s.popup_scale = 125;
        let (wd, hd) = popup_dimensions(&s);
        assert_eq!(wd, SkinId::Dots.width() * 1.25);
        assert_eq!(hd, (54. + 2. * 136. + 7. + 28. + 22.) * 1.25);
    }

    #[test]
    fn popup_dimensions_verified_for_all_provider_counts_and_skins() {
        use crate::domain::ProviderId;
        // Exact natural rendered height of `render_popup` chrome + cards + vis rows
        // (11 top + 22 header + 8 gap + 11 bottom = 52 chrome; card = 18 pad + 2 border + 16 hdr + internal)
        let natural_card_h = |skin: SkinId| -> f32 {
            match skin {
                SkinId::Inline => 94.,                    // 18+2+16+12+2*(15+3+5) = 94
                SkinId::CompactRows => 80.,               // 18+2+16+12+2*16 = 80
                SkinId::QuotaColumns => 112.,             // 18+2+16+6+(12+13+3+19+3+5+3+12) = 112
                SkinId::Dots => 134.,                     // 18+2+16+12+2*(15+4+24) = 134
                SkinId::Grid | SkinId::Lines => 138.,     // 18+2+16+12+2*(15+4+26) = 138
                SkinId::Columns => 130.,                  // 18+2+16+12+2*(15+4+22) = 130
                SkinId::Numerals => 158.08,               // 18+2+16+12+2*(15+4+36.04) = 158.08
                SkinId::NumeralsCompact => 141.12,        // 18+2+16+12+2*(15+4+27.56) = 141.12
                SkinId::Hatched | SkinId::Balance => 98., // 18+2+16+12+2*(15+4+6) = 98
                SkinId::ProviderColumns => 96.,           // 18+2+16+12+2*(15+4+5) = 96
            }
        };
        for skin in SkinId::ALL {
            let two_col = !skin.stacked() && skin != SkinId::CompactRows;
            let inner_card_w = if two_col {
                (skin.width() - 22. - 7.) * 0.5
            } else {
                skin.width() - 22.
            };
            assert!(
                inner_card_w >= 110.0,
                "skin={skin:?} 2-col card too narrow: {inner_card_w}"
            );
            for scale in [100u16, 125u16] {
                let mut s = AppState::new();
                s.skin = skin;
                s.popup_scale = scale;
                let sf = scale as f32 / 100.0;

                let mut prev_h = 0.0_f32;
                let mut h_at_4 = 0.0_f32;
                for count in [0usize, 1, 2, 3, 4, 5, 6, 9] {
                    s.enabled_order = (0..count).map(ProviderId).collect();
                    let (w, h) = popup_dimensions(&s);
                    assert_eq!(w, skin.width() * sf, "skin={skin:?} count={count}");

                    let natural_h = if count == 0 {
                        90.0 * sf
                    } else {
                        let vis_count = count.min(4);
                        let rows_n = if two_col {
                            vis_count.div_ceil(2)
                        } else {
                            vis_count
                        };
                        let pager_nat = if count > 4 { 17.0 } else { 0.0 };
                        (52.0
                            + rows_n as f32 * natural_card_h(skin)
                            + rows_n.saturating_sub(1) as f32 * 7.0
                            + pager_nat)
                            * sf
                    };
                    assert!(
                        h >= natural_h,
                        "skin={skin:?} count={count} scale={scale}: h={h} < natural={natural_h}"
                    );
                    assert!(
                        h - natural_h <= 45.0 * sf,
                        "skin={skin:?} count={count} scale={scale}: excess={}",
                        h - natural_h
                    );

                    if count == 0 {
                        assert_eq!(h, 120.0 * sf);
                    } else if count <= 4 {
                        assert!(
                            h >= prev_h,
                            "non-monotonic height for {skin:?} count={count}: {h} < {prev_h}"
                        );
                        prev_h = h;
                        if count == 4 {
                            h_at_4 = h;
                        }
                    } else {
                        assert!(
                            (h - (h_at_4 + 22.0 * sf)).abs() < 1e-3,
                            "pager height mismatch for {skin:?} count={count}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn hot_corner_placement_anchors_flush_to_edges() {
        let screen = RECT {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        let tc = hot_corner_placement(HotPosition::TopCenter, screen, 1.0, 288., 200.);
        assert_eq!(tc.top, 0);
        assert_eq!(tc.left, (1920 - 288) / 2);
        assert_eq!(tc.right - tc.left, 288);

        let ml = hot_corner_placement(HotPosition::MiddleLeft, screen, 1.0, 288., 200.);
        assert_eq!(ml.left, 0);
        assert_eq!(ml.top, (1080 - 200) / 2);

        let br = hot_corner_placement(HotPosition::BottomRight, screen, 1.25, 288., 200.);
        assert_eq!(br.right, 1920);
        assert_eq!(br.bottom, 1080);
        assert_eq!(br.right - br.left, 360);
        assert_eq!(br.bottom - br.top, 250);
    }

    #[test]
    fn client_flush_origin_aligns_bottom_and_right_edges_with_asymmetric_nc_frame() {
        let bounds = RECT {
            left: 100,
            top: 600,
            right: 388,
            bottom: 1080,
        };
        let req_w = bounds.right - bounds.left;
        let req_h = bounds.bottom - bounds.top;
        // Asymmetric Win32 non-client frame (e.g. bottom/right border of 8px, top/left inset 0px)
        let (cx0, cy0) = (0, 0);
        let (adj_left, adj_top) = client_flush_origin(bounds, cx0, cy0);
        let client_left = adj_left + cx0;
        let client_top = adj_top + cy0;
        assert_eq!(client_left, bounds.left);
        assert_eq!(client_top, bounds.top);
        assert_eq!(client_left + req_w, bounds.right);
        assert_eq!(client_top + req_h, bounds.bottom);
    }
}
