use crate::{
    design::{ShellTokens, c, dur_ms},
    domain::{HotPosition, Page, ProviderId, SkinId, StudioTab, format_display_summary},
    state::{Action, AppState},
    surfaces::{
        popup::{PopupOpts, render_popup},
        readout::render_readout,
    },
    ui::components::{BtnSize, BtnVariant, f_btn, f_card, zebra_well},
};
use gpui::{
    Animation, AnimationExt, AnyElement, FontWeight, div, ease_out_quint, prelude::*, px, rgb,
};

pub(super) fn render_bento_row(
    state: &AppState,
    ids: &[ProviderId],
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let on_float = on_action.clone();
    let on_to_skins = on_action.clone();
    let on_to_tb = on_action.clone();
    let on_test_hot = on_action.clone();
    let on_to_layout = on_action.clone();

    let total_pages = ids.len().div_ceil(4).max(1);
    let page_count_max = ids.len().clamp(1, 4);
    let rows_on_page = if state.skin.stacked() || page_count_max == 1 || state.skin == SkinId::CompactRows {
        page_count_max
    } else {
        page_count_max.div_ceil(2)
    };
    let est_h = 64.0 + rows_on_page as f32 * 96.0 + if total_pages > 1 { 26.0 } else { 0.0 };
    let fit_scale = (304.0 / est_h).clamp(0.45, 1.0);

    let popup_card = f_card(t)
        .id("ov-bento-popup")
        .flex_1()
        .h_full()
        .min_w_0()
        .gap(px(12.))
        .p(px(16.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child(format!("Popup Card · {}", state.skin.name())),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            f_btn("ov-float-btn", "Float", BtnVariant::Default, BtnSize::Sm, t)
                                .on_click(move |_, w, cx| on_float(Action::TogglePopup, w, cx)),
                        )
                        .child(ov_arrow_btn("ov-to-skins", t, move |w, cx| {
                            on_to_skins(Action::SetStudioTab(StudioTab::Skins), w, cx);
                            on_to_skins(Action::Navigate(Page::Studio), w, cx);
                        })),
                ),
        )
        .child(
            zebra_well(t)
                .flex_1()
                .min_h_0()
                .h_full()
                .overflow_hidden()
                .p(px(14.))
                .flex()
                .items_center()
                .justify_center()
                .child(render_popup(
                    state,
                    PopupOpts {
                        skin: state.skin,
                        live: true,
                        interactive: true,
                        fillets: None,
                        external_fillets: false,
                        scaled: true,
                        id_prefix: "ov-prev",
                        max_width: Some(300.),
                        fill_window: false,
                        scale_override: Some(fit_scale.clamp(0.55, 1.0)),
                        theme_override: None,
                        page_override: None,
                        drag: None,
                    },
                    on_action.clone(),
                )),
        );

    let readout_card = f_card(t)
        .id("ov-bento-readout")
        .flex_1()
        .min_h_0()
        .gap(px(10.))
        .p(px(16.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child(format!("Taskbar Readout · {}", state.readout.name())),
                )
                .child(ov_arrow_btn("ov-to-tb", t, move |w, cx| {
                    on_to_tb(Action::SetStudioTab(StudioTab::Taskbar), w, cx);
                    on_to_tb(Action::Navigate(Page::Studio), w, cx);
                })),
        )
        .child(
            zebra_well(t)
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .px(px(14.))
                        .py(px(9.))
                        .rounded(px(10.))
                        .bg(c(t.card_solid))
                        .border_1()
                        .border_color(c(t.stroke_strong))
                        .child(render_readout(state, state.readout, true)),
                ),
        )
        .child(
            div()
                .flex()
                .justify_between()
                .text_size(px(11.))
                .text_color(c(t.text_3))
                .child(format_display_summary(&state.taskbar_displays))
                .child(if state.hover_open {
                    "Hover to open"
                } else {
                    "Click to open"
                }),
        );

    let hot_card = f_card(t)
        .id("ov-bento-hotcorner")
        .flex_1()
        .min_h_0()
        .gap(px(10.))
        .p(px(16.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child(format!("Hot Corner · {}", state.hot_position.label())),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            f_btn("ov-test-hot", "Test", BtnVariant::Default, BtnSize::Sm, t)
                                .on_click(move |_, w, cx| on_test_hot(Action::TestNotch, w, cx)),
                        )
                        .child(ov_arrow_btn("ov-to-layout", t, move |w, cx| {
                            on_to_layout(Action::SetStudioTab(StudioTab::Layout), w, cx);
                            on_to_layout(Action::Navigate(Page::Studio), w, cx);
                        })),
                ),
        )
        .child(
            zebra_well(t)
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .flex()
                .items_center()
                .justify_center()
                .child(mini_monitor_preview(
                    state.hot_enabled,
                    state.hot_position,
                    state.reduced_motion,
                    t,
                )),
        )
        .child(
            div()
                .flex()
                .justify_between()
                .text_size(px(11.))
                .text_color(c(t.text_3))
                .child(if state.hot_enabled {
                    format!("Dwell {} ms", state.delay_ms)
                } else {
                    "Off".to_string()
                })
                .child(format_display_summary(&state.hot_displays)),
        );

    let bento = div()
        .flex()
        .gap(px(14.))
        .w_full()
        .h(px(412.))
        .flex_none()
        .child(popup_card)
        .child(
            div()
                .flex_1()
                .h_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(14.))
                .child(readout_card)
                .child(hot_card),
        );

    bento
        .with_animation(
            "ov-bento-in",
            Animation::new(dur_ms(260, state.reduced_motion)).with_easing(ease_out_quint()),
            |el, d| {
                let p = ((d - 0.12) / 0.88).clamp(0.0, 1.0);
                el.opacity(0.15 + 0.85 * p).mt(px(8. * (1.0 - p)))
            },
        )
        .into_any_element()
}

fn ov_arrow_btn(
    id: &'static str,
    t: ShellTokens,
    on_click: impl Fn(&mut gpui::Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .size(px(26.))
        .flex_none()
        .rounded(px(7.))
        .bg(c(t.card))
        .border_1()
        .border_color(c(t.stroke_strong))
        .flex()
        .items_center()
        .justify_center()
        .text_size(px(14.))
        .text_color(c(t.text_2))
        .cursor_pointer()
        .hover(move |s| s.bg(c(t.card_hover)).text_color(c(t.text)))
        .on_click(move |_, w, cx| on_click(w, cx))
        .child("›")
}

fn mini_monitor_preview(
    enabled: bool,
    pos: HotPosition,
    reduced_motion: bool,
    t: ShellTokens,
) -> AnyElement {
    let screen_bg = if t.is_light() {
        c(t.mica)
    } else {
        rgb(0x09090b)
    };
    let mut mon = div()
        .relative()
        .overflow_hidden()
        .w(px(148.))
        .h(px(86.))
        .rounded(px(8.))
        .border_1()
        .border_color(c(t.stroke_strong))
        .bg(screen_bg);
    if !enabled {
        return mon
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(10.5))
            .text_color(c(t.text_3))
            .child("Off")
            .into_any_element();
    }
    let notch = div().absolute().bg(c(t.accent));
    let notch = match pos {
        HotPosition::TopLeft => notch.top_0().left_0().w(px(24.)).h(px(14.)).rounded_br(px(6.)),
        HotPosition::TopCenter => notch
            .top_0()
            .left(px(55.))
            .w(px(38.))
            .h(px(11.))
            .rounded_b(px(5.)),
        HotPosition::TopRight => notch
            .top_0()
            .right_0()
            .w(px(24.))
            .h(px(14.))
            .rounded_bl(px(6.)),
        HotPosition::MiddleLeft => notch
            .left_0()
            .top(px(28.))
            .w(px(11.))
            .h(px(30.))
            .rounded_r(px(5.)),
        HotPosition::MiddleRight => notch
            .right_0()
            .top(px(28.))
            .w(px(11.))
            .h(px(30.))
            .rounded_l(px(5.)),
        HotPosition::BottomLeft => notch
            .bottom_0()
            .left_0()
            .w(px(24.))
            .h(px(14.))
            .rounded_tr(px(6.)),
        HotPosition::BottomCenter => notch
            .bottom_0()
            .left(px(55.))
            .w(px(38.))
            .h(px(11.))
            .rounded_t(px(5.)),
        HotPosition::BottomRight => notch
            .bottom_0()
            .right_0()
            .w(px(24.))
            .h(px(14.))
            .rounded_tl(px(6.)),
    };
    mon = mon.child(notch.with_animation(
        gpui::ElementId::Name(format!("ov-notch-{pos:?}").into()),
        Animation::new(dur_ms(220, reduced_motion)).with_easing(ease_out_quint()),
        |el, d| el.opacity(0.25 + 0.75 * d),
    ));
    mon.into_any_element()
}
