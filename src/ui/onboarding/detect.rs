use crate::{
    design::{ShellTokens, c, rgb_a},
    domain::ProviderId,
    providers::registry,
    state::{Action, AppState},
    ui::components::{BadgeTone, BtnSize, BtnVariant, badge_sm, f_btn, toggle_switch},
};
use gpui::{AnyElement, FontWeight, div, prelude::*, px};

const CORE_PROVIDERS: [ProviderId; 4] = [ProviderId(0), ProviderId(1), ProviderId(2), ProviderId(4)];

pub(super) fn render_detect(
    state: &AppState,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let on_scan = on_action.clone();
    let header = div()
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .text_size(px(20.))
                        .font_weight(FontWeight::BOLD)
                        .text_color(c(t.text))
                        .child("Connect your providers"),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(c(t.text_2))
                        .child("Setting up Antigravity once covers both Gemini and Claude model pools."),
                ),
        )
        .child(
            f_btn("ob-rescan", "Rescan", BtnVariant::Default, BtnSize::Sm, t)
                .on_click(move |_, w, cx| on_scan(Action::OnboardingScanLocal, w, cx)),
        );

    let mut list = div().flex().flex_col().gap(px(8.));
    for pid in CORE_PROVIDERS {
        let meta = registry::get(pid).meta;
        let detected = state
            .onboarding_detected
            .iter()
            .find(|a| a.provider_id == pid);
        let enabled = state.is_enabled(pid);
        let cb = on_action.clone();
        let on_guide = on_action.clone();
        list = list.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .px(px(14.))
                .py(px(11.))
                .rounded(px(10.))
                .bg(rgb_a(t.text >> 8, 0.03))
                .border_1()
                .border_color(if detected.is_some() {
                    rgb_a(t.ok >> 8, 0.35)
                } else {
                    c(t.stroke)
                })
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(c(t.text))
                                        .child(meta.name),
                                )
                                .when(detected.is_some(), |d| {
                                    d.child(badge_sm("Detected", BadgeTone::Ok, false, t))
                                }),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(c(t.text_3))
                                .child(detected.map_or(meta.desc, |d| d.label.as_str()).to_string()),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            f_btn(
                                gpui::ElementId::Name(format!("ob-guide-{}", pid.0).into()),
                                "Guide",
                                BtnVariant::Ghost,
                                BtnSize::Sm,
                                t,
                            )
                            .on_click(move |_, w, cx| on_guide(Action::OpenAuthGuide(pid), w, cx)),
                        )
                        .child(
                            toggle_switch(
                                gpui::ElementId::Name(format!("ob-tog-{}", pid.0).into()),
                                enabled,
                                state.reduced_motion,
                                t,
                            )
                            .on_click(move |_, w, cx| cb(Action::ToggleProvider(pid), w, cx)),
                        ),
                ),
        );
    }

    div()
        .flex()
        .flex_col()
        .gap(px(16.))
        .child(header)
        .child(list)
        .into_any_element()
}
