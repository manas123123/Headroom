use crate::design::{ShellTokens, c};
use gpui::{Div, FontWeight, SharedString, div, prelude::*, px};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BadgeTone {
    Neutral,
    Ok,
    Warn,
    Err,
}

pub fn badge(
    label: impl Into<SharedString>,
    tone: BadgeTone,
    with_dot: bool,
    t: ShellTokens,
) -> Div {
    let fg = match tone {
        BadgeTone::Neutral => t.text_2,
        BadgeTone::Ok => t.ok,
        BadgeTone::Warn => t.warn,
        BadgeTone::Err => t.err,
    };
    let mut el = div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(5.))
        .px(px(8.))
        .py(px(2.))
        .rounded_full()
        .bg(c(t.card_solid))
        .text_color(c(fg))
        .text_size(px(11.))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap();
    if with_dot {
        el = el.child(div().size(px(6.)).rounded_full().bg(c(fg)).flex_none());
    }
    el.child(label.into())
}

pub fn badge_sm(
    label: impl Into<SharedString>,
    tone: BadgeTone,
    with_dot: bool,
    t: ShellTokens,
) -> Div {
    badge(label, tone, with_dot, t)
        .px(px(6.))
        .py(px(1.))
        .text_size(px(10.))
}
