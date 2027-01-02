mod about_card;
mod alerts_card;
mod controls;
mod data_card;
mod displays_card;
mod general_card;

use crate::{
    design::{ShellTokens, dur_ms},
    state::{Action, AppState},
    ui::{
        components::{BadgeTone, badge_sm, page_title},
        shell::ClosingFlags,
    },
};
use gpui::{Animation, AnimationExt, AnyElement, div, ease_out_quint, prelude::*, px};

pub fn render_settings(
    state: &AppState,
    t: ShellTokens,
    _closing: &ClosingFlags,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let ov_count = state.alert_overrides_count();
    let header = div()
        .flex()
        .items_center()
        .gap(px(10.))
        .child(page_title("Settings", t))
        .when(ov_count > 0, |d| {
            d.child(badge_sm(
                format!(
                    "{ov_count} custom rule{}",
                    if ov_count == 1 { "" } else { "s" }
                ),
                BadgeTone::Warn,
                false,
                t,
            ))
        });

    let left_col = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(general_card::render_general_card(state, t, on_action).with_animation(
            "set-card-gen",
            Animation::new(dur_ms(260, state.reduced_motion)).with_easing(ease_out_quint()),
            |el, d| el.opacity(d).mt(px(8. * (1.0 - d))),
        ))
        .child(data_card::render_data_card(state, t, on_action).with_animation(
            "set-card-data",
            Animation::new(dur_ms(300, state.reduced_motion)).with_easing(ease_out_quint()),
            |el, d| {
                let p = ((d - 0.12) / 0.88).clamp(0.0, 1.0);
                el.opacity(p).mt(px(8. * (1.0 - p)))
            },
        ));

    let right_col = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(alerts_card::render_alerts_card(state, t, on_action).with_animation(
            "set-card-alert",
            Animation::new(dur_ms(280, state.reduced_motion)).with_easing(ease_out_quint()),
            |el, d| {
                let p = ((d - 0.08) / 0.92).clamp(0.0, 1.0);
                el.opacity(p).mt(px(8. * (1.0 - p)))
            },
        ))
        .child(displays_card::render_displays_card(state, t, on_action).with_animation(
            "set-card-disp",
            Animation::new(dur_ms(320, state.reduced_motion)).with_easing(ease_out_quint()),
            |el, d| {
                let p = ((d - 0.16) / 0.84).clamp(0.0, 1.0);
                el.opacity(p).mt(px(8. * (1.0 - p)))
            },
        ))
        .child(about_card::render_about_card(state, t, on_action).with_animation(
            "set-card-about",
            Animation::new(dur_ms(340, state.reduced_motion)).with_easing(ease_out_quint()),
            |el, d| {
                let p = ((d - 0.22) / 0.78).clamp(0.0, 1.0);
                el.opacity(p).mt(px(8. * (1.0 - p)))
            },
        ));

    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(header)
        .child(
            div()
                .flex()
                .gap(px(14.))
                .w_full()
                .child(left_col)
                .child(right_col),
        )
        .into_any_element()
}
