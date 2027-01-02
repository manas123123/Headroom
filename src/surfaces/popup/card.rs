use crate::{
    design::rgb_a,
    domain::{ConnectionState, PopupTheme, ProviderId, SkinId},
    providers::registry,
    state::{Action, AppState},
    surfaces::popup::{PopupOpts, skins::render_skin_vis},
    ui::drag_flip::{GhostRenderInfo, PlaceholderState, flip_slot},
};
use gpui::{AnyElement, FontWeight, MouseButton, div, prelude::*, px, rgb};

/// Elevated floating card replica matching HTML `#studio-live-popup .hr-card` drag ghost.
pub fn render_popup_card_drag_ghost(
    state: &AppState,
    info: GhostRenderInfo,
    stage_scale: f32,
) -> AnyElement {
    let theme = state.active_theme();
    let active_ids = state.active_providers();
    let total_pages = active_ids.len().div_ceil(4).max(1);
    let base_w = if total_pages > 1 {
        state.skin.width().min(292.)
    } else if active_ids.len() == 1 && !state.skin.stacked() {
        state.skin.width().min(214.)
    } else {
        state.skin.width().min(310.)
    };
    let ids_len = active_ids.len().min(4);
    let two_col = !state.skin.stacked() && ids_len >= 2 && state.skin != SkinId::CompactRows;
    let card_inner_w = if two_col {
        ((base_w - 22.0 - 7.0) * 0.5 - 18.0) * stage_scale
    } else {
        (base_w - 22.0 - 18.0) * stage_scale
    }
    .max(48.0);
    let e = info.elevation.clamp(0.0, 1.0);
    let shadow_y = 3.0 + 13.0 * e;
    let shadow_blur = 8.0 + 28.0 * e;
    let shadow_alpha = 0.40 + 0.08 * e;
    let mut shadows = vec![gpui::BoxShadow {
        color: rgb_a(0x000000, shadow_alpha).into(),
        offset: gpui::point(px(0.), px(shadow_y)),
        blur_radius: px(shadow_blur),
        spread_radius: px(0.),
    }];
    if e > 0.02 {
        shadows.push(gpui::BoxShadow {
            color: rgb_a(theme.accent, 0.90 * e).into(),
            offset: gpui::point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.0 * e),
        });
    }
    let opts = PopupOpts {
        skin: state.skin,
        live: true,
        interactive: false,
        fillets: None,
        external_fillets: false,
        scaled: true,
        id_prefix: "st-ghost",
        max_width: Some(base_w),
        fill_window: false,
        scale_override: Some(stage_scale),
        theme_override: None,
        page_override: None,
        drag: None,
    };
    let noop = |_: Action, _: &mut gpui::Window, _: &mut gpui::App| {};
    let card = render_provider_card(
        state,
        ProviderId(info.key),
        &opts,
        theme,
        stage_scale,
        two_col,
        card_inner_w,
        &noop,
    );
    div()
        .absolute()
        .left(px(f32::from(info.origin.x)))
        .top(px(f32::from(info.origin.y)))
        .w(px(f32::from(info.size.width).max(60.)))
        .rounded(px(9.0 * stage_scale))
        .shadow(shadows)
        .opacity(1.0 - 0.05 * e)
        .child(card)
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
pub(super) fn render_provider_card(
    state: &AppState,
    id: ProviderId,
    opts: &PopupOpts<'_>,
    theme: PopupTheme,
    scale: f32,
    two_col: bool,
    card_inner_w: f32,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let s = |v: f32| px(v * scale);
    let sample = !opts.live;
    let meta = registry::get(id).meta;
    let conn = if sample {
        ConnectionState::Ready
    } else {
        state.conn(id)
    };
    let credits = state.credits(id, sample);
    let resets = state.resets_avail(id, sample);

    let mut card = div()
        .id(gpui::ElementId::Name(
            format!("{}-card-{}", opts.id_prefix, id.0).into(),
        ))
        .w_full()
        .flex()
        .flex_col()
        .gap(s(6.))
        .p(s(9.))
        .rounded(s(9.))
        .bg(rgb(theme.card))
        .border_1()
        .border_color(rgb_a(theme.text, 0.09));

    if let Some(ref drag) = opts.drag {
        let ph = drag.placeholder_state(id.0);
        let any_dragging = drag.is_dragging();
        let drag_down = drag.clone();
        let order_keys: Vec<usize> = state.active_providers().iter().map(|p| p.0).collect();
        card = card
            .cursor_grab()
            .when(any_dragging, |d| d.cursor_grabbing());
        card = match ph {
            PlaceholderState::DraggingSlot => card
                .opacity(0.30)
                .border_color(rgb_a(theme.accent, 0.45)),
            PlaceholderState::SettlingHidden => card.opacity(0.0),
            PlaceholderState::None => card.when(!any_dragging, |d| {
                d.hover(move |st| st.border_color(rgb_a(theme.accent, 0.55)))
            }),
        };
        card = card.on_mouse_down(MouseButton::Left, move |ev, w, _cx| {
            drag_down.begin_pending(id.0, ev.position, order_keys.clone());
            w.refresh();
        });
    }

    let wrap_flip = |el: AnyElement| -> AnyElement {
        if let Some(ref drag) = opts.drag {
            flip_slot(drag.clone(), id.0, true, el).into_any_element()
        } else {
            el
        }
    };

    let mut hdr = div()
        .h(s(16.))
        .flex()
        .items_center()
        .justify_between()
        .gap(s(4.))
        .text_size(s(11.))
        .child(
            div()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme.text))
                .child(meta.short),
        );
    let badge_text = match (resets, credits) {
        (Some(r), Some(cr)) => Some(format!("↻ {r} · {cr} cr")),
        (Some(r), None) => Some(format!("↻ {r}")),
        (None, Some(cr)) => Some(format!("{cr} cr")),
        (None, None) => None,
    };
    if let Some(txt) = badge_text {
        hdr = hdr.child(
            div()
                .flex_none()
                .whitespace_nowrap()
                .text_size(s(if two_col { 9.5 } else { 10. }))
                .text_color(rgb_a(theme.text, 0.56))
                .child(txt),
        );
    }
    card = card.child(hdr);

    if !conn.can_read() && !sample {
        let (msg_color, hint) = match conn {
            ConnectionState::Checking => (rgb_a(theme.text, 0.62), "Checking quota…"),
            ConnectionState::SignedOut => (rgb(theme.accent), "Open Providers to sign in."),
            _ => (rgb(theme.alert), "Open Providers to retry."),
        };
        return wrap_flip(
            card.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(s(2.))
                    .child(
                        div()
                            .text_size(s(10.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(msg_color)
                            .child(conn.label()),
                    )
                    .child(
                        div()
                            .text_size(s(9.5))
                            .text_color(rgb_a(theme.text, 0.56))
                            .child(hint),
                    ),
            )
            .into_any_element(),
        );
    }

    if opts.skin == SkinId::CompactRows {
        for wi in 0..2 {
            let q = state.quota(id, wi, sample);
            let cb = on_action.clone();
            let row = div()
                .id(gpui::ElementId::Name(
                    format!("{}-cr-{}-{wi}", opts.id_prefix, id.0).into(),
                ))
                .h(s(16.))
                .flex()
                .items_center()
                .gap(s(6.))
                .text_size(s(10.))
                .when(opts.live && opts.interactive, |d| {
                    d.cursor_pointer().on_click(move |_, w, cx| {
                        cb(
                            Action::FocusInInsights {
                                provider: id,
                                window: wi,
                            },
                            w,
                            cx,
                        );
                    })
                })
                .child(
                    div()
                        .w(s(24.))
                        .text_color(rgb_a(theme.text, 0.56))
                        .child(if wi == 0 { "5h" } else { "Wk" }),
                )
                .child(div().flex_1().child(render_skin_vis(
                    SkinId::Inline,
                    q,
                    theme,
                    state.show_used,
                    state.alert_threshold,
                    scale,
                    card_inner_w,
                )))
                .child(
                    div()
                        .w(s(32.))
                        .flex()
                        .justify_end()
                        .text_color(rgb(theme.text))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(q.fmt_pct(state.show_used)),
                );
            card = card.child(row);
        }
        return wrap_flip(card.into_any_element());
    }

    if opts.skin == SkinId::QuotaColumns {
        let mut cols = div().flex().gap(s(6.));
        for wi in 0..2 {
            let q = state.quota(id, wi, sample);
            let cb = on_action.clone();
            cols = cols.child(
                div()
                    .id(gpui::ElementId::Name(
                        format!("{}-qc-{}-{wi}", opts.id_prefix, id.0).into(),
                    ))
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(s(3.))
                    .p(s(6.))
                    .rounded(s(6.))
                    .bg(rgb_a(theme.text, 0.05))
                    .when(opts.live && opts.interactive, |d| {
                        d.cursor_pointer().on_click(move |_, w, cx| {
                            cb(
                                Action::FocusInInsights {
                                    provider: id,
                                    window: wi,
                                },
                                w,
                                cx,
                            );
                        })
                    })
                    .child(
                        div()
                            .h(s(13.))
                            .flex()
                            .items_center()
                            .text_size(s(9.5))
                            .text_color(rgb_a(theme.text, 0.56))
                            .child(if wi == 0 { "5h" } else { "Weekly" }),
                    )
                    .child(
                        div()
                            .h(s(19.))
                            .flex()
                            .items_center()
                            .text_size(s(14.))
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgb(theme.text))
                            .child(q.fmt_pct(state.show_used)),
                    )
                    .child(render_skin_vis(
                        SkinId::Inline,
                        q,
                        theme,
                        state.show_used,
                        state.alert_threshold,
                        scale,
                        card_inner_w,
                    ))
                    .child(
                        div()
                            .h(s(12.))
                            .flex()
                            .items_center()
                            .text_size(s(9.))
                            .text_color(rgb_a(theme.text, 0.56))
                            .child(q.fmt_reset(state.show_clock)),
                    ),
            );
        }
        return wrap_flip(card.child(cols).into_any_element());
    }

    for wi in 0..2 {
        let q = state.quota(id, wi, sample);
        let cb = on_action.clone();
        let reset_str = if q.unused {
            String::new()
        } else {
            let full = q.fmt_reset(state.show_clock);
            if two_col {
                full.strip_prefix("in ").unwrap_or(&full).to_string()
            } else {
                full
            }
        };
        let mut btn = div()
            .id(gpui::ElementId::Name(
                format!("{}-q-{}-{wi}", opts.id_prefix, id.0).into(),
            ))
            .flex()
            .flex_col()
            .gap(s(4.))
            .w_full()
            .when(opts.live && opts.interactive, |d| {
                d.cursor_pointer().on_click(move |_, w, cx| {
                    cb(
                        Action::FocusInInsights {
                            provider: id,
                            window: wi,
                        },
                        w,
                        cx,
                    );
                })
            })
            .child(
                div()
                    .h(s(15.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(s(4.))
                    .text_size(s(if two_col { 9.5 } else { 10.5 }))
                    .child(
                        div()
                            .flex_none()
                            .whitespace_nowrap()
                            .text_color(rgb_a(theme.text, 0.56))
                            .child(if wi == 0 { "5h" } else { "Weekly" }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .gap(s(if two_col { 4. } else { 5. }))
                            .whitespace_nowrap()
                            .when(!reset_str.is_empty(), |d| {
                                d.child(div().text_color(rgb_a(theme.text, 0.56)).child(reset_str))
                            })
                            .when(
                                !matches!(opts.skin, SkinId::Numerals | SkinId::NumeralsCompact),
                                |d| {
                                    d.child(
                                        div()
                                            .font_weight(FontWeight::BOLD)
                                            .text_color(rgb(theme.text))
                                            .child(q.fmt_pct(state.show_used)),
                                    )
                                },
                            ),
                    ),
            )
            .child(render_skin_vis(
                opts.skin,
                q,
                theme,
                state.show_used,
                state.alert_threshold,
                scale,
                card_inner_w,
            ));
        if opts.skin == SkinId::Inline {
            btn = btn.gap(s(3.));
        }
        card = card.child(btn);
    }

    wrap_flip(card.into_any_element())
}
