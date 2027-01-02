use crate::{design::rgb_a, domain::PopupTheme};
use gpui::{AnyElement, FontWeight, div, prelude::*, px, relative, rgb};

pub(super) fn render(val: u8, theme: PopupTheme, bar_rgb: u32, scale: f32, sz: f32) -> AnyElement {
    let s = |v: f32| px(v * scale);
    let h = sz * 1.06;
    let lh = sz * 1.02;
    let label = format!("{val}%");
    let fill_frac = if val == 0 {
        0.0
    } else if val >= 100 {
        1.0
    } else {
        0.12 + (val as f32 / 100.0) * 0.76
    };
    div()
        .relative()
        .w_full()
        .h(s(h))
        .child(
            div()
                .w_full()
                .h(s(h))
                .flex()
                .items_end()
                .text_size(s(sz))
                .font_weight(FontWeight::BOLD)
                .line_height(s(lh))
                .text_color(rgb_a(theme.text, 0.22))
                .child(label.clone()),
        )
        .child(
            div()
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .h(relative(fill_frac))
                .overflow_hidden()
                .child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .h(s(h))
                        .flex()
                        .items_end()
                        .text_size(s(sz))
                        .font_weight(FontWeight::BOLD)
                        .line_height(s(lh))
                        .text_color(rgb(bar_rgb))
                        .child(label),
                ),
        )
        .into_any_element()
}
