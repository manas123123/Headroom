use crate::{
    design::{ShellTokens, c},
    state::{Action, AppState},
    ui::{
        components::{BtnSize, BtnVariant, f_btn, seg_btn, seg_group, toggle_switch},
        pages::settings::controls::{set_card, set_card_head, set_row},
    },
};
use gpui::{div, prelude::*, px};

pub(super) fn render_data_card(
    state: &AppState,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> gpui::Div {
    let ico_db = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" width="64" height="64" fill="none"><ellipse cx="10" cy="5.5" rx="6" ry="2.4" stroke="#{hex:06x}" stroke-width="1.4"/><path d="M4 5.5v4.5c0 1.33 2.69 2.4 6 2.4s6-1.07 6-2.4V5.5M4 10v4.5c0 1.33 2.69 2.4 6 2.4s6-1.07 6-2.4V10" stroke="#{hex:06x}" stroke-width="1.4"/></svg>"##,
        hex = t.text >> 8
    );

    let on_rec = on_action.clone();
    let on_imp = on_action.clone();
    let on_exp = on_action.clone();
    let on_dir = on_action.clone();
    let on_dbg = on_action.clone();
    let on_clr = on_action.clone();
    let on_rst_all = on_action.clone();

    let mut ret_seg = seg_group(t);
    for (d, lbl) in [(7u32, "7d"), (30, "30d"), (90, "90d"), (0, "Forever")] {
        let cb = on_action.clone();
        ret_seg = ret_seg.child(
            seg_btn(
                gpui::ElementId::Name(format!("set-ret-{d}").into()),
                lbl,
                state.retention_days == d,
                t,
            )
            .on_click(move |_, w, cx| cb(Action::SetRetentionDays(d), w, cx)),
        );
    }

    set_card(t)
        .flex_1()
        .child(set_card_head(ico_db, "Data & Privacy", None, None, t))
        .child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .child(set_row(
                    "Save usage history",
                    toggle_switch("set-rec", state.record_history, state.reduced_motion, t)
                        .on_click(move |_, w, cx| on_rec(Action::ToggleRecordHistory, w, cx))
                        .into_any_element(),
                    false,
                    false,
                    t,
                ))
                .child(set_row(
                    "Keep history for",
                    ret_seg.into_any_element(),
                    true,
                    !state.record_history,
                    t,
                ))
                .child(set_row(
                    "Settings backup",
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            f_btn("set-imp", "Import", BtnVariant::Default, BtnSize::Sm, t)
                                .on_click(move |_, w, cx| {
                                    on_imp(Action::ImportSettingsJson, w, cx)
                                }),
                        )
                        .child(
                            f_btn("set-exp", "Export JSON", BtnVariant::Default, BtnSize::Sm, t)
                                .on_click(move |_, w, cx| {
                                    on_exp(Action::ExportSettingsJson, w, cx)
                                }),
                        )
                        .into_any_element(),
                    true,
                    false,
                    t,
                ))
                .child(set_row(
                    "Local storage",
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(c(t.text_3))
                                .child("2.4 MB"),
                        )
                        .child(
                            f_btn(
                                "set-open-dir",
                                "Open folder",
                                BtnVariant::Default,
                                BtnSize::Sm,
                                t,
                            )
                            .on_click(move |_, w, cx| on_dir(Action::OpenDataFolder, w, cx)),
                        )
                        .into_any_element(),
                    true,
                    false,
                    t,
                ))
                .child(set_row(
                    "Debug logging",
                    toggle_switch("set-dbg", state.debug_log, state.reduced_motion, t)
                        .on_click(move |_, w, cx| on_dbg(Action::ToggleDebugLog, w, cx))
                        .into_any_element(),
                    true,
                    false,
                    t,
                ))
                .child(set_row(
                    "Clear history",
                    f_btn("set-clear", "Clear", BtnVariant::Default, BtnSize::Sm, t)
                        .text_color(c(t.err))
                        .on_click(move |_, w, cx| on_clr(Action::AskClearHistory, w, cx))
                        .into_any_element(),
                    true,
                    false,
                    t,
                ))
                .child(set_row(
                    "Reset all settings",
                    f_btn(
                        "set-reset-all",
                        "Reset",
                        BtnVariant::Default,
                        BtnSize::Sm,
                        t,
                    )
                    .text_color(c(t.err))
                    .on_click(move |_, w, cx| on_rst_all(Action::AskResetAllSettings, w, cx))
                    .into_any_element(),
                    true,
                    false,
                    t,
                )),
        )
}
