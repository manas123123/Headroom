use crate::{
    design::{MS_ACCORDION, ShellTokens, c, dur_ms, rgb_a},
    domain::{AlertScope, HotPosition, REFRESH_INTERVALS},
    state::{Action, AppState},
    ui::{
        components::{
            BtnSize, BtnVariant, f_btn, f_card, f_row, page_title, section_lbl, seg_btn, seg_group,
            step_slider, toggle_switch,
        },
        shell::ClosingFlags,
    },
};
use gpui::{
    Animation, AnimationExt, AnyElement, FontWeight, div, ease_out_quint, prelude::*, px, relative,
};

pub fn render_settings(
    state: &AppState,
    t: ShellTokens,
    closing: &ClosingFlags,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let on_hot = on_action.clone();
    let on_test_hot = on_action.clone();
    let on_d0 = on_action.clone();
    let on_d1 = on_action.clone();

    // 1. Hot Corners & Edges (Priority #1)
    let mut hot_card = f_card(t).child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c(t.text))
                    .child("Hot Corners & Edges"),
            )
            .child(
                toggle_switch("set-hot-sw", state.hot_enabled, state.reduced_motion, t)
                    .on_click(move |_, w, cx| on_hot(Action::ToggleHotCorner, w, cx)),
            ),
    );
    let hot_closing = !state.hot_enabled && closing.hot_panel;
    if state.hot_enabled || hot_closing {
        let mut delay_seg = seg_group(t);
        for ms in [200u32, 350, 600] {
            let cb = on_action.clone();
            delay_seg = delay_seg.child(
                seg_btn(
                    gpui::ElementId::Name(format!("set-delay-{ms}").into()),
                    format!("{ms} ms"),
                    state.delay_ms == ms,
                    t,
                )
                .on_click(move |_, w, cx| cb(Action::SetHotDelay(ms), w, cx)),
            );
        }
        hot_card =
            hot_card.child(
                div()
                    .flex()
                    .gap(px(18.))
                    .items_center()
                    .child(interactive_monitor(state.hot_position, t, on_action))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .gap(px(11.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(12.))
                                    .child(
                                        div()
                                            .w(px(68.))
                                            .text_size(px(12.))
                                            .text_color(c(t.text_3))
                                            .child("Position"),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(13.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(c(t.text))
                                            .child(state.hot_position.label()),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(12.))
                                    .child(
                                        div()
                                            .w(px(68.))
                                            .text_size(px(12.))
                                            .text_color(c(t.text_3))
                                            .child("Delay"),
                                    )
                                    .child(delay_seg),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(12.))
                                    .child(
                                        div()
                                            .w(px(68.))
                                            .text_size(px(12.))
                                            .text_color(c(t.text_3))
                                            .child("Display"),
                                    )
                                    .child(
                                        seg_group(t)
                                            .child(
                                                seg_btn(
                                                    "set-disp-0",
                                                    "Primary",
                                                    !state.second_display,
                                                    t,
                                                )
                                                .on_click(move |_, w, cx| {
                                                    on_d0(Action::SetSecondDisplay(false), w, cx)
                                                }),
                                            )
                                            .child(
                                                seg_btn(
                                                    "set-disp-1",
                                                    "Second",
                                                    state.second_display,
                                                    t,
                                                )
                                                .on_click(move |_, w, cx| {
                                                    on_d1(Action::SetSecondDisplay(true), w, cx)
                                                }),
                                            ),
                                    ),
                            )
                            .child(
                                div().flex().pt(px(2.)).child(
                                    f_btn(
                                        "set-test-hot",
                                        "Test notch",
                                        BtnVariant::Accent,
                                        BtnSize::Sm,
                                        t,
                                    )
                                    .on_click(
                                        move |_, w, cx| on_test_hot(Action::TestNotch, w, cx),
                                    ),
                                ),
                            ),
                    )
                    .with_animation(
                        if hot_closing {
                            "set-hot-acc-out"
                        } else {
                            "set-hot-acc"
                        },
                        Animation::new(dur_ms(
                            if hot_closing { 150 } else { MS_ACCORDION },
                            state.reduced_motion,
                        ))
                        .with_easing(ease_out_quint()),
                        move |el, d| {
                            let p = if hot_closing { d } else { 1.0 - d };
                            el.opacity(1.0 - p).mt(px(-6. * p))
                        },
                    ),
            );
    }

    // 2. Quota Alerts (Priority #2)
    let on_alert = on_action.clone();
    let on_th = on_action.clone();
    let on_toast = on_action.clone();
    let on_ar = on_action.clone();
    let mut alert_card = f_card(t).child(
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c(t.text))
                    .child("Quota Alerts"),
            )
            .child(
                toggle_switch("set-alert-sw", state.alert_enabled, state.reduced_motion, t)
                    .on_click(move |_, w, cx| on_alert(Action::ToggleAlert, w, cx)),
            ),
    );
    let alert_closing = !state.alert_enabled && closing.alert_panel;
    if state.alert_enabled || alert_closing {
        let mut scope_seg = seg_group(t);
        for sc in AlertScope::ALL {
            let cb = on_action.clone();
            scope_seg = scope_seg.child(
                seg_btn(
                    gpui::ElementId::Name(format!("set-scope-{}", sc.label()).into()),
                    sc.label(),
                    state.alert_scope == sc,
                    t,
                )
                .on_click(move |_, w, cx| cb(Action::SetAlertScope(sc), w, cx)),
            );
        }
        alert_card = alert_card.child(
            div()
                .flex()
                .flex_col()
                .gap(px(10.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child(format!("Alert below {}%", state.alert_threshold)),
                )
                .child(
                    div()
                        .relative()
                        .w_full()
                        .h(px(10.))
                        .rounded_full()
                        .bg(c(t.card_solid))
                        .overflow_hidden()
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .top(px(2.5))
                                .bottom(px(2.5))
                                .w(relative(0.68))
                                .rounded_full()
                                .bg(rgb_a(t.accent >> 8, 0.72)),
                        )
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .top_0()
                                .bottom_0()
                                .w(relative(f32::from(state.alert_threshold) / 100.0))
                                .bg(rgb_a(t.err >> 8, 0.35))
                                .border_r_2()
                                .border_color(c(t.err)),
                        ),
                )
                .child(step_slider(
                    "set-th",
                    5,
                    50,
                    u16::from(state.alert_threshold),
                    10,
                    t,
                    move |v, w, cx| on_th(Action::SetAlertThreshold(v as u8), w, cx),
                ))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(scope_seg)
                        .child(
                            f_btn(
                                "set-test-toast",
                                "Send test alert",
                                BtnVariant::Default,
                                BtnSize::Sm,
                                t,
                            )
                            .on_click(move |_, w, cx| on_toast(Action::SendTestToast, w, cx)),
                        ),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .pt(px(8.))
                        .border_t_1()
                        .border_color(c(t.stroke))
                        .child(
                            div()
                                .text_color(c(t.text_2))
                                .child("Notify when window resets to 100%"),
                        )
                        .child(
                            toggle_switch(
                                "set-alert-reset",
                                state.alert_reset,
                                state.reduced_motion,
                                t,
                            )
                            .on_click(move |_, w, cx| on_ar(Action::ToggleAlertReset, w, cx)),
                        ),
                )
                .with_animation(
                    if alert_closing {
                        "set-alert-acc-out"
                    } else {
                        "set-alert-acc"
                    },
                    Animation::new(dur_ms(
                        if alert_closing { 150 } else { MS_ACCORDION },
                        state.reduced_motion,
                    ))
                    .with_easing(ease_out_quint()),
                    move |el, d| {
                        let p = if alert_closing { d } else { 1.0 - d };
                        el.opacity(1.0 - p).mt(px(-6. * p))
                    },
                ),
        );
    }

    // 3. Taskbar & Tray
    let on_tb0 = on_action.clone();
    let on_tb1 = on_action.clone();
    let on_hov = on_action.clone();
    let on_lnch = on_action.clone();
    let taskbar_sec = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(section_lbl("Taskbar & Tray", t))
        .child(
            f_row(t)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child("Always-on placement"),
                )
                .child(
                    seg_group(t)
                        .child(
                            seg_btn("set-tb-0", "Bottom-left", !state.tray_only, t).on_click(
                                move |_, w, cx| on_tb0(Action::SetTrayOnly(false), w, cx),
                            ),
                        )
                        .child(
                            seg_btn("set-tb-1", "Tray fallback", state.tray_only, t)
                                .on_click(move |_, w, cx| on_tb1(Action::SetTrayOnly(true), w, cx)),
                        ),
                ),
        )
        .child(
            f_row(t)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child("Open popup on hover"),
                )
                .child(
                    toggle_switch("set-hover", state.hover_open, state.reduced_motion, t)
                        .on_click(move |_, w, cx| on_hov(Action::ToggleHoverOpen, w, cx)),
                ),
        )
        .child(
            f_row(t)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child("Launch at sign-in"),
                )
                .child(
                    toggle_switch(
                        "set-launch",
                        state.launch_at_signin,
                        state.reduced_motion,
                        t,
                    )
                    .on_click(move |_, w, cx| on_lnch(Action::ToggleLaunchAtSignin, w, cx)),
                ),
        );

    // 4. Display
    let on_u0 = on_action.clone();
    let on_u1 = on_action.clone();
    let on_c0 = on_action.clone();
    let on_c1 = on_action.clone();
    let display_sec = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(section_lbl("Display", t))
        .child(
            f_row(t)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child("Quota display"),
                )
                .child(
                    seg_group(t)
                        .child(
                            seg_btn("set-u-0", "Remaining", !state.show_used, t)
                                .on_click(move |_, w, cx| on_u0(Action::SetShowUsed(false), w, cx)),
                        )
                        .child(
                            seg_btn("set-u-1", "Used", state.show_used, t)
                                .on_click(move |_, w, cx| on_u1(Action::SetShowUsed(true), w, cx)),
                        ),
                ),
        )
        .child(
            f_row(t)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child("Reset time"),
                )
                .child(
                    seg_group(t)
                        .child(
                            seg_btn("set-c-0", "Countdown", !state.show_clock, t).on_click(
                                move |_, w, cx| on_c0(Action::SetShowClock(false), w, cx),
                            ),
                        )
                        .child(
                            seg_btn("set-c-1", "Clock", state.show_clock, t)
                                .on_click(move |_, w, cx| on_c1(Action::SetShowClock(true), w, cx)),
                        ),
                ),
        );

    // 5. Data & Privacy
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
    let mut ret_seg = seg_group(t);
    for d in [7u32, 30, 90] {
        let cb = on_action.clone();
        ret_seg = ret_seg.child(
            seg_btn(
                gpui::ElementId::Name(format!("set-ret-{d}").into()),
                format!("{d}d"),
                state.retention_days == d,
                t,
            )
            .on_click(move |_, w, cx| cb(Action::SetRetentionDays(d), w, cx)),
        );
    }
    let on_rec = on_action.clone();
    let on_ask = on_action.clone();
    let on_confirm = on_action.clone();
    let on_cancel = on_action.clone();

    let mut data_sec = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(section_lbl("Data & Privacy", t))
        .child(
            f_row(t)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child("Refresh interval"),
                )
                .child(ref_seg),
        )
        .child(
            f_row(t)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child("Retention"),
                )
                .child(ret_seg),
        )
        .child(
            f_row(t)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child("Record history"),
                )
                .child(
                    toggle_switch("set-rec", state.record_history, state.reduced_motion, t)
                        .on_click(move |_, w, cx| on_rec(Action::ToggleRecordHistory, w, cx)),
                ),
        )
        .child(
            f_row(t)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child("Clear history"),
                )
                .child(
                    f_btn(
                        "set-ask-clear",
                        "Clear history",
                        BtnVariant::Danger,
                        BtnSize::Sm,
                        t,
                    )
                    .on_click(move |_, w, cx| on_ask(Action::AskClearHistory, w, cx)),
                ),
        );
    if state.confirm_clear {
        data_sec = data_sec.child(
            f_row(t)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child("Clear sample history?"),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(6.))
                        .child(
                            f_btn(
                                "set-confirm-clear",
                                "Confirm",
                                BtnVariant::Danger,
                                BtnSize::Sm,
                                t,
                            )
                            .on_click(move |_, w, cx| {
                                on_confirm(Action::ConfirmClearHistory, w, cx)
                            }),
                        )
                        .child(
                            f_btn(
                                "set-cancel-clear",
                                "Cancel",
                                BtnVariant::Default,
                                BtnSize::Sm,
                                t,
                            )
                            .on_click(move |_, w, cx| on_cancel(Action::CancelClearHistory, w, cx)),
                        ),
                ),
        );
    }

    div()
        .flex()
        .flex_col()
        .gap(px(18.))
        .child(page_title("Settings", t))
        .child(hot_card)
        .child(alert_card)
        .child(taskbar_sec)
        .child(display_sec)
        .child(data_sec)
        .child(
            div()
                .text_size(px(11.5))
                .text_color(c(t.text_3))
                .child("History is stored locally on this device."),
        )
        .into_any_element()
}

fn interactive_monitor(
    selected: HotPosition,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let mut mon = div()
        .relative()
        .w(px(308.))
        .h(px(192.))
        .flex_none()
        .rounded(px(8.))
        .bg(c(t.mica))
        .border_2()
        .border_color(c(t.stroke_strong))
        .overflow_hidden()
        .child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .h(px(13.))
                .bg(c(t.card_solid)),
        );

    for pos in HotPosition::ALL {
        let active = selected == pos;
        let cb = on_action.clone();
        let mut z = div()
            .id(gpui::ElementId::Name(
                format!("mon-zone-{}", pos.short()).into(),
            ))
            .absolute()
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(9.5))
            .font_weight(if active {
                FontWeight::BOLD
            } else {
                FontWeight::MEDIUM
            })
            .border_1()
            .cursor_pointer()
            .when(active, |d| {
                d.bg(c(t.accent))
                    .text_color(c(t.accent_text))
                    .border_color(c(t.accent))
                    .shadow(vec![gpui::BoxShadow {
                        color: rgb_a(t.accent >> 8, 0.48).into(),
                        offset: gpui::point(px(0.), px(0.)),
                        blur_radius: px(10.),
                        spread_radius: px(1.),
                    }])
            })
            .when(!active, |d| {
                d.bg(c(t.layer))
                    .text_color(c(t.text_3))
                    .border_color(c(t.stroke_strong))
                    .hover(move |s| s.border_color(c(t.accent)).text_color(c(t.text)))
            })
            .on_click(move |_, w, cx| cb(Action::SetHotPosition(pos), w, cx))
            .child(pos.short());

        z = match pos {
            HotPosition::TopLeft => z.top_0().left_0().w(px(46.)).h(px(28.)).rounded_br(px(10.)),
            HotPosition::TopCenter => z
                .top_0()
                .left(px(120.))
                .w(px(68.))
                .h(px(22.))
                .rounded_b(px(10.)),
            HotPosition::TopRight => z
                .top_0()
                .right_0()
                .w(px(46.))
                .h(px(28.))
                .rounded_bl(px(10.)),
            HotPosition::MiddleLeft => z
                .left_0()
                .top(px(62.))
                .w(px(24.))
                .h(px(56.))
                .rounded_r(px(10.)),
            HotPosition::MiddleRight => z
                .right_0()
                .top(px(62.))
                .w(px(24.))
                .h(px(56.))
                .rounded_l(px(10.)),
            HotPosition::BottomLeft => z
                .bottom_0()
                .left_0()
                .w(px(46.))
                .h(px(28.))
                .rounded_tr(px(10.)),
            HotPosition::BottomCenter => z
                .bottom_0()
                .left(px(120.))
                .w(px(68.))
                .h(px(22.))
                .rounded_t(px(10.)),
            HotPosition::BottomRight => z
                .bottom_0()
                .right_0()
                .w(px(46.))
                .h(px(28.))
                .rounded_tl(px(10.)),
        };
        mon = mon.child(z);
    }

    mon.into_any_element()
}
