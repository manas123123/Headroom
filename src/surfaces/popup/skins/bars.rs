use crate::{
    design::rgb_a,
    domain::{PopupTheme, QuotaWindow},
};
use gpui::{AnyElement, div, prelude::*, px, relative, rgb};

pub(super) fn render_balance(val: u8, theme: PopupTheme, bar_rgb: u32, scale: f32) -> AnyElement {
    let s = |v: f32| px(v * scale);
    div()
        .relative()
        .w_full()
        .h(s(6.))
        .rounded_full()
        .bg(rgb_a(bar_rgb, 0.34))
        .child(
            div()
                .absolute()
                .top(s(-2.5))
                .bottom(s(-2.5))
                .left(relative((val as f32 / 100.).clamp(0.02, 0.98)))
                .w(s(2.5))
                .rounded_full()
                .bg(rgb(theme.text)),
        )
        .into_any_element()
}

pub(super) fn render_inline(
    val: u8,
    q: QuotaWindow,
    theme: PopupTheme,
    bar_rgb: u32,
    show_used: bool,
    scale: f32,
) -> AnyElement {
    let s = |v: f32| px(v * scale);
    let tick_pos = if show_used {
        q.elapsed as f32 / 100.
    } else {
        (100u8.saturating_sub(q.elapsed)) as f32 / 100.
    };
    div()
        .relative()
        .w_full()
        .h(s(5.))
        .rounded_full()
        .bg(rgb_a(theme.text, 0.14))
        .child(
            div()
                .absolute()
                .left_0()
                .top_0()
                .bottom_0()
                .w(relative(val as f32 / 100.))
                .rounded_full()
                .bg(rgb(bar_rgb)),
        )
        .when(!q.unused, |d| {
            d.child(
                div()
                    .absolute()
                    .top(s(-2.))
                    .bottom(s(-2.))
                    .left(relative(tick_pos.clamp(0.01, 0.99)))
                    .w(s(1.5))
                    .bg(rgb_a(theme.text, 0.72)),
            )
        })
        .into_any_element()
}
