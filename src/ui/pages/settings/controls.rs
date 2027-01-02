use crate::{
    design::{ShellTokens, c, rgb_a},
    ui::components::svg_icon,
};
use gpui::{AnyElement, FontWeight, div, prelude::*, px};

pub(super) fn set_card(t: ShellTokens) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .rounded(px(12.))
        .bg(c(t.card))
        .border_1()
        .border_color(c(t.stroke))
        .shadow(crate::design::card_shadows(t))
        .hover(move |s| s.border_color(c(t.stroke_strong)))
        .overflow_hidden()
}

pub(super) fn set_card_head(
    icon_svg: String,
    title: &'static str,
    badge: Option<gpui::Div>,
    right: Option<AnyElement>,
    t: ShellTokens,
) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.))
        .px(px(18.))
        .py(px(13.))
        .rounded_t(px(11.))
        .bg(rgb_a(t.text >> 8, 0.035))
        .border_b_1()
        .border_color(c(t.stroke))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(9.))
                .child(
                    div()
                        .size(px(26.))
                        .flex_none()
                        .rounded(px(7.))
                        .bg(rgb_a(t.text >> 8, 0.10))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(svg_icon(icon_svg, 13., 13.)),
                )
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child(title),
                )
                .when_some(badge, |d, b| d.child(b)),
        )
        .when_some(right, |d, r| d.child(r))
}

pub(super) fn set_row(
    label: &'static str,
    control: AnyElement,
    border_top: bool,
    dimmed: bool,
    t: ShellTokens,
) -> gpui::Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .px(px(18.))
        .py(px(12.))
        .when(border_top, |d| d.border_t_1().border_color(c(t.stroke)))
        .when(dimmed, |d| d.opacity(0.42))
        .when(!dimmed, |d| d.hover(move |s| s.bg(rgb_a(t.text >> 8, 0.025))))
        .child(
            div()
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(c(t.text_2))
                .child(label),
        )
        .child(control)
}
