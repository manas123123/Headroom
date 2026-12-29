use crate::design::{ShellTokens, c, dur_ms};
use gpui::{
    Animation, AnimationExt, Div, ElementId, div, ease_out_quint, prelude::*, px, relative,
};

pub fn toggle_switch(
    id: impl Into<ElementId>,
    on: bool,
    reduced_motion: bool,
    t: ShellTokens,
) -> gpui::Stateful<Div> {
    let eid = id.into();
    let anim_id = gpui::ElementId::Name(format!("sw-anim-{eid:?}-{on}").into());
    let track_bg = if on { t.accent } else { 0x0000_0000 };
    let track_border = if on { t.accent } else { t.text_2 };
    let thumb_bg = if on { t.accent_text } else { t.text_2 };
    let from_frac = if on { 0.08 } else { 0.60 };
    let to_frac = if on { 0.60 } else { 0.08 };
    let dur = dur_ms(160, reduced_motion);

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
        .child(
            div()
                .absolute()
                .top(px(3.))
                .size(px(12.))
                .rounded_full()
                .bg(c(thumb_bg))
                .with_animation(
                    anim_id,
                    Animation::new(dur).with_easing(ease_out_quint()),
                    move |el, delta| el.left(relative(from_frac + (to_frac - from_frac) * delta)),
                ),
        )
}
