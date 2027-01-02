use crate::{
    design::{ShellTokens, c, rgb_a},
    domain::REFRESH_INTERVALS,
    state::{Action, AppState},
    ui::{
        components::{BtnSize, BtnVariant, f_btn, seg_btn, seg_group, toggle_switch},
        pages::settings::controls::{set_card, set_card_head, set_row},
    },
};
use gpui::{FontWeight, div, prelude::*, px};

pub(super) fn render_general_card(
    state: &AppState,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> gpui::Div {
    let ico_gear = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="64" height="64" fill="none" stroke="#{hex:06x}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="3"/><path d="M12 2v3M12 19v3M4.93 4.93l2.12 2.12M16.95 16.95l2.12 2.12M2 12h3M19 12h3M4.93 19.07l2.12-2.12M16.95 7.05l2.12-2.12"/><circle cx="12" cy="12" r="7"/></svg>"##,
        hex = t.text >> 8
    );

    let on_rec_hk = on_action.clone();
    let on_rst_hk = on_action.clone();
    let on_hov = on_action.clone();
    let on_lnch = on_action.clone();

    let mut hk_chips = div().flex().items_center().gap(px(4.));
    if state.recording_hotkey {
        hk_chips = hk_chips.child(
            div()
                .text_size(px(11.5))
                .text_color(c(t.accent))
                .child("Press shortcut… (Esc)"),
        );
    } else {
        for (i, part) in state.hotkey.split('+').enumerate() {
            if i > 0 {
                hk_chips = hk_chips.child(div().text_size(px(11.)).text_color(c(t.text_3)).child("+"));
            }
            hk_chips = hk_chips.child(
                div()
                    .px(px(7.))
                    .py(px(2.))
                    .rounded(px(5.))
                    .bg(rgb_a(t.text >> 8, 0.08))
                    .border_1()
                    .border_color(c(t.stroke_strong))
                    .text_size(px(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c(t.text))
                    .child(part.to_string()),
            );
        }
    }

    let mut ref_seg = seg_group(t);
    for (sec, lbl) in REFRESH_INTERVALS {
        let cb = on_action.clone();
        ref_seg = ref_seg.child(
            seg_btn(
                gpui::ElementId::Name(format!("set-ref-{sec}").into()),
                lbl,
                state.refresh_sec == sec,
                t,
            )
            .on_click(move |_, w, cx| cb(Action::SetRefreshSec(sec), w, cx)),
        );
    }

    set_card(t)
        .child(set_card_head(ico_gear, "General & Shortcuts", None, None, t))
        .child(
            div()
                .flex()
                .flex_col()
                .child(set_row(
                    "Global hotkey",
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            div()
                                .id("set-hotkey-btn")
                                .px(px(8.))
                                .py(px(4.))
                                .rounded(px(7.))
                                .border_1()
                                .border_color(c(if state.recording_hotkey {
                                    t.accent
                                } else {
                                    t.stroke
                                }))
                                .bg(rgb_a(t.text >> 8, 0.03))
                                .cursor_pointer()
                                .hover(move |s| s.border_color(c(t.stroke_strong)))
                                .on_click(move |_, w, cx| on_rec_hk(Action::StartRecordHotkey, w, cx))
                                .child(hk_chips),
                        )
                        .when(state.hotkey != "Ctrl+Shift+H", |d| {
                            d.child(
                                f_btn("set-hk-reset", "Reset", BtnVariant::Ghost, BtnSize::Sm, t)
                                    .on_click(move |_, w, cx| on_rst_hk(Action::ResetHotkey, w, cx)),
                            )
                        })
                        .into_any_element(),
                    false,
                    false,
                    t,
                ))
                .child(set_row(
                    "Open popup on hover",
                    toggle_switch("set-hover", state.hover_open, state.reduced_motion, t)
                        .on_click(move |_, w, cx| on_hov(Action::ToggleHoverOpen, w, cx))
                        .into_any_element(),
                    true,
                    false,
                    t,
                ))
                .child(set_row(
                    "Launch at sign-in",
                    toggle_switch(
                        "set-launch",
                        state.launch_at_signin,
                        state.reduced_motion,
                        t,
                    )
                    .on_click(move |_, w, cx| on_lnch(Action::ToggleLaunchAtSignin, w, cx))
                    .into_any_element(),
                    true,
                    false,
                    t,
                ))
                .child(set_row(
                    "Refresh interval",
                    ref_seg.into_any_element(),
                    true,
                    false,
                    t,
                )),
        )
}
