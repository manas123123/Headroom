mod customize;
mod detect;
mod finish;
mod welcome;

use crate::{
    design::{ShellTokens, c, rgb_a},
    domain::OnboardingStep,
    state::{Action, AppState},
    ui::components::{BtnSize, BtnVariant, f_btn},
};
use gpui::{AnyElement, div, prelude::*, px};

pub fn render_onboarding(
    state: &AppState,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let step = state.onboarding_step;
    let body: AnyElement = match step {
        OnboardingStep::Welcome => welcome::render_welcome(t, on_action),
        OnboardingStep::Detect => detect::render_detect(state, t, on_action),
        OnboardingStep::Customize => customize::render_customize(state, t, on_action),
        OnboardingStep::Finish => finish::render_finish(state, t, on_action),
    };

    let mut dots = div().flex().items_center().gap(px(6.));
    for s in OnboardingStep::ALL {
        let active = s == step;
        let done = s.index() < step.index();
        dots = dots.child(
            div()
                .h(px(6.))
                .w(px(if active { 20. } else { 6. }))
                .rounded_full()
                .bg(if active || done {
                    c(t.accent)
                } else {
                    rgb_a(t.text >> 8, 0.16)
                }),
        );
    }

    let on_skip = on_action.clone();
    let on_back = on_action.clone();
    let on_next = on_action.clone();
    let back_step = step.prev();
    let next_step = step.next();

    let footer = div()
        .flex()
        .items_center()
        .justify_between()
        .pt(px(18.))
        .border_t_1()
        .border_color(c(t.stroke))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(f_btn("ob-skip", "Skip setup", BtnVariant::Ghost, BtnSize::Sm, t).on_click(
                    move |_, w, cx| on_skip(Action::FinishOnboarding, w, cx),
                )),
        )
        .child(dots)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .when_some(back_step, |d, prev| {
                    d.child(
                        f_btn("ob-back", "Back", BtnVariant::Default, BtnSize::Sm, t)
                            .on_click(move |_, w, cx| on_back(Action::OnboardingStep(prev), w, cx)),
                    )
                })
                .child(match next_step {
                    Some(next) => {
                        let lbl = if step == OnboardingStep::Welcome {
                            "Scan my PC"
                        } else {
                            "Continue"
                        };
                        f_btn("ob-next", lbl, BtnVariant::Accent, BtnSize::Sm, t)
                            .on_click(move |_, w, cx| on_next(Action::OnboardingStep(next), w, cx))
                    }
                    None => f_btn(
                        "ob-finish",
                        "Start using Headroom",
                        BtnVariant::Accent,
                        BtnSize::Sm,
                        t,
                    )
                    .on_click(move |_, w, cx| on_next(Action::FinishOnboarding, w, cx)),
                }),
        );

    div()
        .absolute()
        .inset_0()
        .bg(rgb_a(0x000000, 0.72))
        .flex()
        .items_center()
        .justify_center()
        .p(px(28.))
        .child(
            div()
                .w(px(680.))
                .max_w_full()
                .rounded(px(16.))
                .bg(c(t.card_solid))
                .border_1()
                .border_color(c(t.stroke_strong))
                .p(px(28.))
                .flex()
                .flex_col()
                .gap(px(22.))
                .child(body)
                .child(footer),
        )
        .into_any_element()
}
