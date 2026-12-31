use crate::design::{ShellTokens, c};
use gpui::{Div, ElementId, FontWeight, SharedString, div, prelude::*, px};

pub fn seg_group(t: ShellTokens) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(2.))
        .p(px(3.))
        .rounded(px(7.))
        .bg(c(t.card_solid))
        .border_1()
        .border_color(c(t.stroke))
}

pub fn seg_btn(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    t: ShellTokens,
) -> gpui::Stateful<Div> {
    div()
        .id(id.into())
        .px(px(10.))
        .py(px(3.5))
        .rounded(px(5.))
        .text_size(px(11.5))
        .whitespace_nowrap()
        .cursor_pointer()
        .when(active, |d| {
            d.bg(c(t.card_hover))
                .text_color(c(t.text))
                .font_weight(FontWeight::SEMIBOLD)
        })
        .when(!active, |d| {
            d.text_color(c(t.text_2))
                .hover(move |s| s.text_color(c(t.text)))
        })
        .active(move |s| s.opacity(0.82))
        .child(label.into())
}
