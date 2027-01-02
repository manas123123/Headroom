pub mod fillets;
pub mod skins;

use crate::{
    design::rgb_a,
    domain::{HotPosition, Page, ProviderId, SkinId},
    providers::registry,
    state::{Action, AppState},
    surfaces::popup::{fillets::notch_fillets, skins::render_skin_vis},
};
use std::{cell::RefCell, collections::HashMap, sync::Arc, time::Instant};

thread_local! {
    static POPUP_PAGE_CACHE: RefCell<HashMap<String, (usize, f32, Option<Instant>)>> =
        RefCell::new(HashMap::new());
}

use gpui::{
    Animation, AnimationExt, AnyElement, FontWeight, Image, ImageFormat, div, ease_out_quint, img,
    prelude::*, px, rgb,
};

pub struct PopupOpts<'a> {
    pub skin: SkinId,
    pub live: bool,
    pub interactive: bool,
    pub fillets: Option<HotPosition>,
    pub external_fillets: bool,
    pub scaled: bool,
    pub id_prefix: &'a str,
    pub max_width: Option<f32>,
    pub fill_window: bool,
    pub scale_override: Option<f32>,
    pub theme_override: Option<crate::domain::ThemeId>,
    pub page_override: Option<usize>,
    pub drag: Option<crate::ui::drag_flip::DragFlipController>,
}

pub fn render_popup(
    state: &AppState,
    opts: PopupOpts<'_>,
    on_action: impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone,
) -> AnyElement {
    let theme = opts
        .theme_override
        .map_or_else(|| state.active_theme(), |tid| crate::design::popup_theme(tid, state.custom_theme));
    let sample = !opts.live;
    let scale = if let Some(s_ov) = opts.scale_override {
        s_ov
    } else if opts.scaled {
        state.popup_scale as f32 / 100.0
    } else {
        1.0
    };
    let s = |v: f32| px(v * scale);

    let all_ids: Vec<ProviderId> = if sample {
        vec![ProviderId(0), ProviderId(1)]
    } else {
        state.active_providers().to_vec()
    };
    let total_pages = all_ids.len().div_ceil(4).max(1);
    let cur_page = if sample {
        0
    } else {
        opts.page_override.unwrap_or(state.popup_page).min(total_pages - 1)
    };
    let ids: &[ProviderId] = if sample {
        &all_ids
    } else {
        let start = cur_page * 4;
        let end = (start + 4).min(all_ids.len());
        &all_ids[start..end]
    };

    let base_w = opts
        .max_width
        .map_or(opts.skin.width(), |mw| opts.skin.width().min(mw));
    let two_col = !opts.skin.stacked() && ids.len() >= 2 && opts.skin != SkinId::CompactRows;
    let card_inner_w = if two_col {
        ((base_w - 22.0 - 7.0) * 0.5 - 18.0) * scale
    } else {
        (base_w - 22.0 - 18.0) * scale
    }
    .max(48.0);

    let mut cards_wrap = div()
        .w_full()
        .when(opts.fill_window, |d| d.flex_1())
        .flex()
        .flex_col()
        .gap(s(7.));
    if two_col {
        let mut rows = div()
            .w_full()
            .when(opts.fill_window, |d| d.flex_1())
            .flex()
            .flex_col()
            .gap(s(7.));
        for pair in ids.chunks(2) {
            let mut row = div().w_full().flex().gap(s(7.));
            for &id in pair {
                row = row.child(div().flex_1().min_w_0().child(render_provider_card(
                    state,
                    id,
                    &opts,
                    theme,
                    scale,
                    true,
                    card_inner_w,
                    &on_action,
                )));
            }
            if pair.len() == 1 {
                row = row.child(div().flex_1().min_w_0());
            }
            rows = rows.child(row);
        }
        cards_wrap = rows;
    } else if ids.is_empty() {
        cards_wrap = cards_wrap.child(
            div()
                .p(s(10.))
                .rounded(s(9.))
                .bg(rgb(theme.card))
                .border_1()
                .border_color(rgb_a(theme.text, 0.09))
                .text_size(s(11.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(theme.text))
                .child("No providers enabled"),
        );
    } else {
        for &id in ids {
            cards_wrap = cards_wrap.child(render_provider_card(
                state,
                id,
                &opts,
                theme,
                scale,
                false,
                card_inner_w,
                &on_action,
            ));
        }
    }

    let mut root = div()
        .relative()
        .flex()
        .flex_col()
        .gap(s(8.))
        .when(opts.fill_window && opts.fillets.is_none(), |d| {
            d.w_full().h_full().overflow_hidden()
        })
        .when(opts.fill_window && opts.fillets.is_some(), |d| d.w_full())
        .when(!opts.fill_window, |d| d.w(s(base_w)))
        .when(opts.live && opts.interactive && total_pages > 1, |d| {
            let cb = on_action.clone();
            d.on_scroll_wheel(move |ev, w, cx| {
                let dy = ev.delta.pixel_delta(px(20.)).y;
                if dy < px(-1.) {
                    cb(Action::StepPopupPage(1), w, cx);
                } else if dy > px(1.) {
                    cb(Action::StepPopupPage(-1), w, cx);
                }
            })
        })
        .p(s(11.))
        .when_some(opts.fillets, |d, pos| match pos {
            HotPosition::TopCenter => d.rounded_b(s(18.)),
            HotPosition::BottomCenter => d.rounded_t(s(18.)),
            HotPosition::MiddleLeft => d.rounded_r(s(18.)),
            HotPosition::MiddleRight => d.rounded_l(s(18.)),
            HotPosition::TopLeft => d.rounded_br(s(18.)),
            HotPosition::TopRight => d.rounded_bl(s(18.)),
            HotPosition::BottomLeft => d.rounded_tr(s(18.)),
            HotPosition::BottomRight => d.rounded_tl(s(18.)),
        })
        .when(opts.fillets.is_none(), |d| {
            d.rounded(s(14.))
                .border_1()
                .border_color(rgb_a(theme.text, 0.14))
                .when(opts.id_prefix != "tray-pop", |d| {
                    d.shadow(vec![gpui::BoxShadow {
                        color: rgb_a(0x0000_00, 0.48).into(),
                        offset: gpui::point(px(0.), px(6.)),
                        blur_radius: px(14.),
                        spread_radius: px(0.),
                    }])
                })
        })
        .bg(rgb(theme.bg))
        .text_color(rgb(theme.text));

    if let Some(pos) = opts.fillets
        && !opts.external_fillets
    {
        for fillet in notch_fillets(pos, theme.bg) {
            root = root.child(fillet);
        }
    }

    if opts.live {
        let on_pin = on_action.clone();
        let on_ref = on_action.clone();
        let on_menu = on_action.clone();
        let pinned = state.popup_pinned;
        let interactive = opts.interactive;
        let prefix = opts.id_prefix;
        root = root.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(s(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgb(theme.text))
                        .child("Headroom"),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(s(2.))
                        .child(
                            div()
                                .id(gpui::ElementId::Name(format!("{prefix}-pin").into()))
                                .size(s(22.))
                                .rounded(s(5.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(s(11.))
                                .when(pinned, |d| {
                                    d.bg(rgb_a(theme.accent, 0.22))
                                        .text_color(rgb(theme.accent))
                                })
                                .when(!pinned, |d| d.text_color(rgb_a(theme.text, 0.65)))
                                .when(interactive, |d| {
                                    d.cursor_pointer()
                                        .hover(move |st| st.bg(rgb_a(theme.text, 0.12)))
                                        .on_click(move |_, w, cx| {
                                            on_pin(Action::TogglePopupPin, w, cx)
                                        })
                                })
                                .child(render_pin_icon(
                                    if pinned {
                                        rgb(theme.accent)
                                    } else {
                                        rgb_a(theme.text, 0.72)
                                    },
                                    pinned,
                                    scale,
                                )),
                        )
                        .child(
                            div()
                                .id(gpui::ElementId::Name(format!("{prefix}-refresh").into()))
                                .size(s(22.))
                                .rounded(s(5.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(s(12.))
                                .text_color(rgb_a(theme.text, 0.65))
                                .when(interactive, |d| {
                                    d.cursor_pointer()
                                        .hover(move |st| st.bg(rgb_a(theme.text, 0.12)))
                                        .on_click(move |_, w, cx| on_ref(Action::Refresh, w, cx))
                                })
                                .child("↻"),
                        )
                        .child(
                            div()
                                .id(gpui::ElementId::Name(format!("{prefix}-more").into()))
                                .size(s(22.))
                                .rounded(s(5.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(s(12.))
                                .text_color(rgb_a(theme.text, 0.65))
                                .when(interactive && prefix != "ov-prev", |d| {
                                    d.cursor_pointer()
                                        .hover(move |st| st.bg(rgb_a(theme.text, 0.12)))
                                        .on_click(move |_, w, cx| {
                                            on_menu(Action::TogglePopupMenu, w, cx)
                                        })
                                })
                                .child("⋯"),
                        ),
                ),
        );
    }

    let morph_dir = if opts.live && total_pages > 1 {
        let key = opts.id_prefix.to_string();
        let dur = crate::design::dur_ms(240, state.reduced_motion);
        POPUP_PAGE_CACHE.with(|cache| {
            let mut map = cache.borrow_mut();
            match map.get_mut(&key) {
                None => {
                    map.insert(key, (cur_page, 1.0, None));
                    None
                }
                Some((prev_page, prev_dir, anim_start)) => {
                    if *prev_page != cur_page {
                        let dir = if cur_page > *prev_page { 1.0 } else { -1.0 };
                        *prev_page = cur_page;
                        *prev_dir = dir;
                        if state.reduced_motion {
                            *anim_start = None;
                            None
                        } else {
                            *anim_start = Some(Instant::now());
                            Some(dir)
                        }
                    } else if let Some(t0) = *anim_start {
                        if !state.reduced_motion && t0.elapsed() < dur {
                            Some(*prev_dir)
                        } else {
                            *anim_start = None;
                            None
                        }
                    } else {
                        None
                    }
                }
            }
        })
    } else {
        None
    };

    if let Some(dir) = morph_dir {
        let prefix = opts.id_prefix;
        root = root.child(cards_wrap.with_animation(
            gpui::ElementId::Name(format!("{prefix}-morph-p{cur_page}").into()),
            Animation::new(crate::design::dur_ms(240, state.reduced_motion))
                .with_easing(ease_out_quint()),
            move |el, d| {
                let p = 1.0 - d;
                el.opacity(0.15 + 0.85 * d).ml(px(14. * dir * scale * p))
            },
        ));
    } else {
        root = root.child(cards_wrap);
    }

    if !sample && total_pages > 1 {
        let mut pager = div()
            .flex()
            .items_center()
            .justify_center()
            .gap(s(6.))
            .pt(s(2.));
        for i in 0..total_pages {
            let cb = on_action.clone();
            let active = i == cur_page;
            let prefix = opts.id_prefix;
            pager = pager.child(
                div()
                    .id(gpui::ElementId::Name(format!("{prefix}-pg-{i}").into()))
                    .size(s(if active { 7. } else { 6. }))
                    .rounded_full()
                    .bg(if active {
                        rgb(0xffffff)
                    } else {
                        rgb_a(0x000000, 0.45)
                    })
                    .border_1()
                    .border_color(if active {
                        rgb(0xffffff)
                    } else {
                        rgb_a(theme.text, 0.28)
                    })
                    .when(opts.interactive, |d| {
                        d.cursor_pointer()
                            .on_click(move |_, w, cx| cb(Action::SetPopupPage(i), w, cx))
                    }),
            );
        }
        root = root.child(pager);
    }

    if opts.live && opts.interactive && opts.id_prefix != "ov-prev" && state.popup_menu {
        let prefix = opts.id_prefix;
        let menu_items: [(&str, Action, bool); 4] = [
            ("Open Headroom", Action::Navigate(Page::Overview), false),
            ("Providers", Action::Navigate(Page::Providers), false),
            ("Settings", Action::Navigate(Page::Settings), false),
            ("Quit", Action::Quit, true),
        ];
        let on_leave = on_action.clone();
        let mut menu = div()
            .id(gpui::ElementId::Name(format!("{prefix}-menu-box").into()))
            .absolute()
            .top(s(32.))
            .right(s(10.))
            .w(s(146.))
            .p(s(3.))
            .rounded(s(8.))
            .bg(rgb(theme.card))
            .border_1()
            .border_color(rgb_a(theme.text, 0.20))
            .shadow_lg()
            .occlude()
            .flex()
            .flex_col()
            .gap(s(1.))
            .on_hover(move |hovered, w, cx| {
                if !*hovered {
                    on_leave(Action::TogglePopupMenu, w, cx);
                }
            });
        for (i, (label, act, danger)) in menu_items.into_iter().enumerate() {
            let cb = on_action.clone();
            menu = menu.child(
                div()
                    .id(gpui::ElementId::Name(format!("{prefix}-menu-{i}").into()))
                    .px(s(8.))
                    .py(s(4.))
                    .rounded(s(5.))
                    .text_size(s(11.5))
                    .text_color(rgb(if danger { theme.alert } else { theme.text }))
                    .cursor_pointer()
                    .hover(move |st| st.bg(rgb_a(theme.text, 0.12)))
                    .on_click(move |_, w, cx| {
                        cb(Action::ClosePopup, w, cx);
                        cb(act.clone(), w, cx);
                    })
                    .child(label),
            );
        }
        root = root.child(
            menu.with_animation(
                gpui::ElementId::Name(format!("{prefix}-menu-bloom").into()),
                Animation::new(crate::design::dur_ms(150, state.reduced_motion))
                    .with_easing(ease_out_quint()),
                move |el, d| el.opacity(d).mt(px(-4. * scale * (1.0 - d))),
            ),
        );
    }

    root.into_any_element()
}

/// Elevated floating card replica matching HTML `#studio-live-popup .hr-card` drag ghost.
pub fn render_popup_card_drag_ghost(
    state: &AppState,
    info: crate::ui::drag_flip::GhostRenderInfo,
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
        color: rgb_a(0x0000_00, shadow_alpha).into(),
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

fn render_provider_card(
    state: &AppState,
    id: ProviderId,
    opts: &PopupOpts<'_>,
    theme: crate::domain::PopupTheme,
    scale: f32,
    two_col: bool,
    card_inner_w: f32,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let s = |v: f32| px(v * scale);
    let sample = !opts.live;
    let meta = registry::get(id).meta;
    let conn = if sample {
        crate::domain::ConnectionState::Ready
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
        use crate::ui::drag_flip::PlaceholderState;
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
        card = card.on_mouse_down(gpui::MouseButton::Left, move |ev, w, _cx| {
            drag_down.begin_pending(id.0, ev.position, order_keys.clone());
            w.refresh();
        });
    }

    let wrap_flip = |el: AnyElement| -> AnyElement {
        if let Some(ref drag) = opts.drag {
            crate::ui::drag_flip::flip_slot(drag.clone(), id.0, true, el).into_any_element()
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
            crate::domain::ConnectionState::Checking => {
                (rgb_a(theme.text, 0.62), "Checking quota…")
            }
            crate::domain::ConnectionState::SignedOut => {
                (rgb(theme.accent), "Open Providers to sign in.")
            }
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

fn render_pin_icon(color: gpui::Rgba, filled: bool, scale: f32) -> impl IntoElement {
    thread_local! {
        static PIN_CACHE: RefCell<HashMap<(u32, bool), Arc<Image>>> = RefCell::new(HashMap::new());
    }
    let key_rgb = ((color.r * 255.0).round() as u32) << 24
        | ((color.g * 255.0).round() as u32) << 16
        | ((color.b * 255.0).round() as u32) << 8
        | ((color.a * 255.0).round() as u32);
    let image = PIN_CACHE.with(|cache| {
        let mut map = cache.borrow_mut();
        if let Some(existing) = map.get(&(key_rgb, filled)) {
            return existing.clone();
        }
        let (hex, a) = crate::ui::components::svg_hex_alpha(key_rgb);
        let body = if filled {
            format!(
                r#"<path d="M7.68 3.36H16.32V5.76L14.4 6.96L14.88 12L18.24 14.4H5.76L9.12 12L9.6 6.96L7.68 5.76Z" fill="{hex}" fill-opacity="{a:.3}"/>"#
            )
        } else {
            format!(
                r#"<path d="M7.68 3.36H16.32V5.76L14.4 6.96L14.88 12L18.24 14.4H5.76L9.12 12L9.6 6.96L7.68 5.76Z" fill="none" stroke="{hex}" stroke-opacity="{a:.3}" stroke-width="1.8" stroke-linejoin="round"/>"#
            )
        };
        let svg = format!(
            r#"<svg width="32" height="32" viewBox="0 0 24 24" xmlns="http://www.w3.org/2000/svg">{body}<line x1="12" y1="14.4" x2="12" y2="21.6" stroke="{hex}" stroke-opacity="{a:.3}" stroke-width="1.9" stroke-linecap="round"/></svg>"#
        );
        let built = Arc::new(Image::from_bytes(ImageFormat::Svg, svg.into_bytes()));
        map.insert((key_rgb, filled), built.clone());
        built
    });
    img(image).size(px(12. * scale)).flex_none()
}
