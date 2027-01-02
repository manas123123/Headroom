use crate::{
    design::{ShellTokens, c, dur_ms, hsv_to_rgb, popup_theme, rgb_a, rgb_to_hsv},
    domain::{SkinId, ThemeFilter, ThemeId},
    state::{Action, AppState, CustomColorSlot},
    surfaces::popup::{PopupOpts, render_popup},
    ui::components::{step_slider, zebra_well_bold},
};
use gpui::{
    Animation, AnimationExt, AnyElement, FontWeight, div, ease_out_quint, prelude::*, px, rgb,
};

pub(super) fn render_themes_dock(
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

    let mut wrap = div()
        .flex_1()
        .min_h_0()
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(strip);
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
