use crate::design::{ShellTokens, c, card_shadows};
use gpui::{Div, FontWeight, SharedString, div, prelude::*, px};

pub fn f_card(t: ShellTokens) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .p(px(18.))
        .rounded(px(12.))
        .bg(c(t.card))
        .border_1()
        .border_color(c(t.stroke))
        .shadow(card_shadows(t))
}

#[allow(dead_code)]
pub fn f_row(t: ShellTokens) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(14.))
        .px(px(18.))
        .py(px(13.))
        .rounded(px(12.))
        .bg(c(t.card))
        .border_1()
        .border_color(c(t.stroke))
        .shadow(card_shadows(t))
}

pub fn section_lbl(text: impl Into<SharedString>, t: ShellTokens) -> Div {
    div()
        .text_size(px(12.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(c(t.text_2))
        .mt(px(4.))
        .mb(px(2.))
        .child(text.into())
}

pub fn page_title(title: impl Into<SharedString>, t: ShellTokens) -> Div {
    div()
        .text_size(px(28.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(c(t.text))
        .child(title.into())
}

pub fn subtitle(text: impl Into<SharedString>, t: ShellTokens) -> Div {
    div()
        .text_size(px(13.))
        .text_color(c(t.text_2))
        .child(text.into())
}

pub fn zebra_well_bold(t: ShellTokens) -> Div {
    div()
        .relative()
        .overflow_hidden()
        .rounded(px(8.))
        .border_1()
        .border_color(c(t.stroke))
        .bg(c(t.mica))
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(7.))
                .bg(gpui::pattern_slash(
                    crate::design::rgb_a(t.text >> 8, 0.035).into(),
                    6.0,
                    12.0,
                )),
        )
}

pub fn zebra_well(t: ShellTokens) -> Div {
    div()
        .relative()
        .overflow_hidden()
        .rounded(px(9.))
        .border_1()
        .border_color(c(t.stroke))
        .bg(if t.is_light() { c(t.mica) } else { gpui::rgb(0x0c0c0d) })
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(8.))
                .bg(gpui::pattern_slash(
                    crate::design::rgb_a(t.text >> 8, 0.038).into(),
                    1.5,
                    10.0,
                )),
        )
}

pub fn zebra_well_stage(t: ShellTokens) -> Div {
    zebra_well(t).child(
        div()
            .absolute()
            .top_0()
            .left_0()
            .right_0()
            .h(px(220.))
            .rounded_t(px(8.))
            .bg(gpui::linear_gradient(
                180.0,
                gpui::linear_color_stop(crate::design::rgb_a(t.accent >> 8, 0.065), 0.0),
                gpui::linear_color_stop(crate::design::rgb_a(t.accent >> 8, 0.0), 1.0),
            )),
    )
}
