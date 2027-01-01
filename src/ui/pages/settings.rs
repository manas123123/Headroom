use crate::{
    design::{MS_ACCORDION, ShellTokens, c, dur_ms, rgb_a},
    domain::{AlertDnd, CONNECTED_DISPLAYS, REFRESH_INTERVALS, UpdateState},
    providers::registry,
    state::{Action, AppState},
    ui::{
        components::{
            BadgeTone, BtnSize, BtnVariant, badge_sm, f_btn, page_title, seg_btn, seg_group,
            step_slider, svg_icon, toggle_switch,
        },
        shell::ClosingFlags,
    },
};
use gpui::{Animation, AnimationExt, AnyElement, FontWeight, div, ease_out_quint, prelude::*, px, rgb};

pub fn render_settings(
    state: &AppState,
    t: ShellTokens,
    closing: &ClosingFlags,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let active = state.active_providers();
    let ov_count = state.alert_overrides_count();

    let ico_gear = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" width="13" height="13" fill="none"><path d="M10 12.5a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5Z" stroke="#{hex:06x}" stroke-width="1.5"/><path d="M16.2 10a6.2 6.2 0 0 0-.1-1l1.5-1.2-1.4-2.4-1.8.6a6 6 0 0 0-1.7-1L12.3 3h-2.6l-.4 2a6 6 0 0 0-1.7 1l-1.8-.6-1.4 2.4L5.9 9a6.2 6.2 0 0 0 0 2l-1.5 1.2 1.4 2.4 1.8-.6a6 6 0 0 0 1.7 1l.4 2h2.6l.4-2a6 6 0 0 0 1.7-1l1.8.6 1.4-2.4-1.5-1.2c.06-.33.1-.66.1-1Z" stroke="#{hex:06x}" stroke-width="1.35" stroke-linejoin="round"/></svg>"##,
        hex = t.text >> 8
    );
    let ico_db = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" width="13" height="13" fill="none"><ellipse cx="10" cy="5.5" rx="6" ry="2.4" stroke="#{hex:06x}" stroke-width="1.4"/><path d="M4 5.5v4.5c0 1.33 2.69 2.4 6 2.4s6-1.07 6-2.4V5.5M4 10v4.5c0 1.33 2.69 2.4 6 2.4s6-1.07 6-2.4V10" stroke="#{hex:06x}" stroke-width="1.4"/></svg>"##,
        hex = t.text >> 8
    );
    let ico_bell = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" width="13" height="13" fill="none"><path d="M10 3a4.5 4.5 0 0 0-4.5 4.5v2.9L4 12.8v.7h12v-.7l-1.5-2.4V7.5A4.5 4.5 0 0 0 10 3Z" stroke="#{hex:06x}" stroke-width="1.4" stroke-linejoin="round"/><path d="M8.3 15.2a1.8 1.8 0 0 0 3.4 0" stroke="#{hex:06x}" stroke-width="1.4" stroke-linecap="round"/></svg>"##,
        hex = t.text >> 8
    );
    let ico_disp = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" width="13" height="13" fill="none"><rect x="2.5" y="3.5" width="15" height="10" rx="1.8" stroke="#{hex:06x}" stroke-width="1.4"/><path d="M7.5 16.5h5M10 13.5v3" stroke="#{hex:06x}" stroke-width="1.4" stroke-linecap="round"/></svg>"##,
        hex = t.text >> 8
    );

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

    // LEFT COLUMN: General & Shortcuts + Data & Privacy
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

    let general_card = set_card(t)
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

    let data_card = set_card(t)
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
                )),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .px(px(18.))
                .py(px(12.))
                .border_t_1()
                .border_color(c(t.stroke))
                .bg(rgb_a(0xc42b1c, 0.08))
                .child(
                    f_btn("set-clear", "Clear history", BtnVariant::Danger, BtnSize::Sm, t)
                        .on_click(move |_, w, cx| on_clr(Action::AskClearHistory, w, cx)),
                )
                .child(
                    f_btn(
                        "set-reset-all",
                        "Reset all settings",
                        BtnVariant::Danger,
                        BtnSize::Sm,
                        t,
                    )
                    .on_click(move |_, w, cx| on_rst_all(Action::AskResetAllSettings, w, cx)),
                ),
        );

    let left_col = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(general_card.with_animation(
            "set-card-gen",
            Animation::new(dur_ms(260, state.reduced_motion)).with_easing(ease_out_quint()),
            |el, d| el.opacity(d).mt(px(8. * (1.0 - d))),
        ))
        .child(data_card.with_animation(
            "set-card-data",
            Animation::new(dur_ms(300, state.reduced_motion)).with_easing(ease_out_quint()),
            |el, d| {
                let p = ((d - 0.12) / 0.88).clamp(0.0, 1.0);
                el.opacity(p).mt(px(8. * (1.0 - p)))
            },
        ));

    // RIGHT COLUMN: Quota Alerts + Displays + About
    let on_alert = on_action.clone();
    let on_test_toast = on_action.clone();
    let dnd_badge = if state.alert_dnd != AlertDnd::Off {
        Some(badge_sm(
            format!("Paused · {}", state.alert_dnd.badge_label()),
            BadgeTone::Warn,
            false,
            t,
        ))
    } else {
        None
    };

    let alert_right = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .when(state.alert_enabled, |d| {
            d.child(
                f_btn("set-test-toast", "Test", BtnVariant::Default, BtnSize::Sm, t)
                    .on_click(move |_, w, cx| on_test_toast(Action::SendTestToast, w, cx)),
            )
        })
        .child(
            toggle_switch("set-alert-sw", state.alert_enabled, state.reduced_motion, t)
                .on_click(move |_, w, cx| on_alert(Action::ToggleAlert, w, cx)),
        );

    let mut alert_card = set_card(t).child(set_card_head(
        ico_bell,
        "Quota Alerts",
        dnd_badge,
        Some(alert_right.into_any_element()),
        t,
    ));

    let alert_closing = !state.alert_enabled && closing.alert_panel;
    if state.alert_enabled || alert_closing {
        let target = state.alert_target;
        let is_all = target.is_none();
        let ov = target.and_then(|id| state.alert_overrides.get(id.0).and_then(|x| *x));
        let is_custom = !is_all && ov.is_some();
        let is_muted = ov.is_some_and(|o| o.muted);
        let rule_5h_on = ov.map_or(state.alert_5h_on, |o| o.enabled_5h);
        let rule_5h_pct = ov.map_or(state.alert_5h_pct, |o| o.pct_5h);
        let rule_wk_on = ov.map_or(state.alert_wk_on, |o| o.enabled_wk);
        let rule_wk_pct = ov.map_or(state.alert_wk_pct, |o| o.pct_wk);
        let locked = (!is_all && !is_custom) || is_muted;

        let mut pills = div()
            .id("al-scope-pills")
            .flex()
            .items_center()
            .gap(px(6.))
            .overflow_x_scroll();
        let on_all = on_action.clone();
        pills = pills.child(
            div()
                .id("al-scope-all")
                .flex_none()
                .px(px(10.))
                .py(px(5.))
                .rounded_full()
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .cursor_pointer()
                .when(is_all, |d| {
                    d.bg(c(t.accent)).text_color(c(t.accent_text))
                })
                .when(!is_all, |d| {
                    d.bg(rgb_a(t.text >> 8, 0.06))
                        .text_color(c(t.text_2))
                        .hover(move |s| s.text_color(c(t.text)))
                })
                .on_click(move |_, w, cx| on_all(Action::SetAlertTarget(None), w, cx))
                .child("All providers"),
        );
        for &pid in active {
            let act = target == Some(pid);
            let has_ov = state.alert_overrides.get(pid.0).and_then(|x| *x).is_some();
            let cb = on_action.clone();
            pills = pills.child(
                div()
                    .id(gpui::ElementId::Name(format!("al-scope-{}", pid.0).into()))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .px(px(10.))
                    .py(px(5.))
                    .rounded_full()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .cursor_pointer()
                    .when(act, |d| d.bg(c(t.accent)).text_color(c(t.accent_text)))
                    .when(!act, |d| {
                        d.bg(rgb_a(t.text >> 8, 0.06))
                            .text_color(c(t.text_2))
                            .hover(move |s| s.text_color(c(t.text)))
                    })
                    .on_click(move |_, w, cx| cb(Action::SetAlertTarget(Some(pid)), w, cx))
                    .child(registry::get(pid).meta.short)
                    .when(has_ov, |d| {
                        d.child(div().size(px(5.)).rounded_full().bg(rgb(0xf59e0b)))
                    }),
            );
        }

        let mut body = div()
            .p(px(16.))
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(pills);

        if let Some(pid) = target {
            let on_ov_tog = on_action.clone();
            let on_ov_rst = on_action.clone();
            body = body.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(12.))
                    .py(px(8.))
                    .rounded(px(9.))
                    .bg(rgb_a(t.text >> 8, 0.03))
                    .border_1()
                    .border_color(c(t.stroke))
                    .child(
                        div()
                            .text_size(px(12.))
                            .text_color(c(t.text_2))
                            .child(format!("Custom rule · {}", registry::get(pid).meta.short)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .when(is_custom, |d| {
                                d.child(
                                    f_btn("al-ov-rst", "Reset", BtnVariant::Ghost, BtnSize::Sm, t)
                                        .on_click(move |_, w, cx| {
                                            on_ov_rst(Action::ResetAlertOverride(pid), w, cx)
                                        }),
                                )
                            })
                            .child(
                                toggle_switch("al-ov-sw", is_custom, state.reduced_motion, t)
                                    .on_click(move |_, w, cx| {
                                        on_ov_tog(Action::ToggleAlertOverride(pid), w, cx)
                                    }),
                            ),
                    ),
            );
            if is_custom {
                let on_mute = on_action.clone();
                body = body.child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(12.))
                        .py(px(8.))
                        .rounded(px(9.))
                        .bg(rgb_a(t.text >> 8, 0.03))
                        .border_1()
                        .border_color(c(t.stroke))
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(c(t.text_2))
                                .child(format!("Mute {} alerts", registry::get(pid).meta.short)),
                        )
                        .child(
                            toggle_switch("al-ov-mute", is_muted, state.reduced_motion, t)
                                .on_click(move |_, w, cx| {
                                    on_mute(Action::ToggleAlertOverrideMute(pid), w, cx)
                                }),
                        ),
                );
            }
        }

        let on_5h_tog = on_action.clone();
        let on_5h_sl = on_action.clone();
        let on_wk_tog = on_action.clone();
        let on_wk_sl = on_action.clone();
        let on_rst_tog = on_action.clone();

        body = body
            .child(alert_window_row(
                "5h",
                "5h window",
                rule_5h_on,
                rule_5h_pct,
                locked,
                state.reduced_motion,
                t,
                move |w, cx| on_5h_tog(Action::ToggleAlert5h, w, cx),
                move |v, w, cx| on_5h_sl(Action::SetAlert5hPct(v), w, cx),
            ))
            .child(alert_window_row(
                "wk",
                "Weekly window",
                rule_wk_on,
                rule_wk_pct,
                locked,
                state.reduced_motion,
                t,
                move |w, cx| on_wk_tog(Action::ToggleAlertWk, w, cx),
                move |v, w, cx| on_wk_sl(Action::SetAlertWkPct(v), w, cx),
            ))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .pt(px(12.))
                    .border_t_1()
                    .border_color(c(t.stroke))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(c(t.text_2))
                            .child("Notify on 100% reset"),
                    )
                    .child(
                        toggle_switch("set-alert-reset", state.alert_reset, state.reduced_motion, t)
                            .on_click(move |_, w, cx| on_rst_tog(Action::ToggleAlertReset, w, cx)),
                    ),
            )
            .child({
                let mut dnd_bar = div()
                    .flex()
                    .gap(px(4.))
                    .p(px(3.))
                    .rounded(px(8.))
                    .bg(c(t.card_solid))
                    .border_1()
                    .border_color(c(t.stroke));
                for dnd in AlertDnd::ALL {
                    let act = state.alert_dnd == dnd;
                    let is_paused = dnd != AlertDnd::Off;
                    let cb = on_action.clone();
                    dnd_bar = dnd_bar.child(
                        div()
                            .id(gpui::ElementId::Name(
                                format!("dnd-{}", dnd.label()).into(),
                            ))
                            .flex_1()
                            .py(px(5.))
                            .rounded(px(6.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(11.5))
                            .font_weight(if act {
                                FontWeight::SEMIBOLD
                            } else {
                                FontWeight::MEDIUM
                            })
                            .cursor_pointer()
                            .when(act && is_paused, |d| {
                                d.bg(rgb_a(0xf59e0b, 0.18)).text_color(rgb(0xfbbf24))
                            })
                            .when(act && !is_paused, |d| {
                                d.bg(c(t.card_hover)).text_color(c(t.text))
                            })
                            .when(!act, |d| {
                                d.text_color(c(t.text_2))
                                    .hover(move |s| s.text_color(c(t.text)))
                            })
                            .on_click(move |_, w, cx| cb(Action::SetAlertDnd(dnd), w, cx))
                            .child(dnd.label()),
                    );
                }
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .pt(px(12.))
                    .border_t_1()
                    .border_color(c(t.stroke))
                    .child(
                        div()
                            .text_size(px(12.5))
                            .text_color(c(t.text_2))
                            .child("Pause alerts"),
                    )
                    .child(dnd_bar)
            });

        alert_card = alert_card.child(
            div()
                .overflow_hidden()
                .child(body)
                .with_animation(
                    gpui::ElementId::Name(
                        if alert_closing {
                            "set-alert-acc-close"
                        } else {
                            "set-alert-acc-open"
                        }
                        .into(),
                    ),
                    Animation::new(dur_ms(MS_ACCORDION, state.reduced_motion))
                        .with_easing(ease_out_quint()),
                    move |el, d| {
                        let p = if alert_closing { 1.0 - d } else { d };
                        el.opacity(p).max_h(px(520. * p))
                    },
                ),
        );
    }

    // Displays card (right column between Quota Alerts and About)
    let disp_card = set_card(t)
        .flex_1()
        .child(set_card_head(ico_disp, "Displays", None, None, t))
        .child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .justify_center()
                .child(set_row(
                    "Taskbar readout",
                    display_chips("tb", &state.taskbar_displays, t, on_action, true),
                    false,
                    false,
                    t,
                ))
                .child(set_row(
                    "Hot corner",
                    display_chips("hc", &state.hot_displays, t, on_action, false),
                    true,
                    !state.hot_enabled,
                    t,
                )),
        );

    // About card
    let on_upd = on_action.clone();
    let upd_lbl = match state.update_state {
        UpdateState::Idle => "Check for updates",
        UpdateState::Checking => "Checking…",
        UpdateState::UpToDate => "Up to date ✓",
    };
    let about_card = set_card(t).child(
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
                f_btn("set-upd", upd_lbl, BtnVariant::Default, BtnSize::Sm, t)
                    .on_click(move |_, w, cx| on_upd(Action::CheckForUpdates, w, cx)),
            ),
    );

    let right_col = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(alert_card.with_animation(
            "set-card-alert",
            Animation::new(dur_ms(280, state.reduced_motion)).with_easing(ease_out_quint()),
            |el, d| {
                let p = ((d - 0.08) / 0.92).clamp(0.0, 1.0);
                el.opacity(p).mt(px(8. * (1.0 - p)))
            },
        ))
        .child(disp_card.with_animation(
            "set-card-disp",
            Animation::new(dur_ms(320, state.reduced_motion)).with_easing(ease_out_quint()),
            |el, d| {
                let p = ((d - 0.16) / 0.84).clamp(0.0, 1.0);
                el.opacity(p).mt(px(8. * (1.0 - p)))
            },
        ))
        .child(about_card.with_animation(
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

fn set_card(t: ShellTokens) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .rounded(px(12.))
        .bg(c(t.card))
        .border_1()
        .border_color(c(t.stroke))
        .shadow(crate::design::card_shadows(t))
        .hover(move |s| s.border_color(c(t.stroke_strong)))
        .overflow_hidden()
}

fn set_card_head(
    icon_svg: String,
    title: &'static str,
    badge: Option<gpui::Div>,
    right: Option<AnyElement>,
    t: ShellTokens,
) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.))
        .px(px(18.))
        .py(px(13.))
        .bg(rgb_a(t.text >> 8, 0.035))
        .border_b_1()
        .border_color(c(t.stroke))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(9.))
                .child(
                    div()
                        .size(px(26.))
                        .flex_none()
                        .rounded(px(7.))
                        .bg(rgb_a(t.text >> 8, 0.10))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(svg_icon(icon_svg, 13., 13.)),
                )
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child(title),
                )
                .when_some(badge, |d, b| d.child(b)),
        )
        .when_some(right, |d, r| d.child(r))
}

fn set_row(
    label: &'static str,
    control: AnyElement,
    border_top: bool,
    dimmed: bool,
    t: ShellTokens,
) -> gpui::Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .px(px(18.))
        .py(px(12.))
        .when(border_top, |d| d.border_t_1().border_color(c(t.stroke)))
        .when(dimmed, |d| d.opacity(0.42))
        .when(!dimmed, |d| d.hover(move |s| s.bg(rgb_a(t.text >> 8, 0.025))))
        .child(
            div()
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(c(t.text_2))
                .child(label),
        )
        .child(control)
}

fn alert_window_row(
    id_tag: &'static str,
    label: &'static str,
    enabled: bool,
    pct: u8,
    locked: bool,
    reduced_motion: bool,
    t: ShellTokens,
    on_toggle: impl Fn(&mut gpui::Window, &mut gpui::App) + 'static,
    on_slide: impl Fn(u8, &mut gpui::Window, &mut gpui::App) + 'static + Clone,
) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .p(px(12.))
        .rounded(px(10.))
        .bg(rgb_a(t.text >> 8, 0.03))
        .border_1()
        .border_color(c(t.stroke))
        .when(!enabled || locked, |d| d.opacity(0.45))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(9.))
                        .child(
                            toggle_switch(
                                gpui::ElementId::Name(format!("al-sw-{id_tag}").into()),
                                enabled,
                                reduced_motion,
                                t,
                            )
                            .when(!locked, |d| {
                                d.on_click(move |_, w, cx| on_toggle(w, cx))
                            }),
                        )
                        .child(
                            div()
                                .text_size(px(12.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c(t.text))
                                .child(label),
                        ),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child(format!("{pct}%")),
                ),
        )
        .child(step_slider(
            if id_tag == "5h" { "al-sl-5h" } else { "al-sl-wk" },
            5,
            95,
            u16::from(pct),
            10,
            t,
            move |v, w, cx| {
                if !locked && enabled {
                    on_slide(v as u8, w, cx);
                }
            },
        ))
}

fn display_chips(
    prefix: &'static str,
    selected: &Option<Vec<u8>>,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
    is_taskbar: bool,
) -> AnyElement {
    let is_all = selected.is_none();
    let on_all = on_action.clone();
    let mut row = div().flex().items_center().gap(px(8.)).child(
        chip_btn(format!("{prefix}-all"), "All", is_all, t).on_click(move |_, w, cx| {
            on_all(
                if is_taskbar {
                    Action::SelectAllTaskbarDisplays
                } else {
                    Action::SelectAllHotDisplays
                },
                w,
                cx,
            )
        }),
    );
    for d in CONNECTED_DISPLAYS {
        let active = selected.as_ref().is_some_and(|l| l.contains(&d.id));
        let cb = on_action.clone();
        row = row.child(
            chip_btn(format!("{prefix}-{}", d.id), d.label, active, t).on_click(move |_, w, cx| {
                cb(
                    if is_taskbar {
                        Action::ToggleTaskbarDisplay(d.id)
                    } else {
                        Action::ToggleHotDisplay(d.id)
                    },
                    w,
                    cx,
                )
            }),
        );
    }
    row.into_any_element()
}

fn chip_btn(id: String, label: &'static str, active: bool, t: ShellTokens) -> gpui::Stateful<gpui::Div> {
    div()
        .id(gpui::ElementId::Name(id.into()))
        .h(px(28.))
        .min_w(px(34.))
        .px(px(11.))
        .rounded(px(7.))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(11.5))
        .font_weight(if active {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::MEDIUM
        })
        .cursor_pointer()
        .when(active, |d| {
            d.bg(c(t.accent))
                .border_1()
                .border_color(c(t.accent))
                .text_color(c(t.accent_text))
        })
        .when(!active, |d| {
            d.bg(rgb_a(t.text >> 8, 0.05))
                .border_1()
                .border_color(c(t.stroke))
                .text_color(c(t.text_2))
                .hover(move |s| {
                    s.bg(rgb_a(t.text >> 8, 0.10))
                        .border_color(c(t.stroke_strong))
                        .text_color(c(t.text))
                })
        })
        .child(label)
}
