use crate::{
    design::{MS_POPUP_OPEN, ShellTokens, c, dur_ms, rgb_a},
    domain::{AppModal, HotPosition, PopupMode},
    state::{Action, AppState, ToastMessage},
    surfaces::popup::{PopupOpts, render_popup},
    ui::components::{BtnSize, BtnVariant, f_btn, svg_icon},
};
use gpui::{Animation, AnimationExt, AnyElement, FontWeight, Window, div, ease_out_quint, prelude::*, px};

pub(super) fn render_notice(
    state: &AppState,
    closing_notice: Option<&str>,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut Window, &mut gpui::App) + 'static + Clone),
) -> Option<AnyElement> {
    let notice_is_closing = state.notice.is_none() && closing_notice.is_some();
    let msg = state.notice.as_deref().or(closing_notice)?;
    let on_dis = on_action.clone();
    Some(
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .px(px(14.))
            .py(px(9.))
            .rounded(px(8.))
            .bg(c(t.accent_soft))
            .border_1()
            .border_color(rgb_a(t.accent >> 8, 0.32))
            .text_size(px(12.5))
            .text_color(c(t.text))
            .child(msg.to_string())
            .child(
                f_btn("notice-dismiss", "✕", BtnVariant::Ghost, BtnSize::Sm, t)
                    .on_click(move |_, w, cx| on_dis(Action::DismissNotice, w, cx)),
            )
            .with_animation(
                gpui::ElementId::Name(
                    if notice_is_closing {
                        "notice-out"
                    } else {
                        "notice-in"
                    }
                    .into(),
                ),
                Animation::new(dur_ms(
                    if notice_is_closing { 150 } else { 180 },
                    state.reduced_motion,
                ))
                .with_easing(ease_out_quint()),
                move |el, d| {
                    let p = if notice_is_closing { d } else { 1.0 - d };
                    el.opacity(1.0 - p).mt(px(-6. * p))
                },
            )
            .into_any_element(),
    )
}

pub(super) fn render_popup_overlay(
    state: &AppState,
    pop_closing: bool,
    on_action: &(impl Fn(Action, &mut Window, &mut gpui::App) + 'static + Clone),
) -> [AnyElement; 2] {
    let on_bd = on_action.clone();
    let backdrop = div()
        .id("popup-backdrop")
        .absolute()
        .inset_0()
        .bg(rgb_a(0x000000, 0.28))
        .on_click(move |_, w, cx| on_bd(Action::ClosePopup, w, cx))
        .with_animation(
            gpui::ElementId::Name(
                if pop_closing {
                    "backdrop-out"
                } else {
                    "backdrop-in"
                }
                .into(),
            ),
            Animation::new(dur_ms(160, state.reduced_motion)).with_easing(ease_out_quint()),
            move |el, d| el.opacity(if pop_closing { 1.0 - d } else { d }),
        )
        .into_any_element();

    let fillets = if state.popup_mode == PopupMode::Notch {
        Some(state.popup_anchor)
    } else {
        None
    };
    let pop_el = render_popup(
        state,
        PopupOpts {
            skin: state.skin,
            live: true,
            interactive: true,
            fillets,
            external_fillets: false,
            scaled: true,
            id_prefix: "live-pop",
            max_width: None,
            fill_window: false,
            scale_override: None,
            theme_override: None,
            page_override: None,
            drag: None,
        },
        on_action.clone(),
    );
    let mut host = div().absolute();
    host = match (state.popup_mode, state.popup_anchor) {
        (PopupMode::Tray, HotPosition::BottomLeft) => host.bottom(px(16.)).left(px(16.)),
        (PopupMode::Tray, _) => host.bottom(px(16.)).right(px(16.)),
        (PopupMode::Notch, HotPosition::TopLeft) => host.top_0().left_0(),
        (PopupMode::Notch, HotPosition::TopCenter) => {
            host.top_0().left_0().right_0().flex().justify_center()
        }
        (PopupMode::Notch, HotPosition::TopRight) => host.top_0().right_0(),
        (PopupMode::Notch, HotPosition::MiddleLeft) => {
            host.left_0().top_0().bottom_0().flex().items_center()
        }
        (PopupMode::Notch, HotPosition::MiddleRight) => {
            host.right_0().top_0().bottom_0().flex().items_center()
        }
        (PopupMode::Notch, HotPosition::BottomLeft) => host.bottom_0().left_0(),
        (PopupMode::Notch, HotPosition::BottomCenter) => {
            host.bottom_0().left_0().right_0().flex().justify_center()
        }
        (PopupMode::Notch, HotPosition::BottomRight) => host.bottom_0().right_0(),
    };
    let (dx, dy) = match (state.popup_mode, state.popup_anchor) {
        (
            PopupMode::Notch,
            HotPosition::TopLeft | HotPosition::TopCenter | HotPosition::TopRight,
        ) => (0.0, -16.0),
        (PopupMode::Notch, HotPosition::MiddleLeft) => (-16.0, 0.0),
        (PopupMode::Notch, HotPosition::MiddleRight) => (16.0, 0.0),
        (
            PopupMode::Notch,
            HotPosition::BottomLeft | HotPosition::BottomCenter | HotPosition::BottomRight,
        ) => (0.0, 16.0),
        (PopupMode::Tray, _) => (0.0, 12.0),
    };
    let pop_host = host
        .child(
            div().child(pop_el).with_animation(
                gpui::ElementId::Name(
                    format!(
                        "live-pop-{}-{:?}-{:?}",
                        if pop_closing { "out" } else { "in" },
                        state.popup_mode,
                        state.popup_anchor
                    )
                    .into(),
                ),
                Animation::new(dur_ms(
                    if pop_closing { 160 } else { MS_POPUP_OPEN },
                    state.reduced_motion,
                ))
                .with_easing(ease_out_quint()),
                move |el, d| {
                    let p = if pop_closing { d } else { 1.0 - d };
                    el.opacity(1.0 - p).mt(px(dy * p)).ml(px(dx * p))
                },
            ),
        )
        .into_any_element();

    [backdrop, pop_host]
}

pub(super) fn render_modal(
    modal: AppModal,
    reduced_motion: bool,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let on_cancel = on_action.clone();
    let on_cancel_bd = on_action.clone();
    let on_confirm = on_action.clone();
    let (title, body, confirm_lbl, confirm_act) = match modal {
        AppModal::ClearHistory => (
            "Clear usage history?",
            "This removes all locally recorded quota snapshots and resets your activity heatmap. Connected providers and settings are kept.",
            "Clear history",
            Action::ConfirmClearHistory,
        ),
        AppModal::ResetAll => (
            "Reset all settings?",
            "This restores all Studio themes, skins, alerts, display rules, and shortcuts to defaults. Connected providers and history are kept.",
            "Reset all settings",
            Action::ConfirmResetAllSettings,
        ),
    };
    div()
        .id("modal-backdrop")
        .absolute()
        .inset_0()
        .bg(rgb_a(0x000000, 0.56))
        .flex()
        .items_center()
        .justify_center()
        .on_click(move |_, w, cx| on_cancel_bd(Action::CancelModal, w, cx))
        .child(
            div()
                .id("modal-card")
                .w(px(400.))
                .rounded(px(12.))
                .bg(c(t.card))
                .border_1()
                .border_color(c(t.stroke_strong))
                .p(px(20.))
                .flex()
                .flex_col()
                .gap(px(14.))
                .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation();
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            div()
                                .size(px(30.))
                                .rounded(px(8.))
                                .bg(rgb_a(0xef4444, 0.14))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(svg_icon(
                                    r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" width="14" height="14" fill="none"><path d="M8 2.4L14 13H2L8 2.4Z" stroke="#f87171" stroke-width="1.4" stroke-linejoin="round"/><path d="M8 6.4v3M8 11.2h.01" stroke="#f87171" stroke-width="1.4" stroke-linecap="round"/></svg>"##.to_string(),
                                    14.0,
                                    14.0,
                                )),
                        )
                        .child(
                            div()
                                .text_size(px(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c(t.text))
                                .child(title),
                        ),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(c(t.text_2))
                        .child(body),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(8.))
                        .pt(px(4.))
                        .child(
                            f_btn("modal-cancel", "Cancel", BtnVariant::Default, BtnSize::Sm, t)
                                .on_click(move |_, w, cx| on_cancel(Action::CancelModal, w, cx)),
                        )
                        .child(
                            f_btn(
                                "modal-confirm",
                                confirm_lbl,
                                BtnVariant::Danger,
                                BtnSize::Sm,
                                t,
                            )
                            .on_click(move |_, w, cx| on_confirm(confirm_act.clone(), w, cx)),
                        ),
                )
                .with_animation(
                    gpui::ElementId::Name(format!("modal-in-{modal:?}").into()),
                    Animation::new(dur_ms(200, reduced_motion)).with_easing(ease_out_quint()),
                    |el, d| el.opacity(d).mt(px(8. * (1.0 - d))),
                ),
        )
        .with_animation(
            gpui::ElementId::Name(format!("modal-bd-in-{modal:?}").into()),
            Animation::new(dur_ms(160, reduced_motion)).with_easing(ease_out_quint()),
            |el, d| el.opacity(d),
        )
        .into_any_element()
}

pub(super) fn render_toast(
    state: &AppState,
    toast_closing: Option<&ToastMessage>,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut Window, &mut gpui::App) + 'static + Clone),
) -> Option<AnyElement> {
    let toast_is_closing = state.toast.is_none() && toast_closing.is_some();
    let toast = state.toast.as_ref().or(toast_closing)?;
    let on_dis = on_action.clone();
    let red_bg = rgb_a(0xef4444, 0.14);
    let close_bg = rgb_a(t.text >> 8, 0.06);
    Some(
        div()
            .absolute()
            .right(px(20.))
            .bottom(px(20.))
            .w(px(336.))
            .rounded(px(14.))
            .overflow_hidden()
            .bg(rgb_a(t.card >> 8, 0.94))
            .border_1()
            .border_color(c(t.stroke_strong))
            .flex()
            .flex_col()
            .child(
                div()
                    .p(px(13.))
                    .flex()
                    .items_start()
                    .gap(px(11.))
                    .child(
                        div()
                            .size(px(32.))
                            .flex_none()
                            .rounded(px(9.))
                            .bg(red_bg)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(svg_icon(
                                r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" width="64" height="64" fill="none"><path d="M10 3a4.5 4.5 0 0 0-4.5 4.5v2.9L4 12.8v.7h12v-.7l-1.5-2.4V7.5A4.5 4.5 0 0 0 10 3Z" stroke="#f87171" stroke-width="1.5" stroke-linejoin="round"/><path d="M8.3 15.2a1.8 1.8 0 0 0 3.4 0" stroke="#f87171" stroke-width="1.5" stroke-linecap="round"/></svg>"##.to_string(),
                                16.0,
                                16.0,
                            )),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(c(t.text))
                                    .child(toast.title.clone()),
                            )
                            .child(
                                div()
                                    .text_size(px(11.5))
                                    .text_color(c(t.text_2))
                                    .child(toast.body.clone()),
                            ),
                    )
                    .child(
                        div()
                            .id("toast-close")
                            .size(px(24.))
                            .flex_none()
                            .rounded_full()
                            .bg(close_bg)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(11.))
                            .text_color(c(t.text_2))
                            .cursor_pointer()
                            .hover(move |s| s.bg(rgb_a(t.text >> 8, 0.14)).text_color(c(t.text)))
                            .on_click(move |_, w, cx| on_dis(Action::DismissToast, w, cx))
                            .child("×"),
                    ),
            )
            .child(div().h(px(2.)).w_full().bg(rgb_a(0xf87171, 0.72)))
            .with_animation(
                gpui::ElementId::Name(
                    if toast_is_closing {
                        "toast-out"
                    } else {
                        "toast-in"
                    }
                    .into(),
                ),
                Animation::new(dur_ms(
                    if toast_is_closing { 190 } else { 260 },
                    state.reduced_motion,
                ))
                .with_easing(ease_out_quint()),
                move |el, d| {
                    let p = if toast_is_closing { d } else { 1.0 - d };
                    el.opacity(1.0 - p).right(px(20. - 18. * p))
                },
            )
            .into_any_element(),
    )
}
