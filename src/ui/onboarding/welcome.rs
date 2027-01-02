use crate::{
    design::{ShellTokens, c, rgb_a},
    state::Action,
    ui::components::{BadgeTone, badge_sm},
};
use gpui::{AnyElement, FontWeight, div, prelude::*, px};

pub(super) fn render_welcome(
    t: ShellTokens,
    _on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    div()
        .flex()
        .flex_col()
        .items_center()
        .text_center()
        .gap(px(14.))
        .py(px(18.))
        .child(
            div()
                .size(px(56.))
                .rounded(px(14.))
                .bg(rgb_a(t.accent >> 8, 0.14))
                .border_1()
                .border_color(rgb_a(t.accent >> 8, 0.35))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(24.))
                .font_weight(FontWeight::BOLD)
                .text_color(c(t.accent))
                .child("H"),
        )
        .child(badge_sm("100% local · Zero cloud", BadgeTone::Ok, false, t))
        .child(
            div()
                .text_size(px(26.))
                .font_weight(FontWeight::BOLD)
                .text_color(c(t.text))
                .child("Welcome to Headroom"),
        )
        .child(
            div()
                .max_w(px(460.))
                .text_size(px(13.5))
                .line_height(px(20.))
                .text_color(c(t.text_2))
                .child("Always-on AI quota headroom in your taskbar and system tray. Headroom reads existing local CLI sessions read-only and stores secrets strictly in Windows Credential Manager."),
        )
        .into_any_element()
}
