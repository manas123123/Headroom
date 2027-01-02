use crate::{design::rgb_a, domain::PopupTheme};
use gpui::{AnyElement, div, pattern_slash, prelude::*, px, relative, rgb};

pub(super) fn render(val: u8, theme: PopupTheme, bar_rgb: u32, scale: f32) -> AnyElement {
    let s = |v: f32| px(v * scale);
    div()
        .w_full()
        .h(s(6.))
        .rounded(s(3.))
        .bg(rgb_a(theme.text, 0.10))
        .overflow_hidden()
        .flex()
        .child(
            div()
                .h_full()
                .w(relative(val as f32 / 100.))
                .bg(rgb(bar_rgb)),
        )
        .child(div().flex_1().h_full().bg(pattern_slash(
            rgb_a(theme.text, 0.24).into(),
            2.0,
            2.0,
        )))
        .into_any_element()
}
