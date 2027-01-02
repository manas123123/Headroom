use crate::{
    design::{ShellTokens, c, rgb_a},
    state::{Action, AppState},
    ui::components::toggle_switch,
};
use gpui::{AnyElement, FontWeight, div, prelude::*, px};

pub(super) fn render_finish(
    state: &AppState,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let on_launch = on_action.clone();
    let on_alerts = on_action.clone();

    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(22.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(c(t.text))
                        .child("You're all set"),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(c(t.text_2))
                        .child("Headroom lives quietly in your taskbar and system tray, refreshing quotas in the background even when minimized."),
                ),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .rounded(px(12.))
                .bg(rgb_a(t.text >> 8, 0.03))
                .border_1()
                .border_color(c(t.stroke))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(16.))
                        .py(px(13.))
                        .border_b_1()
                        .border_color(c(t.stroke))
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(c(t.text))
                                .child("Launch at Windows sign-in"),
                        )
                        .child(
                            toggle_switch(
                                "ob-launch",
                                state.launch_at_signin,
                                state.reduced_motion,
                                t,
                            )
                            .on_click(move |_, w, cx| {
                                on_launch(Action::ToggleLaunchAtSignin, w, cx)
                            }),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(16.))
                        .py(px(13.))
                        .child(
                            div()
                                .text_size(px(13.))
                                .text_color(c(t.text))
                                .child("Quota & 100% reset alerts"),
                        )
                        .child(
                            toggle_switch(
                                "ob-alerts",
                                state.alert_enabled,
                                state.reduced_motion,
                                t,
                            )
                            .on_click(move |_, w, cx| on_alerts(Action::ToggleAlert, w, cx)),
                        ),
                ),
        )
        .into_any_element()
}
