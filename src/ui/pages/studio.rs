use crate::{
    design::{ShellTokens, c, dur_ms, hsv_to_rgb, popup_theme, rgb_a, rgb_to_hsv},
    domain::{HotPosition, ReadoutId, SkinFilter, SkinId, StudioTab, ThemeFilter, ThemeId},
    state::{Action, AppState, CustomColorSlot},
    surfaces::{
        popup::{PopupOpts, render_popup},
        readout::render_readout,
    },
    ui::components::{
        BtnSize, BtnVariant, f_btn, f_card, page_title, seg_btn, seg_group, step_slider,
        toggle_switch, zebra_well_bold, zebra_well_stage,
    },
    ui::drag_flip::{DragFlipController, drag_event_layer, flip_container},
};
use gpui::{
    Animation, AnimationExt, AnyElement, FontWeight, ScrollHandle, div, ease_out_quint, prelude::*,
    px, rgb,
};

pub fn studio_stage_scale(state: &AppState) -> f32 {
    let active_ids = state.active_providers();
    let total_pages = active_ids.len().div_ceil(4).max(1);
    let page_count_max = active_ids.len().min(4).max(1);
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

pub fn render_studio(
    state: &AppState,
    t: ShellTokens,
    drag: &DragFlipController,
    scroll_handle: &ScrollHandle,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
    on_drop_commit: impl Fn(&mut gpui::Window, &mut gpui::App) + 'static + Clone,
) -> AnyElement {
    let th = state.active_theme();
    let on_restore = on_action.clone();
    let on_reset_scale = on_action.clone();
    let on_scale = on_action.clone();
    let on_float = on_action.clone();
    let on_notch = on_action.clone();

    let header = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .child(page_title("Studio", t))
        .child(
            f_btn(
                "st-restore",
                "Restore defaults",
                BtnVariant::Default,
                BtnSize::Sm,
                t,
            )
            .on_click(move |_, w, cx| on_restore(Action::RestoreStudioDefaults, w, cx)),
        );

    // Top Live Stage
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

    let stage_card = f_card(t)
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
                            f_btn(
                                "st-open-pop",
                                "",
                                BtnVariant::Accent,
                                BtnSize::Sm,
                                t,
                            )
                            .h(px(28.))
                            .px(px(12.))
                            .rounded_full()
                            .gap(px(6.))
                            .on_click(move |_, w, cx| on_float(Action::TogglePopup, w, cx))
                            .child(crate::ui::components::svg_icon(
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
                            f_btn(
                                "st-prev-notch",
                                "",
                                BtnVariant::Default,
                                BtnSize::Sm,
                                t,
                            )
                            .h(px(28.))
                            .px(px(12.))
                            .rounded_full()
                            .gap(px(6.))
                            .on_click(move |_, w, cx| on_notch(Action::TestNotch, w, cx))
                            .child(crate::ui::components::svg_icon(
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
        );

    // Bottom Tabbed Dock
    let mut tabs = div()
        .flex()
        .items_center()
        .gap(px(2.))
        .p(px(3.))
        .rounded(px(7.))
        .bg(c(t.card_solid))
        .border_1()
        .border_color(c(t.stroke));
    for tab in StudioTab::ALL {
        let active = state.studio_tab == tab;
        let cb = on_action.clone();
        tabs = tabs.child(
            div()
                .id(gpui::ElementId::Name(
                    format!("st-tab-{}", tab.label()).into(),
                ))
                .px(px(12.))
                .py(px(6.))
                .rounded(px(7.))
                .text_size(px(12.5))
                .cursor_pointer()
                .when(active, |d| {
                    d.bg(rgb_a(t.text >> 8, 0.09))
                        .text_color(c(t.text))
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .when(!active, |d| {
                    d.text_color(c(t.text_2))
                        .hover(move |s| s.text_color(c(t.text)))
                })
                .on_click(move |_, w, cx| cb(Action::SetStudioTab(tab), w, cx))
                .child(tab.label()),
        );
    }

    let dock_right: AnyElement = match state.studio_tab {
        StudioTab::Themes => {
            let mut fseg = seg_group(t);
            for tf in ThemeFilter::ALL {
                let cb = on_action.clone();
                fseg = fseg.child(
                    seg_btn(
                        gpui::ElementId::Name(format!("st-tf-{}", tf.label()).into()),
                        tf.label(),
                        state.theme_filter == tf,
                        t,
                    )
                    .on_click(move |_, w, cx| cb(Action::SetThemeFilter(tf), w, cx)),
                );
            }
            let on_cust = on_action.clone();
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(fseg)
                .child(
                    f_btn(
                        "st-cust-btn",
                        "Custom",
                        if state.custom_open {
                            BtnVariant::Accent
                        } else {
                            BtnVariant::Default
                        },
                        BtnSize::Sm,
                        t,
                    )
                    .on_click(move |_, w, cx| on_cust(Action::ToggleCustomThemePanel, w, cx)),
                )
                .into_any_element()
        }
        StudioTab::Skins => {
            let mut fseg = seg_group(t);
            for sf in SkinFilter::ALL {
                let cb = on_action.clone();
                fseg = fseg.child(
                    seg_btn(
                        gpui::ElementId::Name(format!("skf-{}", sf.label()).into()),
                        sf.label(),
                        state.skin_filter == sf,
                        t,
                    )
                    .on_click(move |_, w, cx| cb(Action::SetSkinFilter(sf), w, cx)),
                );
            }
            fseg.into_any_element()
        }
        StudioTab::Taskbar => {
            let on_tb0 = on_action.clone();
            let on_tb1 = on_action.clone();
            seg_group(t)
                .child(
                    seg_btn("st-tb-left", "Bottom-left", !state.tray_only, t)
                        .on_click(move |_, w, cx| on_tb0(Action::SetTrayOnly(false), w, cx)),
                )
                .child(
                    seg_btn("st-tb-tray", "System tray", state.tray_only, t)
                        .on_click(move |_, w, cx| on_tb1(Action::SetTrayOnly(true), w, cx)),
                )
                .into_any_element()
        }
        StudioTab::Layout => {
            let on_hot = on_action.clone();
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(c(t.text_2))
                        .child("Hot corner"),
                )
                .child(
                    toggle_switch("st-hot-sw", state.hot_enabled, state.reduced_motion, t)
                        .on_click(move |_, w, cx| on_hot(Action::ToggleHotCorner, w, cx)),
                )
                .into_any_element()
        }
    };

    let dock_body = match state.studio_tab {
        StudioTab::Themes => render_themes_dock(state, t, on_action),
        StudioTab::Skins => render_skins_dock(state, t, on_action),
        StudioTab::Taskbar => render_taskbar_dock(state, t, on_action),
        StudioTab::Layout => render_layout_dock(state, t, on_action),
    };

    let dock_card = f_card(t)
        .p_0()
        .gap_0()
        .overflow_hidden()
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .px(px(14.))
                .py(px(10.))
                .rounded_t(px(11.))
                .bg(rgb_a(t.text >> 8, 0.025))
                .border_b_1()
                .border_color(c(t.stroke))
                .child(tabs)
                .child(dock_right),
        )
        .child(
            div()
                .w_full()
                .p(px(14.))
                .when(!state.custom_open, |d| d.h(px(336.)).overflow_hidden())
                .flex()
                .flex_col()
                .child(dock_body)
                .with_animation(
                    gpui::ElementId::Name(format!("studio-tab-{:?}", state.studio_tab).into()),
                    Animation::new(dur_ms(180, state.reduced_motion))
                        .with_easing(ease_out_quint()),
                    |el, d| el.opacity(0.2 + 0.8 * d).mt(px(6. * (1.0 - d))),
                ),
        );

    let page_div = div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(header)
        .child(stage_card)
        .child(dock_card);
    let on_start = |_: &mut gpui::Window, _: &mut gpui::App| {};
    let on_reorder = {
        let cb = on_action.clone();
        move |from: usize, to: usize, w: &mut gpui::Window, cx: &mut gpui::App| {
            cb(
                Action::ReorderProvider {
                    from: crate::domain::ProviderId(from),
                    to: crate::domain::ProviderId(to),
                },
                w,
                cx,
            );
        }
    };
    let on_cancel = {
        let cb = on_action.clone();
        move |orig: Vec<usize>, w: &mut gpui::Window, cx: &mut gpui::App| {
            let order: Vec<crate::domain::ProviderId> =
                orig.into_iter().map(crate::domain::ProviderId).collect();
            cb(Action::RestoreProviderOrder(order), w, cx);
        }
    };
    drag_event_layer(
        drag.clone(),
        on_start,
        on_reorder,
        on_drop_commit,
        on_cancel,
        page_div,
    )
    .into_any_element()
}

fn render_themes_dock(
    state: &AppState,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let themes: Vec<ThemeId> = ThemeId::CURATED
        .into_iter()
        .filter(|&tid| {
            let pt = popup_theme(tid, state.custom_theme);
            match state.theme_filter {
                ThemeFilter::All => true,
                ThemeFilter::Dark => !pt.is_light(),
                ThemeFilter::Light => pt.is_light(),
            }
        })
        .collect();

    let mut strip = div()
        .id("st-themes-strip")
        .flex_1()
        .min_h_0()
        .flex()
        .gap(px(12.))
        .overflow_x_scroll()
        .pb(px(4.));
    for tid in themes {
        let active = state.theme_id == tid;
        let cb = on_action.clone();

        strip = strip.child(
            div()
                .id(gpui::ElementId::Name(format!("th-{}", tid.name()).into()))
                .w(px(286.))
                .h_full()
                .min_h(px(240.))
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(10.))
                .p(px(12.))
                .rounded(px(12.))
                .bg(c(t.card))
                .border_1()
                .border_color(c(if active { t.accent } else { t.stroke }))
                .shadow(crate::design::card_shadows(t))
                .cursor_pointer()
                .hover(move |s| {
                    s.border_color(c(if active { t.accent } else { t.stroke_strong }))
                })
                .on_click(move |_, w, cx| cb(Action::SetTheme(tid), w, cx))
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child(tid.name()),
                )
                .child(
                    zebra_well_bold(t)
                        .flex_1()
                        .min_h(px(176.))
                        .p(px(10.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .overflow_hidden()
                        .child(render_popup(
                            state,
                            PopupOpts {
                                skin: SkinId::Inline,
                                live: false,
                                interactive: false,
                                fillets: None,
                                external_fillets: false,
                                scaled: true,
                                id_prefix: "th-prev",
                                max_width: Some(252.),
                                fill_window: false,
                                scale_override: Some(0.84),
                                theme_override: Some(tid),
                                page_override: Some(0),
                                drag: None,
                            },
                            on_action.clone(),
                        )),
                ),
        );
    }

    let mut wrap = div().flex_1().min_h_0().flex().flex_col().gap(px(12.)).child(strip);
    if state.custom_open {
        wrap = wrap.child(render_custom_colors(state, t, on_action));
    }
    wrap.into_any_element()
}

fn render_custom_colors(
    state: &AppState,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let ct = state.custom_theme;
    let active_slot = state.custom_slot;
    let slots = [
        (CustomColorSlot::Bg, "Background", ct.bg),
        (CustomColorSlot::Card, "Card", ct.card),
        (CustomColorSlot::Accent, "Accent", ct.accent),
        (CustomColorSlot::Text, "Text", ct.text),
        (CustomColorSlot::Alert, "Alert", ct.alert),
    ];
    let mut bar = div().flex().flex_wrap().gap(px(8.));
    for (slot, lbl, hex) in slots {
        let sel = active_slot == slot;
        let cb = on_action.clone();
        bar = bar.child(
            div()
                .id(gpui::ElementId::Name(format!("cslot-{lbl}").into()))
                .flex_1()
                .min_w(px(130.))
                .flex()
                .items_center()
                .justify_between()
                .px(px(10.))
                .py(px(7.))
                .rounded(px(8.))
                .bg(c(t.card_solid))
                .border_1()
                .border_color(c(if sel { t.accent } else { t.stroke }))
                .cursor_pointer()
                .on_click(move |_, w, cx| cb(Action::SetCustomSlot(slot), w, cx))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(11.5))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(c(t.text))
                                .child(lbl),
                        )
                        .child(
                            div()
                                .text_size(px(10.))
                                .text_color(c(t.text_3))
                                .child(format!("#{hex:06X}")),
                        ),
                )
                .child(
                    div()
                        .size(px(22.))
                        .rounded(px(6.))
                        .bg(rgb(hex))
                        .border_1()
                        .border_color(c(t.stroke_strong)),
                ),
        );
    }

    let active_hex = match active_slot {
        CustomColorSlot::Bg => ct.bg,
        CustomColorSlot::Card => ct.card,
        CustomColorSlot::Accent => ct.accent,
        CustomColorSlot::Text => ct.text,
        CustomColorSlot::Alert => ct.alert,
    };
    let (h, s, v) = rgb_to_hsv(active_hex);
    let on_h = on_action.clone();
    let on_s = on_action.clone();
    let on_v = on_action.clone();
    let hsv_row = |lbl: &'static str, val_text: String, slider_el: gpui::Div| {
        div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(
                div()
                    .w(px(68.))
                    .text_size(px(11.5))
                    .text_color(c(t.text_2))
                    .child(lbl),
            )
            .child(div().flex_1().child(slider_el))
            .child(
                div()
                    .w(px(38.))
                    .text_size(px(11.))
                    .text_color(c(t.text_3))
                    .child(val_text),
            )
    };
    div()
        .p(px(12.))
        .rounded(px(10.))
        .bg(rgb_a(t.text >> 8, 0.03))
        .border_1()
        .border_color(c(t.stroke))
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(bar)
        .child(hsv_row(
            "Hue",
            format!("{}°", h.round() as u16),
            step_slider("hsv-h", 0, 360, h.round() as u16, 36, t, move |nh, w, cx| {
                on_h(
                    Action::SetCustomColor {
                        slot: active_slot,
                        hex: hsv_to_rgb(nh as f32, s, v),
                    },
                    w,
                    cx,
                )
            }),
        ))
        .child(hsv_row(
            "Saturation",
            format!("{}%", (s * 100.0).round() as u16),
            step_slider(
                "hsv-s",
                0,
                100,
                (s * 100.0).round() as u16,
                20,
                t,
                move |ns, w, cx| {
                    on_s(
                        Action::SetCustomColor {
                            slot: active_slot,
                            hex: hsv_to_rgb(h, ns as f32 / 100.0, v),
                        },
                        w,
                        cx,
                    )
                },
            ),
        ))
        .child(hsv_row(
            "Brightness",
            format!("{}%", (v * 100.0).round() as u16),
            step_slider(
                "hsv-v",
                0,
                100,
                (v * 100.0).round() as u16,
                20,
                t,
                move |nv, w, cx| {
                    on_v(
                        Action::SetCustomColor {
                            slot: active_slot,
                            hex: hsv_to_rgb(h, s, nv as f32 / 100.0),
                        },
                        w,
                        cx,
                    )
                },
            ),
        ))
        .with_animation(
            "st-custom-in",
            Animation::new(dur_ms(220, state.reduced_motion)).with_easing(ease_out_quint()),
            |el, d| el.opacity(d).mt(px(-6. * (1.0 - d))),
        )
        .into_any_element()
}

fn render_skins_dock(
    state: &AppState,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let skins: Vec<SkinId> = SkinId::ALL
        .into_iter()
        .filter(|&s| state.skin_filter == SkinFilter::All || s.category() == state.skin_filter)
        .collect();

    let mut strip = div()
        .id("st-skins-strip")
        .flex_1()
        .min_h_0()
        .flex()
        .gap(px(14.))
        .overflow_x_scroll()
        .pb(px(4.));
    for sk in skins {
        let active = state.skin == sk;
        let cb = on_action.clone();
        strip = strip.child(
            div()
                .id(gpui::ElementId::Name(format!("sk-{}", sk.name()).into()))
                .w(px(330.))
                .h_full()
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(10.))
                .p(px(12.))
                .rounded(px(12.))
                .bg(c(t.card))
                .border_1()
                .border_color(c(if active { t.accent } else { t.stroke }))
                .shadow(crate::design::card_shadows(t))
                .cursor_pointer()
                .hover(move |s| {
                    s.border_color(c(if active { t.accent } else { t.stroke_strong }))
                })
                .on_click(move |_, w, cx| cb(Action::SetSkin(sk), w, cx))
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child(sk.name()),
                )
                .child(
                    zebra_well_bold(t)
                        .flex_1()
                        .min_h_0()
                        .p(px(12.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .overflow_hidden()
                        .child(render_popup(
                            state,
                            PopupOpts {
                                skin: sk,
                                live: false,
                                interactive: false,
                                fillets: None,
                                external_fillets: false,
                                scaled: true,
                                id_prefix: "sk-prev",
                                max_width: None,
                                fill_window: false,
                                scale_override: Some(0.80),
                                theme_override: None,
                                page_override: None,
                                drag: None,
                            },
                            on_action.clone(),
                        )),
                ),
        );
    }
    strip.into_any_element()
}

fn render_taskbar_dock(
    state: &AppState,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let th = state.active_theme();
    let mut strip = div()
        .id("st-taskbar-strip")
        .flex_1()
        .min_h_0()
        .flex()
        .gap(px(12.))
        .overflow_x_scroll()
        .pb(px(4.));
    for rd in ReadoutId::ALL {
        let active = state.readout == rd;
        let cb = on_action.clone();
        strip = strip.child(
            div()
                .id(gpui::ElementId::Name(format!("rd-{}", rd.name()).into()))
                .w(px(276.))
                .h_full()
                .flex_none()
                .flex()
                .flex_col()
                .gap(px(10.))
                .p(px(12.))
                .rounded(px(12.))
                .bg(c(t.card))
                .border_1()
                .border_color(c(if active { t.accent } else { t.stroke }))
                .shadow(crate::design::card_shadows(t))
                .cursor_pointer()
                .hover(move |s| {
                    s.border_color(c(if active { t.accent } else { t.stroke_strong }))
                })
                .on_click(move |_, w, cx| cb(Action::SetReadout(rd), w, cx))
                .child(
                    div()
                        .text_size(px(12.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child(rd.name()),
                )
                .child(
                    zebra_well_bold(t)
                        .flex_1()
                        .min_h_0()
                        .p(px(12.))
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(
                                    div()
                                        .px(px(14.))
                                        .py(px(10.))
                                        .rounded(px(10.))
                                        .bg(rgb(th.bg))
                                        .border_1()
                                        .border_color(c(t.stroke_strong))
                                        .child(render_readout(state, rd, true)),
                                ),
                        )
                        .child(
                            div()
                                .w_full()
                                .px(px(10.))
                                .py(px(6.))
                                .rounded(px(6.))
                                .bg(rgb_a(t.card_solid >> 8, 0.92))
                                .border_1()
                                .border_color(c(t.stroke))
                                .flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.))
                                        .child(
                                            div()
                                                .px(px(6.))
                                                .py(px(2.))
                                                .rounded(px(4.))
                                                .bg(rgb(th.bg))
                                                .child(render_readout(state, rd, true)),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(px(9.5))
                                        .text_color(c(t.text_3))
                                        .child("3:42 PM"),
                                ),
                        ),
                ),
        );
    }
    strip.into_any_element()
}

fn render_layout_dock(
    state: &AppState,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let on_u0 = on_action.clone();
    let on_u1 = on_action.clone();
    let on_c0 = on_action.clone();
    let on_c1 = on_action.clone();
    let on_cred = on_action.clone();
    let on_rm = on_action.clone();

    let mut delay_seg = seg_group(t);
    for ms in [200u32, 350, 600] {
        let cb = on_action.clone();
        delay_seg = delay_seg.child(
            seg_btn(
                gpui::ElementId::Name(format!("st-delay-{ms}").into()),
                format!("{ms} ms"),
                state.delay_ms == ms,
                t,
            )
            .on_click(move |_, w, cx| cb(Action::SetHotDelay(ms), w, cx)),
        );
    }

    let row = |lbl: &'static str, ctrl: AnyElement, border_top: bool| {
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .px(px(16.))
            .when(border_top, |d| d.border_t_1().border_color(c(t.stroke)))
            .child(
                div()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c(t.text_2))
                    .child(lbl),
            )
            .child(ctrl)
    };

    div()
        .flex_1()
        .min_h_0()
        .h_full()
        .flex()
        .gap(px(14.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .child(interactive_monitor(
                    state.hot_enabled,
                    state.hot_position,
                    t,
                    on_action,
                )),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .rounded(px(10.))
                .bg(c(t.card_solid))
                .border_1()
                .border_color(c(t.stroke))
                .overflow_hidden()
                .flex()
                .flex_col()
                .child(row(
                    "Quota display",
                    seg_group(t)
                        .child(
                            seg_btn("st-u-0", "Remaining", !state.show_used, t)
                                .on_click(move |_, w, cx| on_u0(Action::SetShowUsed(false), w, cx)),
                        )
                        .child(
                            seg_btn("st-u-1", "Used", state.show_used, t)
                                .on_click(move |_, w, cx| on_u1(Action::SetShowUsed(true), w, cx)),
                        )
                        .into_any_element(),
                    false,
                ))
                .child(row(
                    "Reset time",
                    seg_group(t)
                        .child(
                            seg_btn("st-c-0", "Countdown", !state.show_clock, t).on_click(
                                move |_, w, cx| on_c0(Action::SetShowClock(false), w, cx),
                            ),
                        )
                        .child(
                            seg_btn("st-c-1", "Clock", state.show_clock, t)
                                .on_click(move |_, w, cx| on_c1(Action::SetShowClock(true), w, cx)),
                        )
                        .into_any_element(),
                    true,
                ))
                .child(row("Trigger delay", delay_seg.into_any_element(), true))
                .child(row(
                    "Resets & credits",
                    toggle_switch("st-cred", state.show_credits, state.reduced_motion, t)
                        .on_click(move |_, w, cx| on_cred(Action::ToggleCredits, w, cx))
                        .into_any_element(),
                    true,
                ))
                .child(row(
                    "Reduced motion",
                    toggle_switch("st-rm", state.reduced_motion, state.reduced_motion, t)
                        .on_click(move |_, w, cx| on_rm(Action::ToggleReducedMotion, w, cx))
                        .into_any_element(),
                    true,
                )),
        )
        .into_any_element()
}

fn interactive_monitor(
    enabled: bool,
    selected: HotPosition,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let mut mon = div()
        .relative()
        .size_full()
        .rounded(px(10.))
        .bg(c(t.mica))
        .border_1()
        .border_color(c(t.stroke_strong))
        .overflow_hidden()
        .when(!enabled, |d| d.opacity(0.42));

    for pos in HotPosition::ALL {
        let active = selected == pos;
        let cb = on_action.clone();
        let z = div()
            .id(gpui::ElementId::Name(
                format!("mon-zone-{}", pos.short()).into(),
            ))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(10.))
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
            })
            .when(!active, |d| {
                d.bg(c(t.layer))
                    .text_color(c(t.text_3))
                    .border_color(c(t.stroke_strong))
                    .hover(move |s| s.border_color(c(t.accent)).text_color(c(t.text)))
            })
            .on_click(move |_, w, cx| cb(Action::SetHotPosition(pos), w, cx))
            .child(pos.short());

        let z_el = match pos {
            HotPosition::TopLeft => z
                .absolute()
                .top_0()
                .left_0()
                .w(px(58.))
                .h(px(34.))
                .border_t_0()
                .border_l_0()
                .rounded_tl(px(9.))
                .rounded_br(px(10.))
                .into_any_element(),
            HotPosition::TopCenter => div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(z.w(px(90.)).h(px(28.)).border_t_0().rounded_b(px(10.)))
                .into_any_element(),
            HotPosition::TopRight => z
                .absolute()
                .top_0()
                .right_0()
                .w(px(58.))
                .h(px(34.))
                .border_t_0()
                .border_r_0()
                .rounded_tr(px(9.))
                .rounded_bl(px(10.))
                .into_any_element(),
            HotPosition::MiddleLeft => div()
                .absolute()
                .top_0()
                .bottom_0()
                .left_0()
                .flex()
                .items_center()
                .child(z.w(px(30.)).h(px(68.)).border_l_0().rounded_r(px(10.)))
                .into_any_element(),
            HotPosition::MiddleRight => div()
                .absolute()
                .top_0()
                .bottom_0()
                .right_0()
                .flex()
                .items_center()
                .child(z.w(px(30.)).h(px(68.)).border_r_0().rounded_l(px(10.)))
                .into_any_element(),
            HotPosition::BottomLeft => z
                .absolute()
                .bottom_0()
                .left_0()
                .w(px(58.))
                .h(px(34.))
                .border_l_0()
                .border_b_0()
                .rounded_bl(px(9.))
                .rounded_tr(px(10.))
                .into_any_element(),
            HotPosition::BottomCenter => div()
                .absolute()
                .bottom_0()
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(z.w(px(90.)).h(px(28.)).border_b_0().rounded_t(px(10.)))
                .into_any_element(),
            HotPosition::BottomRight => z
                .absolute()
                .bottom_0()
                .right_0()
                .w(px(58.))
                .h(px(34.))
                .border_r_0()
                .border_b_0()
                .rounded_br(px(9.))
                .rounded_tl(px(10.))
                .into_any_element(),
        };
        mon = mon.child(z_el);
    }

    mon.into_any_element()
}
