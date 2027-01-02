use std::{cell::RefCell, collections::HashMap, time::Instant};

use crate::design::{ShellTokens, c, dur_ms};
use gpui::{
    Animation, AnimationExt, Div, ElementId, div, ease_out_quint, prelude::*, px, relative,
};

thread_local! {
    static TOGGLE_CACHE: RefCell<HashMap<ElementId, (bool, Option<Instant>)>> =
        RefCell::new(HashMap::new());
}

pub fn clear_toggle_cache() {
    TOGGLE_CACHE.with(|c| {
        let mut m = c.borrow_mut();
        m.clear();
        m.shrink_to_fit();
    });
}

pub fn toggle_switch(
    id: impl Into<ElementId>,
    on: bool,
    reduced_motion: bool,
    t: ShellTokens,
) -> gpui::Stateful<Div> {
    let eid = id.into();
    let track_bg = if on { t.accent } else { 0x0000_0000 };
    let track_border = if on { t.accent } else { t.text_2 };
    let thumb_bg = if on { t.accent_text } else { t.text_2 };
    let from_frac = if on { 0.08 } else { 0.60 };
    let to_frac = if on { 0.60 } else { 0.08 };
    let dur = dur_ms(160, reduced_motion);

    let should_animate = TOGGLE_CACHE.with(|cache| {
        let mut map = cache.borrow_mut();
        match map.get_mut(&eid) {
            None => {
                if map.len() > 64 {
                    map.clear();
                }
                // First mount renders statically at the resting position (no GPU redraw burst).
                map.insert(eid.clone(), (on, None));
                false
            }
            Some((prev_on, anim_start)) => {
                if *prev_on != on {
                    *prev_on = on;
                    if reduced_motion {
                        *anim_start = None;
                        false
                    } else {
                        *anim_start = Some(Instant::now());
                        true
                    }
                } else if let Some(t0) = *anim_start {
                    if !reduced_motion && t0.elapsed() < dur {
                        true
                    } else {
                        *anim_start = None;
                        false
                    }
                } else {
                    false
                }
            }
        }
    });

    let thumb_base = div()
        .absolute()
        .top(px(3.))
        .size(px(12.))
        .rounded_full()
        .bg(c(thumb_bg));

    let thumb = if should_animate {
        let anim_id = gpui::ElementId::Name(format!("sw-anim-{eid:?}-{on}").into());
        thumb_base
            .with_animation(
                anim_id,
                Animation::new(dur).with_easing(ease_out_quint()),
                move |el, delta| el.left(relative(from_frac + (to_frac - from_frac) * delta)),
            )
            .into_any_element()
    } else {
        thumb_base.left(relative(to_frac)).into_any_element()
    };

    div()
        .id(eid)
        .relative()
        .w(px(40.))
        .h(px(20.))
        .rounded_full()
        .border_1()
        .border_color(c(track_border))
        .bg(c(track_bg))
        .flex_none()
        .cursor_pointer()
        .child(thumb)
}
