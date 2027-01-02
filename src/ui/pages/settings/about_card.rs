use crate::{
    design::{ShellTokens, c},
    domain::UpdateState,
    state::{Action, AppState},
    ui::{
        components::{BadgeTone, BtnSize, BtnVariant, badge_sm, f_btn},
        pages::settings::controls::set_card,
    },
};
use gpui::{FontWeight, div, prelude::*, px};

pub(super) fn render_about_card(
    state: &AppState,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> gpui::Div {
    let on_upd = on_action.clone();
    let on_setup = on_action.clone();
    let upd_lbl = match state.update_state {
        UpdateState::Idle => "Check for updates",
        UpdateState::Checking => "Checking…",
        UpdateState::UpToDate => "Up to date ✓",
    };

    set_card(t).child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .px(px(18.))
            .py(px(14.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c(t.text))
                            .child("Headroom"),
                    )
                    .child(badge_sm("v0.1.0", BadgeTone::Neutral, false, t))
                    .when(state.update_state == UpdateState::UpToDate, |d| {
                        d.child(
                            div()
                                .text_size(px(11.5))
                                .text_color(c(t.ok))
                                .child("Up to date"),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        f_btn("set-replay-ob", "Replay setup", BtnVariant::Ghost, BtnSize::Sm, t)
                            .on_click(move |_, w, cx| on_setup(Action::OpenOnboarding, w, cx)),
                    )
                    .child(
                        f_btn("set-upd", upd_lbl, BtnVariant::Default, BtnSize::Sm, t)
                            .on_click(move |_, w, cx| on_upd(Action::CheckForUpdates, w, cx)),
                    ),
            ),
    )
}
