use crate::{
    design::{ShellTokens, c, popup_theme, rgb_a},
    domain::{ReadoutId, SkinFilter, SkinId, StudioTab, ThemeId},
    state::{Action, AppState},
    surfaces::{
        popup::{PopupOpts, render_popup},
        readout::render_readout,
    },
    ui::components::{
        BadgeTone, BtnSize, BtnVariant, badge_sm, f_btn, f_card, page_title, seg_btn, seg_group,
        step_slider, toggle_switch, zebra_well,
    },
};
use gpui::{
    Animation, AnimationExt, AnyElement, FontWeight, div, ease_out_quint, prelude::*, px, rgb,
};

pub fn render_studio(
    state: &AppState,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let th = state.active_theme();
    let on_restore = on_action.clone();
    let on_reset_scale = on_action.clone();
    let on_cred = on_action.clone();
    let on_rm = on_action.clone();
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
                BtnSize::Md,
                t,
            )
            .on_click(move |_, w, cx| on_restore(Action::RestoreStudioDefaults, w, cx)),
        );

    let summary_line = |label: &'static str, val: &'static str| {
        div()
            .flex()
            .items_center()
            .gap(px(4.))
            .text_size(px(12.5))
            .child(div().text_color(c(t.text_2)).child(format!("{label}:")))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c(t.text))
                    .child(val),
            )
    };

    let mock_taskbar = div()
        .w_full()
        .max_w(px(360.))
        .px(px(12.))
        .py(px(8.))
        .rounded(px(8.))
        .bg(c(t.card_solid))
        .border_1()
        .border_color(c(t.stroke))
        .flex()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(7.))
                .child(
                    div()
                        .size(px(14.))
                        .rounded(px(3.))
                        .bg(rgb_a(t.text >> 8, 0.14)),
                )
                .child(
                    div()
                        .size(px(14.))
                        .rounded(px(3.))
                        .bg(rgb_a(t.text >> 8, 0.14)),
                )
                .child(
                    div()
                        .size(px(14.))
                        .rounded(px(3.))
                        .bg(rgb_a(t.text >> 8, 0.14)),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .child(
                    div()
                        .px(px(8.))
                        .py(px(4.))
                        .rounded(px(6.))
                        .bg(rgb(th.bg))
                        .child(render_readout(state, state.readout, false)),
                )
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(c(t.text_3))
                        .child("3:42 PM"),
                ),
        );

    let stage = f_card(t).p(px(16.)).gap(px(14.)).child(
        div()
            .flex()
            .gap(px(18.))
            .w_full()
            .child(
                zebra_well(t)
                    .flex_1()
                    .min_w_0()
                    .min_h(px(280.))
                    .p(px(20.))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_between()
                    .gap(px(16.))
                    .overflow_hidden()
                    .child(render_popup(
                        state,
                        PopupOpts {
                            skin: state.skin,
                            live: true,
                            interactive: false,
                            fillets: None,
                            external_fillets: false,
                            scaled: true,
                            id_prefix: "st-live",
                            max_width: Some(330.),
                            fill_window: false,
                        },
                        on_action.clone(),
                    ))
                    .child(mock_taskbar),
            )
            .child(
                div()
                    .w(px(280.))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .gap(px(14.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(5.))
                            .child(summary_line("Theme", state.theme_id.name()))
                            .child(summary_line("Skin", state.skin.name()))
                            .child(summary_line("Readout", state.readout.name())),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .p(px(12.))
                            .rounded(px(8.))
                            .bg(c(t.card_solid))
                            .border_1()
                            .border_color(c(t.stroke))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .text_size(px(12.))
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(c(t.text))
                                            .child("Popup size"),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.))
                                            .child(
                                                div()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(c(t.accent))
                                                    .child(format!("{}%", state.popup_scale)),
                                            )
                                            .child(
                                                f_btn(
                                                    "st-scale-reset",
                                                    "Reset",
                                                    BtnVariant::Ghost,
                                                    BtnSize::Sm,
                                                    t,
                                                )
                                                .on_click(move |_, w, cx| {
                                                    on_reset_scale(Action::ResetPopupScale, w, cx)
                                                }),
                                            ),
                                    ),
                            )
                            .child(step_slider(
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
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(9.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .text_size(px(12.))
                                    .text_color(c(t.text_2))
                                    .child("Show resets & credits")
                                    .child(
                                        toggle_switch(
                                            "st-cred",
                                            state.show_credits,
                                            state.reduced_motion,
                                            t,
                                        )
                                        .on_click(
                                            move |_, w, cx| on_cred(Action::ToggleCredits, w, cx),
                                        ),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .text_size(px(12.))
                                    .text_color(c(t.text_2))
                                    .child("Reduced motion")
                                    .child(
                                        toggle_switch(
                                            "st-rm",
                                            state.reduced_motion,
                                            state.reduced_motion,
                                            t,
                                        )
                                        .on_click(
                                            move |_, w, cx| {
                                                on_rm(Action::ToggleReducedMotion, w, cx)
                                            },
                                        ),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(8.))
                            .child(
                                f_btn(
                                    "st-float-pop",
                                    "Float popup",
                                    BtnVariant::Accent,
                                    BtnSize::Md,
                                    t,
                                )
                                .w_full()
                                .on_click(move |_, w, cx| on_float(Action::TogglePopup, w, cx)),
                            )
                            .child(
                                f_btn(
                                    "st-test-notch",
                                    "Test notch",
                                    BtnVariant::Default,
                                    BtnSize::Md,
                                    t,
                                )
                                .w_full()
                                .on_click(move |_, w, cx| on_notch(Action::TestNotch, w, cx)),
                            ),
                    ),
            ),
    );

    let mut pivot = div()
        .flex()
        .gap(px(24.))
        .border_b_1()
        .border_color(c(t.stroke));
    for tab in StudioTab::ALL {
        let active = state.studio_tab == tab;
        let cb = on_action.clone();
        pivot = pivot.child(
            div()
                .id(gpui::ElementId::Name(
                    format!("st-tab-{}", tab.label()).into(),
                ))
                .relative()
                .py(px(8.))
                .text_size(px(13.))
                .cursor_pointer()
                .when(active, |d| {
                    d.text_color(c(t.text))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(tab.label())
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .right_0()
                                .bottom(px(-1.))
                                .h(px(3.))
                                .rounded_full()
                                .bg(c(t.accent)),
                        )
                })
                .when(!active, |d| {
                    d.text_color(c(t.text_2))
                        .hover(move |s| s.text_color(c(t.text)))
                        .child(tab.label())
                })
                .on_click(move |_, w, cx| cb(Action::SetStudioTab(tab), w, cx)),
        );
    }

    let tab_body = match state.studio_tab {
        StudioTab::Themes => render_theme_tab(state, t, on_action),
        StudioTab::Skins => render_skins_tab(state, t, on_action),
        StudioTab::Taskbar | StudioTab::Layout => render_readout_tab(state, t, on_action),
    };

    div()
        .flex()
        .flex_col()
        .gap(px(18.))
        .child(header)
        .child(stage)
        .child(pivot)
        .child(
            div().child(tab_body).with_animation(
                gpui::ElementId::Name(format!("studio-tab-{:?}", state.studio_tab).into()),
                Animation::new(crate::design::dur_ms(180, state.reduced_motion))
                    .with_easing(ease_out_quint()),
                |el, d| el.opacity(d).mt(px(-5. * (1.0 - d))),
            ),
        )
        .into_any_element()
}

fn render_theme_tab(
    state: &AppState,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let mut all_ids = ThemeId::CURATED.to_vec();
    all_ids.push(ThemeId::Custom);

    let mut grid = div().flex().flex_col().gap(px(10.));
    for chunk in all_ids.chunks(4) {
        let mut row = div().flex().gap(px(10.)).w_full();
        for &tid in chunk {
            let pt = popup_theme(tid, state.custom_theme);
            let active = state.theme_id == tid;
            let cb = on_action.clone();
            row = row.child(
                div()
                    .id(gpui::ElementId::Name(format!("th-{}", tid.name()).into()))
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(10.))
                    .rounded(px(8.))
                    .bg(c(t.card))
                    .border_1()
                    .border_color(c(if active { t.accent } else { t.stroke }))
                    .cursor_pointer()
                    .hover(move |s| {
                        s.border_color(c(if active { t.accent } else { t.stroke_strong }))
                    })
                    .on_click(move |_, w, cx| cb(Action::SetTheme(tid), w, cx))
                    .child(
                        div()
                            .p(px(8.))
                            .rounded(px(6.))
                            .bg(rgb(pt.bg))
                            .border_1()
                            .border_color(rgb_a(0x808080, 0.22))
                            .flex()
                            .flex_col()
                            .gap(px(5.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_size(px(9.))
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb_a(pt.text, 0.80))
                                            .child("Headroom"),
                                    )
                                    .child(div().size(px(6.)).rounded_full().bg(rgb(pt.alert))),
                            )
                            .child(
                                div()
                                    .p(px(6.))
                                    .rounded(px(4.))
                                    .bg(rgb(pt.card))
                                    .flex()
                                    .flex_col()
                                    .gap(px(4.))
                                    .child(
                                        div()
                                            .h(px(4.))
                                            .rounded_full()
                                            .bg(rgb_a(pt.text, 0.14))
                                            .child(
                                                div()
                                                    .h_full()
                                                    .w(px(64.))
                                                    .rounded_full()
                                                    .bg(rgb(pt.accent)),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .h(px(4.))
                                            .rounded_full()
                                            .bg(rgb_a(pt.text, 0.14))
                                            .child(
                                                div()
                                                    .h_full()
                                                    .w(px(38.))
                                                    .rounded_full()
                                                    .bg(rgb(pt.accent)),
                                            ),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .text_size(px(12.5))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(c(t.text))
                                    .child(tid.name()),
                            )
                            .when(active, |d| {
                                d.child(badge_sm("Active", BadgeTone::Ok, false, t))
                            }),
                    ),
            );
        }
        for _ in chunk.len()..4 {
            row = row.child(div().flex_1());
        }
        grid = grid.child(row);
    }

    let mut card = f_card(t).child(grid);
    if state.theme_id == ThemeId::Custom {
        use crate::state::CustomColorSlot;
        let ct = state.custom_theme;
        let active_slot = state.custom_slot;
        let slots = [
            (CustomColorSlot::Bg, "Background", ct.bg),
            (CustomColorSlot::Card, "Card", ct.card),
            (CustomColorSlot::Accent, "Accent", ct.accent),
            (CustomColorSlot::Text, "Text", ct.text),
            (CustomColorSlot::Alert, "Low-quota", ct.alert),
        ];
        let mut bar = div()
            .flex()
            .flex_wrap()
            .gap(px(8.))
            .p(px(12.))
            .rounded(px(8.))
            .bg(c(t.card_solid))
            .border_1()
            .border_color(c(t.stroke));
        for (slot, lbl, hex) in slots {
            let sel = active_slot == slot;
            let cb = on_action.clone();
            bar = bar.child(
                div()
                    .id(gpui::ElementId::Name(format!("cslot-{lbl}").into()))
                    .flex_1()
                    .min_w(px(140.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .px(px(11.))
                    .py(px(8.))
                    .rounded(px(7.))
                    .bg(c(t.card))
                    .border_1()
                    .border_color(c(if sel { t.accent } else { t.stroke }))
                    .cursor_pointer()
                    .hover(move |s| s.border_color(c(if sel { t.accent } else { t.stroke_strong })))
                    .on_click(move |_, w, cx| cb(Action::SetCustomSlot(slot), w, cx))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(c(t.text))
                                    .child(lbl),
                            )
                            .child(
                                div()
                                    .text_size(px(10.5))
                                    .text_color(c(t.text_3))
                                    .child(format!("#{hex:06X}")),
                            ),
                    )
                    .child(
                        div()
                            .size(px(26.))
                            .rounded(px(7.))
                            .bg(rgb(hex))
                            .border_1()
                            .border_color(c(t.stroke_strong)),
                    ),
            );
        }

        let palette: &[u32] = match active_slot {
            CustomColorSlot::Bg => &[
                0x0b0e14, 0x10141c, 0x141413, 0x18181b, 0x0f172a, 0x111a18, 0x1d1a16, 0x1e2028,
                0xffffff, 0xf8fafc, 0xf5f5f0, 0xf3f6f4,
            ],
            CustomColorSlot::Card => &[
                0x141923, 0x18202c, 0x1f1e1b, 0x242428, 0x1e293b, 0x192824, 0x2a241e, 0x282c37,
                0xf4f4f5, 0xeef2f6, 0xecebe4, 0xe5ece8,
            ],
            CustomColorSlot::Accent => &[
                0x60cdff, 0x38bdf8, 0x4ade80, 0xa3e635, 0x2dd4bf, 0xf59e0b, 0xf97316, 0xc084fc,
                0x818cf8, 0xf43f5e, 0x1a1a1a, 0xf1f5f9,
            ],
            CustomColorSlot::Text => &[
                0xffffff, 0xf1f5f9, 0xe2e8f0, 0xd4d4d8, 0xebe8df, 0xdcfce7, 0x111827, 0x1a1a1a,
                0x27272a, 0x334155, 0x14532d, 0x3b2f24,
            ],
            CustomColorSlot::Alert => &[
                0xfb7185, 0xf87171, 0xef4444, 0xdc2626, 0xf97316, 0xfb923c, 0xf59e0b, 0xfacc15,
                0xe879f9, 0xc084fc, 0xec4899, 0xbe123c,
            ],
        };
        let active_hex = match active_slot {
            CustomColorSlot::Bg => ct.bg,
            CustomColorSlot::Card => ct.card,
            CustomColorSlot::Accent => ct.accent,
            CustomColorSlot::Text => ct.text,
            CustomColorSlot::Alert => ct.alert,
        };
        let mut swatches = div().flex().flex_wrap().items_center().gap(px(8.));
        for &hex in palette {
            let cb = on_action.clone();
            let chosen = active_hex == hex;
            swatches = swatches.child(
                div()
                    .id(gpui::ElementId::Name(format!("csw-{hex:06x}").into()))
                    .size(px(26.))
                    .rounded(px(6.))
                    .bg(rgb(hex))
                    .border_2()
                    .border_color(if chosen {
                        c(t.accent)
                    } else {
                        rgb_a(0x808080, 0.28)
                    })
                    .cursor_pointer()
                    .on_click(move |_, w, cx| {
                        cb(
                            Action::SetCustomColor {
                                slot: active_slot,
                                hex,
                            },
                            w,
                            cx,
                        )
                    }),
            );
        }
        let (h, s, v) = crate::design::rgb_to_hsv(active_hex);
        let on_h = on_action.clone();
        let on_s = on_action.clone();
        let on_v = on_action.clone();
        let hsv_row = |lbl: &'static str, val_text: String, slider_el: gpui::Div| {
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .child(
                    div()
                        .w(px(74.))
                        .text_size(px(11.5))
                        .text_color(c(t.text_2))
                        .child(lbl),
                )
                .child(div().flex_1().child(slider_el))
                .child(
                    div()
                        .w(px(40.))
                        .flex()
                        .justify_end()
                        .text_size(px(11.))
                        .text_color(c(t.text_3))
                        .child(val_text),
                )
        };
        let hsv_panel = div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .px(px(12.))
            .py(px(10.))
            .rounded(px(8.))
            .bg(c(t.card_solid))
            .border_1()
            .border_color(c(t.stroke))
            .child(hsv_row(
                "Hue",
                format!("{}°", h.round() as u16),
                step_slider(
                    "hsv-h",
                    0,
                    360,
                    h.round() as u16,
                    36,
                    t,
                    move |nh, w, cx| {
                        on_h(
                            Action::SetCustomColor {
                                slot: active_slot,
                                hex: crate::design::hsv_to_rgb(nh as f32, s, v),
                            },
                            w,
                            cx,
                        )
                    },
                ),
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
                                hex: crate::design::hsv_to_rgb(h, ns as f32 / 100.0, v),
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
                                hex: crate::design::hsv_to_rgb(h, s, nv as f32 / 100.0),
                            },
                            w,
                            cx,
                        )
                    },
                ),
            ));

        card = card.child(bar).child(hsv_panel).child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .px(px(12.))
                .py(px(10.))
                .rounded(px(8.))
                .bg(c(t.card_solid))
                .border_1()
                .border_color(c(t.stroke))
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(c(t.text_2))
                        .child("Quick swatches:"),
                )
                .child(swatches),
        );
    }
    card.into_any_element()
}

fn render_skins_tab(
    state: &AppState,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let mut filter = seg_group(t);
    for f in SkinFilter::ALL {
        let cb = on_action.clone();
        filter = filter.child(
            seg_btn(
                gpui::ElementId::Name(format!("skf-{}", f.label()).into()),
                f.label(),
                state.skin_filter == f,
                t,
            )
            .on_click(move |_, w, cx| cb(Action::SetSkinFilter(f), w, cx)),
        );
    }
    let skins: Vec<SkinId> = SkinId::ALL
        .into_iter()
        .filter(|&s| state.skin_filter == SkinFilter::All || s.category() == state.skin_filter)
        .collect();

    let mut grid = div().flex().flex_col().gap(px(12.));
    for pair in skins.chunks(2) {
        let mut row = div().flex().gap(px(12.)).w_full();
        for &sk in pair {
            let active = state.skin == sk;
            let cb = on_action.clone();
            row = row.child(
                div()
                    .id(gpui::ElementId::Name(format!("sk-{}", sk.name()).into()))
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .p(px(12.))
                    .rounded(px(8.))
                    .bg(c(t.card))
                    .border_1()
                    .border_color(c(if active { t.accent } else { t.stroke }))
                    .cursor_pointer()
                    .hover(move |s| {
                        s.border_color(c(if active { t.accent } else { t.stroke_strong }))
                    })
                    .on_click(move |_, w, cx| cb(Action::SetSkin(sk), w, cx))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(c(t.text))
                                            .child(sk.name()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.))
                                            .text_color(c(t.text_3))
                                            .child(sk.desc()),
                                    ),
                            )
                            .child(badge_sm(
                                if active { "Active" } else { "Use" },
                                if active {
                                    BadgeTone::Ok
                                } else {
                                    BadgeTone::Neutral
                                },
                                false,
                                t,
                            )),
                    )
                    .child(
                        zebra_well(t)
                            .p(px(12.))
                            .flex()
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
                                    scaled: false,
                                    id_prefix: "sk-prev",
                                    max_width: Some(300.),
                                    fill_window: false,
                                },
                                on_action.clone(),
                            )),
                    ),
            );
        }
        if pair.len() == 1 {
            row = row.child(div().flex_1());
        }
        grid = grid.child(row);
    }

    div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(div().flex().child(filter))
        .child(grid)
        .into_any_element()
}

fn render_readout_tab(
    state: &AppState,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let th = state.active_theme();
    let mut grid = div().flex().flex_col().gap(px(12.));
    for pair in ReadoutId::ALL.chunks(2) {
        let mut row = div().flex().gap(px(12.)).w_full();
        for &rd in pair {
            let active = state.readout == rd;
            let cb = on_action.clone();
            row = row.child(
                div()
                    .id(gpui::ElementId::Name(format!("rd-{}", rd.name()).into()))
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .p(px(14.))
                    .rounded(px(8.))
                    .bg(c(t.card))
                    .border_1()
                    .border_color(c(if active { t.accent } else { t.stroke }))
                    .cursor_pointer()
                    .hover(move |s| {
                        s.border_color(c(if active { t.accent } else { t.stroke_strong }))
                    })
                    .on_click(move |_, w, cx| cb(Action::SetReadout(rd), w, cx))
                    .child(
                        div()
                            .flex()
                            .items_start()
                            .justify_between()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(c(t.text))
                                            .child(rd.name()),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(11.))
                                            .text_color(c(t.text_3))
                                            .child(rd.desc()),
                                    ),
                            )
                            .when(active, |d| {
                                d.child(badge_sm("Active", BadgeTone::Ok, false, t))
                            }),
                    )
                    .child(
                        div()
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_between()
                            .px(px(12.))
                            .py(px(7.))
                            .rounded(px(6.))
                            .bg(c(t.card_solid))
                            .border_1()
                            .border_color(c(t.stroke))
                            .child(
                                div()
                                    .flex()
                                    .gap(px(6.))
                                    .child(
                                        div()
                                            .size(px(14.))
                                            .rounded(px(3.))
                                            .bg(rgb_a(t.text >> 8, 0.12)),
                                    )
                                    .child(
                                        div()
                                            .size(px(14.))
                                            .rounded(px(3.))
                                            .bg(rgb_a(t.text >> 8, 0.12)),
                                    ),
                            )
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(8.))
                                    .child(
                                        div()
                                            .px(px(8.))
                                            .py(px(4.))
                                            .rounded(px(5.))
                                            .bg(rgb(th.bg))
                                            .child(render_readout(state, rd, true)),
                                    )
                                    .child(
                                        div()
                                            .text_size(px(10.))
                                            .text_color(c(t.text_3))
                                            .child("3:42 PM"),
                                    ),
                            ),
                    ),
            );
        }
        if pair.len() == 1 {
            row = row.child(div().flex_1());
        }
        grid = grid.child(row);
    }
    grid.into_any_element()
}
