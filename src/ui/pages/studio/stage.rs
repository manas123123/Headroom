use crate::{
    design::{ShellTokens, c, rgb_a},
    domain::SkinId,
    state::{Action, AppState},
    surfaces::{
        popup::{PopupOpts, render_popup},
        readout::render_readout,
    },
    ui::{
        components::{BtnSize, BtnVariant, f_btn, f_card, step_slider, svg_icon, zebra_well_stage},
        drag_flip::{DragFlipController, flip_container},
    },
};
use gpui::{AnyElement, FontWeight, ScrollHandle, div, prelude::*, px, rgb};

pub fn studio_stage_scale(state: &AppState) -> f32 {
    let active_ids = state.active_providers();
    let total_pages = active_ids.len().div_ceil(4).max(1);
    let page_count_max = active_ids.len().clamp(1, 4);
    let rows_on_page =
        if state.skin.stacked() || page_count_max == 1 || state.skin == SkinId::CompactRows {
            page_count_max
        } else {
            page_count_max.div_ceil(2)
        };
    let est_h = 64.0 + rows_on_page as f32 * 96.0 + if total_pages > 1 { 26.0 } else { 0.0 };
    let fit_scale = (276.0 / est_h).clamp(0.45, 1.0);
    (state.popup_scale as f32 * fit_scale / 100.0).clamp(0.52, 1.25)
}

pub(super) fn render_stage_card(
    state: &AppState,
    t: ShellTokens,
    drag: &DragFlipController,
    scroll_handle: &ScrollHandle,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let th = state.active_theme();
    let on_reset_scale = on_action.clone();
    let on_scale = on_action.clone();
    let on_float = on_action.clone();
    let on_notch = on_action.clone();

    let active_ids = state.active_providers();
    let total_pages = active_ids.len().div_ceil(4).max(1);
    let stage_scale = studio_stage_scale(state);

    let mut popups_row = div()
        .id("st-popups-row")
        .w_full()
        .flex_1()
        .min_h_0()
        .overflow_hidden()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(14.));
    if total_pages > 1 {
        for p_idx in 0..total_pages {
            popups_row = popups_row.child(render_popup(
                state,
                PopupOpts {
                    skin: state.skin,
                    live: true,
                    interactive: false,
                    fillets: None,
                    external_fillets: false,
                    scaled: true,
                    id_prefix: "st-live",
                    max_width: Some(292.),
                    fill_window: false,
                    scale_override: Some(stage_scale),
                    theme_override: None,
                    page_override: Some(p_idx),
                    drag: Some(drag.clone()),
                },
                on_action.clone(),
            ));
        }
    } else {
        let single_w = if active_ids.len() == 1 && !state.skin.stacked() {
            214.
        } else {
            310.
        };
        popups_row = popups_row.child(render_popup(
            state,
            PopupOpts {
                skin: state.skin,
                live: true,
                interactive: false,
                fillets: None,
                external_fillets: false,
                scaled: true,
                id_prefix: "st-live",
                max_width: Some(single_w),
                fill_window: false,
                scale_override: Some(stage_scale),
                theme_override: None,
                page_override: None,
                drag: Some(drag.clone()),
            },
            on_action.clone(),
        ));
    }

    let mock_taskbar = div()
        .w_full()
        .max_w(px(360.))
        .px(px(12.))
        .py(px(7.))
        .rounded(px(8.))
        .bg(rgb_a(t.card_solid >> 8, 0.96))
        .border_1()
        .border_color(c(t.stroke))
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .px(px(8.))
                        .py(px(3.))
                        .rounded(px(6.))
                        .bg(rgb(th.bg))
                        .child(render_readout(state, state.readout, false)),
                )
                .child(
                    div()
                        .size(px(12.))
                        .rounded(px(3.))
                        .bg(rgb_a(t.text >> 8, 0.14)),
                )
                .child(
                    div()
                        .size(px(12.))
                        .rounded(px(3.))
                        .bg(rgb_a(t.text >> 8, 0.14)),
                ),
        )
        .child(
            div()
                .text_size(px(10.5))
                .text_color(c(t.text_3))
                .child("3:42 PM"),
        );

    f_card(t)
        .p_0()
        .gap_0()
        .overflow_hidden()
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .px(px(14.))
                .py(px(10.))
                .bg(rgb_a(t.text >> 8, 0.025))
                .border_b_1()
                .border_color(c(t.stroke))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .px(px(12.))
                        .py(px(4.))
                        .rounded_full()
                        .bg(rgb_a(t.text >> 8, 0.05))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(c(t.text_2))
                                .child("Popup size"),
                        )
                        .child(div().w(px(120.)).child(step_slider(
                            "st-scale",
                            75,
                            125,
                            state.popup_scale,
                            11,
                            t,
                            move |v, w, cx| {
                                let snapped =
                                    (((v.clamp(75, 125) - 75 + 2) / 5) * 5 + 75).min(125);
                                on_scale(Action::SetPopupScale(snapped), w, cx);
                            },
                        )))
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c(t.text))
                                .child(format!("{}%", state.popup_scale)),
                        )
                        .when(state.popup_scale != 100, |d| {
                            d.child(
                                div()
                                    .id("st-scale-reset")
                                    .text_size(px(11.))
                                    .text_color(c(t.text_3))
                                    .cursor_pointer()
                                    .hover(move |s| s.text_color(c(t.text)))
                                    .on_click(move |_, w, cx| {
                                        on_reset_scale(Action::ResetPopupScale, w, cx)
                                    })
                                    .child("Reset"),
                            )
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            f_btn("st-open-pop", "", BtnVariant::Accent, BtnSize::Sm, t)
                                .h(px(28.))
                                .px(px(12.))
                                .rounded_full()
                                .gap(px(6.))
                                .on_click(move |_, w, cx| on_float(Action::TogglePopup, w, cx))
                                .child(svg_icon(
                                    format!(
                                        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" width="64" height="64" fill="none"><rect x="2" y="3" width="12" height="10" rx="2" stroke="#{hex:06x}" stroke-width="1.5"/><path d="M2 6.5h12" stroke="#{hex:06x}" stroke-width="1.4"/></svg>"##,
                                        hex = t.accent_text >> 8
                                    ),
                                    13.0,
                                    13.0,
                                ))
                                .child("Open popup"),
                        )
                        .child(
                            f_btn("st-prev-notch", "", BtnVariant::Default, BtnSize::Sm, t)
                                .h(px(28.))
                                .px(px(12.))
                                .rounded_full()
                                .gap(px(6.))
                                .on_click(move |_, w, cx| on_notch(Action::TestNotch, w, cx))
                                .child(svg_icon(
                                    format!(
                                        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" width="64" height="64" fill="none"><path d="M2.5 3.5h11M5 3.5v2.2a1.8 1.8 0 0 0 1.8 1.8h2.4A1.8 1.8 0 0 0 11 5.7V3.5" stroke="#{hex:06x}" stroke-width="1.45" stroke-linecap="round" stroke-linejoin="round"/><path d="M4.5 11.5h7" stroke="#{hex:06x}" stroke-width="1.4" stroke-linecap="round"/></svg>"##,
                                        hex = t.text_2 >> 8
                                    ),
                                    13.0,
                                    13.0,
                                ))
                                .child("Preview notch"),
                        ),
                ),
        )
        .child(
            zebra_well_stage(t)
                .rounded_none()
                .border_0()
                .h(px(370.))
                .overflow_hidden()
                .p(px(14.))
                .flex()
                .flex_col()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .child(flip_container(
                    drag.clone(),
                    scroll_handle.clone(),
                    state.reduced_motion,
                    popups_row,
                ))
                .child(mock_taskbar),
        )
        .into_any_element()
}
