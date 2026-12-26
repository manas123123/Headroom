use gpui::{Div, FontWeight, div, prelude::*, px, rgb};

pub const CANVAS: u32 = 0x000000;
pub const SURFACE: u32 = 0x090909;
pub const EDGE: u32 = 0x292929;
pub const TEXT: u32 = 0xf0f0f0;
pub const MUTED: u32 = 0xaaaaaa;
pub const TRACK: u32 = 0x363636;
pub const TASKBAR: u32 = 0x172230;
pub const HOVER: u32 = 0x222222;
pub const SCALE: f32 = 0.9;

pub fn scaled(v: f32) -> gpui::Pixels {
    px(v * SCALE)
}
pub fn col() -> Div {
    div().flex().flex_col()
}
pub fn row() -> Div {
    div().flex().items_center()
}
pub fn muted(text: impl Into<gpui::SharedString>) -> Div {
    div()
        .text_color(rgb(MUTED))
        .text_size(px(12.))
        .child(text.into())
}
pub fn title(text: impl Into<gpui::SharedString>, size: f32) -> Div {
    div()
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(size))
        .child(text.into())
}
pub fn screen() -> Div {
    col()
        .gap(px(12.))
        .p(px(16.))
        .rounded(px(18.))
        .border_1()
        .border_color(rgb(EDGE))
        .bg(rgb(SURFACE))
        .w_full()
}
pub fn card() -> Div {
    col()
        .gap(px(8.))
        .p(px(10.))
        .rounded(px(14.))
        .border_1()
        .border_color(rgb(EDGE))
        .bg(rgb(SURFACE))
}
pub fn mark(size: f32) -> Div {
    let dot = |lit| {
        div()
            .size(px(size * 94. / 512.))
            .rounded_full()
            .bg(rgb(if lit { TEXT } else { 0x282828 }))
    };
    col()
        .size(px(size))
        .flex_none()
        .rounded(px(size * 112. / 512.))
        .bg(rgb(CANVAS))
        .items_center()
        .justify_center()
        .gap(px(size * 42. / 512.))
        .child(
            row()
                .gap(px(size * 42. / 512.))
                .child(dot(true))
                .child(dot(true)),
        )
        .child(
            row()
                .gap(px(size * 42. / 512.))
                .child(dot(true))
                .child(dot(false)),
        )
}
