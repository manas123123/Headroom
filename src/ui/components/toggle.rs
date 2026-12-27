use crate::design::{ShellTokens, c};
use gpui::{Div, ElementId, div, prelude::*, px};

pub fn toggle_switch(id: impl Into<ElementId>, on: bool, t: ShellTokens) -> gpui::Stateful<Div> {
    let track_bg = if on { t.accent } else { 0x0000_0000 };
    let track_border = if on { t.accent } else { t.text_2 };
    let thumb_bg = if on { t.accent_text } else { t.text_2 };
    div()
        .id(id.into())
        .w(px(40.))
        .h(px(20.))
        .rounded_full()
        .border_1()
        .border_color(c(track_border))
        .bg(c(track_bg))
        .flex()
        .flex_none()
        .items_center()
        .px(px(3.))
        .when(on, |d| d.justify_end())
        .when(!on, |d| d.justify_start())
        .cursor_pointer()
        .child(div().size(px(12.)).rounded_full().bg(c(thumb_bg)))
}
