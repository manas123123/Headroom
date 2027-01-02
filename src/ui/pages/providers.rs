use crate::{
    design::{ShellTokens, c, rgb_a},
    domain::{ConnectionState, ProviderCategory, ProviderFilter, ProviderId},
    providers::registry,
    state::{Action, AppState},
    surfaces::readout::provider_mark_for_bg,
    ui::{
        components::{
            BadgeTone, BtnSize, BtnVariant, badge_sm, external_arrow_icon, f_btn, f_card,
            page_title, section_lbl, seg_btn, seg_group, subtitle, toggle_switch,
        },
        drag_flip::{
            DragFlipController, GhostRenderInfo, PlaceholderState, drag_event_layer,
            flip_container, flip_slot,
        },
        shell::ClosingFlags,
    },
};
use gpui::{
    Animation, AnimationExt, AnyElement, FontWeight, MouseButton, ScrollHandle, div,
    ease_out_quint, point, prelude::*, px, relative,
};

fn drag_grip(t: ShellTokens, opacity_val: f32) -> gpui::Div {
    let dot = || div().size(px(2.5)).rounded_full().bg(c(t.text_3));
    div()
        .flex()
        .flex_col()
        .gap(px(2.5))
        .px(px(2.))
        .flex_none()
        .opacity(opacity_val)
        .child(div().flex().gap(px(2.5)).child(dot()).child(dot()))
        .child(div().flex().gap(px(2.5)).child(dot()).child(dot()))
        .child(div().flex().gap(px(2.5)).child(dot()).child(dot()))
}

fn lerp_rgb_rgba(from_rgba: u32, to_rgba: u32, t: f32) -> gpui::Rgba {
    let t = t.clamp(0.0, 1.0);
    let ch = |a: u32, b: u32, shift: u32| -> u8 {
        let av = ((a >> shift) & 0xff) as f32;
        let bv = ((b >> shift) & 0xff) as f32;
        (av + (bv - av) * t).round().clamp(0.0, 255.0) as u8
    };
    let r = u32::from(ch(from_rgba, to_rgba, 24));
    let g = u32::from(ch(from_rgba, to_rgba, 16));
    let b = u32::from(ch(from_rgba, to_rgba, 8));
    let a = u32::from(ch(from_rgba, to_rgba, 0));
    gpui::rgba((r << 24) | (g << 16) | (b << 8) | a)
}

/// Floating elevated ghost replica matching HTML `.prov-drag-ghost`, rendered at root level.
pub fn render_provider_drag_ghost(
    state: &AppState,
    info: GhostRenderInfo,
    t: ShellTokens,
) -> AnyElement {
    let id = ProviderId(info.key);
    let e = info.elevation.clamp(0.0, 1.0);
    let border_col = lerp_rgb_rgba(t.stroke, t.accent, e);
    let shadow_y = 3.0 + 17.0 * e;
    let shadow_blur = 8.0 + 26.0 * e;
    let shadow_alpha = 0.40 + 0.12 * e;
    let mut shadows = vec![gpui::BoxShadow {
        color: rgb_a(0x0000_00, shadow_alpha).into(),
        offset: point(px(0.), px(shadow_y)),
        blur_radius: px(shadow_blur),
        spread_radius: px(0.),
    }];
    if e > 0.02 {
        shadows.push(gpui::BoxShadow {
            color: rgb_a(t.accent >> 8, 0.90 * e).into(),
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(1.0 * e),
        });
    }
    let noop = |_: Action, _: &mut gpui::Window, _: &mut gpui::App| {};
    let inner = render_enabled_card_inner(
        state,
        id,
        t,
        &ClosingFlags::default(),
        false,
        &noop,
    );
    div()
        .absolute()
        .left(px(f32::from(info.origin.x)))
        .top(px(f32::from(info.origin.y)))
        .w(px(f32::from(info.size.width).max(260.)))
        .flex()
        .flex_col()
        .gap(px(11.))
        .p(px(15.))
        .rounded(px(12.))
        .bg(c(t.card))
        .border_1()
        .border_color(border_col)
        .shadow(shadows)
        .opacity(1.0 - 0.04 * e)
        .child(inner)
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
pub fn render_providers(
    state: &AppState,
    t: ShellTokens,
    closing: &ClosingFlags,
    content_width: f32,
    drag: &DragFlipController,
    scroll_handle: &ScrollHandle,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
    on_drop_commit: impl Fn(&mut gpui::Window, &mut gpui::App) + 'static + Clone,
) -> AnyElement {
    let enabled_cols = if content_width >= 1240. {
        3
    } else if content_width >= 680. {
        2
    } else {
        1
    };
    let avail_cols = if content_width >= 1320. {
        4
    } else if content_width >= 900. {
        3
    } else if content_width >= 560. {
        2
    } else {
        1
    };
    let mut filter_bar = seg_group(t);
    for f in ProviderFilter::ALL {
        let cb = on_action.clone();
        filter_bar = filter_bar.child(
            seg_btn(
                gpui::ElementId::Name(format!("pf-{}", f.label()).into()),
                f.label(),
                state.prov_filter == f,
                t,
            )
            .on_click(move |_, w, cx| cb(Action::SetProviderFilter(f), w, cx)),
        );
    }

    let query_lower = state.prov_query.trim().to_lowercase();
    let matches = |id: ProviderId| -> bool {
        let meta = registry::get(id).meta;
        if !query_lower.is_empty()
            && !meta.name.to_lowercase().contains(&query_lower)
            && !meta.short.to_lowercase().contains(&query_lower)
            && !meta.category.label().to_lowercase().contains(&query_lower)
        {
            return false;
        }
        let is_on = state.is_enabled(id);
        match state.prov_filter {
            ProviderFilter::All => true,
            ProviderFilter::Enabled => is_on,
            ProviderFilter::Available => !is_on,
            ProviderFilter::Ide => meta.category == ProviderCategory::Ide,
            ProviderFilter::Cli => meta.category == ProviderCategory::Cli,
            ProviderFilter::Web => meta.category == ProviderCategory::Web,
            ProviderFilter::Api => meta.category == ProviderCategory::Api,
        }
    };

    let enabled: Vec<ProviderId> = state
        .active_providers()
        .iter()
        .copied()
        .filter(|&id| matches(id))
        .collect();
    let enabled_order_keys: Vec<usize> = state
        .active_providers()
        .iter()
        .map(|id| id.0)
        .collect();
    let available: Vec<ProviderId> = registry::all_ids()
        .into_iter()
        .filter(|&id| !state.is_enabled(id) && matches(id))
        .collect();

    let on_sf = on_action.clone();
    let on_sclear = on_action.clone();
    let search_focused = state.prov_search_focused;
    let search_text = if state.prov_query.is_empty() {
        if search_focused {
            "Type to filter…".to_string()
        } else {
            "Search providers…".to_string()
        }
    } else if search_focused {
        format!("{}|", state.prov_query)
    } else {
        state.prov_query.clone()
    };
    let search_box = div()
        .id("prov-search")
        .min_w(px(190.))
        .h(px(30.))
        .px(px(10.))
        .rounded(px(6.))
        .bg(c(t.card))
        .border_1()
        .border_color(c(if search_focused { t.accent } else { t.stroke }))
        .flex()
        .items_center()
        .justify_between()
        .gap(px(6.))
        .text_size(px(12.))
        .text_color(c(if state.prov_query.is_empty() {
            t.text_3
        } else {
            t.text
        }))
        .cursor_pointer()
        .hover(move |s| {
            s.border_color(c(if search_focused {
                t.accent
            } else {
                t.stroke_strong
            }))
        })
        .on_click(move |_, w, cx| on_sf(Action::SetProviderSearchFocused(!search_focused), w, cx))
        .child(search_text)
        .when(!state.prov_query.is_empty(), |d| {
            d.child(
                div()
                    .id("prov-search-clear")
                    .text_color(c(t.text_3))
                    .cursor_pointer()
                    .on_click(move |_, w, cx| on_sclear(Action::ClearProviderSearch, w, cx))
                    .child("✕"),
            )
        });

    let mut page = div()
        .flex()
        .flex_col()
        .gap(px(18.))
        .child(page_title("Providers", t))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .child(subtitle(
                    "Enable providers, pick auth sources, and reorder priority.",
                    t,
                ))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(8.))
                        .child(search_box)
                        .child(filter_bar),
                ),
        );

    if enabled.is_empty() && available.is_empty() {
        let cb = on_action.clone();
        return page
            .child(
                f_card(t)
                    .items_center()
                    .py(px(34.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c(t.text))
                            .child("No matching providers"),
                    )
                    .child(
                        f_btn(
                            "pf-reset",
                            "Reset filters",
                            BtnVariant::Default,
                            BtnSize::Sm,
                            t,
                        )
                        .on_click(move |_, w, cx| cb(Action::ResetProviderFilters, w, cx)),
                    ),
            )
            .into_any_element();
    }

    let any_dragging = drag.is_dragging();
    let mut grid_slot = div().flex().flex_col().gap(px(20.)).w_full();

    if !enabled.is_empty() {
        let mut grid = div().grid().grid_cols(enabled_cols).gap(px(12.)).w_full();
        for &id in &enabled {
            let ph = drag.placeholder_state(id.0);
            let card_el = render_enabled_card(
                state,
                id,
                t,
                closing,
                drag,
                ph,
                any_dragging,
                &enabled_order_keys,
                on_action,
            );
            grid = grid.child(flip_slot(drag.clone(), id.0, true, card_el));
        }
        grid_slot = grid_slot.child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(section_lbl("Enabled", t))
                .child(grid),
        );
    }

    if !available.is_empty() {
        let mut grid = div().grid().grid_cols(avail_cols).gap(px(12.)).w_full();
        for &id in &available {
            let meta = registry::get(id).meta;
            let cb = on_action.clone();
            let tile = div()
                .id(gpui::ElementId::Name(format!("pavail-{}", id.0).into()))
                .w_full()
                .min_w_0()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .p(px(14.))
                .rounded(px(12.))
                .bg(c(t.card))
                .border_1()
                .border_color(c(t.stroke))
                .shadow(crate::design::card_shadows(t))
                .cursor_pointer()
                .when(!any_dragging, |d| {
                    d.hover(move |s| {
                        s.border_color(rgb_a(meta.brand_hex, 0.55))
                            .bg(c(t.card_hover))
                    })
                })
                .on_click(move |_, w, cx| cb(Action::ToggleProvider(id), w, cx))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .min_w_0()
                        .child(provider_logo_tile(id, 34., t))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .min_w_0()
                                .child(
                                    div()
                                        .text_size(px(13.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(c(t.text))
                                        .truncate()
                                        .child(meta.name),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(c(t.text_3))
                                        .child(meta.category.label()),
                                ),
                        ),
                )
                .child(
                    div()
                        .px(px(10.))
                        .py(px(4.))
                        .rounded_full()
                        .bg(rgb_a(t.text >> 8, 0.08))
                        .border_1()
                        .border_color(c(t.stroke_strong))
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .whitespace_nowrap()
                        .child("+ Add"),
                );
            grid = grid.child(flip_slot(drag.clone(), id.0, false, tile));
        }
        grid_slot = grid_slot.child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(section_lbl("Available", t))
                .child(grid),
        );
    }

    page = page.child(flip_container(
        drag.clone(),
        scroll_handle.clone(),
        state.reduced_motion,
        grid_slot,
    ));

    let on_start = {
        let cb = on_action.clone();
        move |w: &mut gpui::Window, cx: &mut gpui::App| {
            cb(Action::CloseSourceMenu, w, cx);
        }
    };
    let on_reorder = {
        let cb = on_action.clone();
        move |from: usize, to: usize, w: &mut gpui::Window, cx: &mut gpui::App| {
            cb(
                Action::ReorderProvider {
                    from: ProviderId(from),
                    to: ProviderId(to),
                },
                w,
                cx,
            );
        }
    };
    let on_cancel = {
        let cb = on_action.clone();
        move |orig: Vec<usize>, w: &mut gpui::Window, cx: &mut gpui::App| {
            let order: Vec<ProviderId> = orig.into_iter().map(ProviderId).collect();
            cb(Action::RestoreProviderOrder(order), w, cx);
        }
    };

    drag_event_layer(drag.clone(), on_start, on_reorder, on_drop_commit, on_cancel, page)
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn render_enabled_card(
    state: &AppState,
    id: ProviderId,
    t: ShellTokens,
    closing: &ClosingFlags,
    drag: &DragFlipController,
    placeholder: PlaceholderState,
    any_dragging: bool,
    enabled_order_keys: &[usize],
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let drag_down = drag.clone();
    let order_keys = enabled_order_keys.to_vec();
    let is_normal = placeholder == PlaceholderState::None;

    let mut card = f_card(t)
        .w_full()
        .min_w_0()
        .id(gpui::ElementId::Name(format!("pcard-drag-{}", id.0).into()))
        .gap(px(11.))
        .p(px(15.))
        .cursor_grab()
        .when(any_dragging, |d| d.cursor_grabbing());

    card = match placeholder {
        PlaceholderState::DraggingSlot => card
            .opacity(0.42)
            .border_color(rgb_a(t.accent >> 8, 0.42))
            .bg(rgb_a(t.accent >> 8, 0.035)),
        PlaceholderState::SettlingHidden => card.opacity(0.0),
        PlaceholderState::None => card,
    };

    if is_normal && !any_dragging {
        card = card.hover(move |s| s.border_color(c(t.stroke_strong)).bg(c(t.card_hover)));
    }

    card.on_mouse_down(MouseButton::Left, move |ev, w, _cx| {
        drag_down.begin_pending(id.0, ev.position, order_keys.clone());
        w.refresh();
    })
    .child(render_enabled_card_inner(
        state, id, t, closing, true, on_action,
    ))
    .into_any_element()
}

fn render_enabled_card_inner(
    state: &AppState,
    id: ProviderId,
    t: ShellTokens,
    closing: &ClosingFlags,
    interactive: bool,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> gpui::Div {
    let meta = registry::get(id).meta;
    let conn = state.conn(id);
    let tone = match conn {
        ConnectionState::Ready => BadgeTone::Ok,
        ConnectionState::SignedOut | ConnectionState::Stale => BadgeTone::Warn,
        ConnectionState::Error | ConnectionState::Outage => BadgeTone::Err,
        ConnectionState::Checking => BadgeTone::Neutral,
    };
    let id_pfx = if interactive { "p" } else { "pg" };

    let header_right: AnyElement = if interactive {
        let on_tog = on_action.clone();
        div()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                toggle_switch(
                    gpui::ElementId::Name(format!("{id_pfx}tog-on-{}", id.0).into()),
                    true,
                    state.reduced_motion,
                    t,
                )
                .on_click(move |_, w, cx| on_tog(Action::ToggleProvider(id), w, cx)),
            )
            .into_any_element()
    } else {
        // Static replica of the enabled toggle pill for the floating drag ghost.
        div()
            .w(px(38.))
            .h(px(20.))
            .rounded_full()
            .bg(c(t.accent))
            .p(px(3.))
            .flex()
            .items_center()
            .justify_end()
            .child(div().size(px(14.)).rounded_full().bg(c(t.accent_text)))
            .into_any_element()
    };

    let mut meters = div().flex().flex_col().gap(px(8.));
    for (wi, lbl) in [(0usize, "5h"), (1usize, "Weekly")] {
        let q = state.quota(id, wi, false);
        let alert_lim = if wi == 0 {
            state.alert_5h_pct
        } else {
            state.alert_wk_pct
        };
        let fill_col = match q.remaining {
            Some(r) if r <= alert_lim => t.err,
            Some(r) if r <= 35 => t.warn,
            _ => t.accent,
        };
        meters = meters.child(
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(px(11.))
                        .child(div().text_color(c(t.text_2)).child(lbl))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(div().text_color(c(t.text_3)).child(q.reset.unwrap_or("—")))
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(c(t.text))
                                        .child(q.fmt_pct(state.show_used)),
                                ),
                        ),
                )
                .child(
                    div()
                        .relative()
                        .w_full()
                        .h(px(5.))
                        .rounded_full()
                        .bg(rgb_a(t.text >> 8, 0.12))
                        .overflow_hidden()
                        .child(
                            div()
                                .absolute()
                                .left_0()
                                .top_0()
                                .bottom_0()
                                .w(relative(f32::from(q.remaining.unwrap_or(0)) / 100.0))
                                .rounded_full()
                                .bg(c(fill_col)),
                        ),
                ),
        );
    }

    let footer: AnyElement = if interactive {
        let on_src = on_action.clone();
        let on_guide = on_action.clone();
        let on_dash = on_action.clone();
        let on_act = on_action.clone();
        let menu_open = state.open_src_menu == Some(id);
        let menu_closing = !menu_open && closing.src_menu == Some(id);

        let mut foot_right = div().flex().items_center().gap(px(6.)).child(
            f_btn(
                gpui::ElementId::Name(format!("{id_pfx}guide-{}", id.0).into()),
                "Guide",
                BtnVariant::Default,
                BtnSize::Sm,
                t,
            )
            .on_click(move |_, w, cx| on_guide(Action::OpenAuthGuide(id), w, cx)),
        );
        if let Some(act_lbl) = conn.action_label() {
            let var = if matches!(conn, ConnectionState::SignedOut | ConnectionState::Error) {
                BtnVariant::Accent
            } else {
                BtnVariant::Default
            };
            foot_right = foot_right.child(
                f_btn(
                    gpui::ElementId::Name(format!("{id_pfx}act-{}", id.0).into()),
                    act_lbl,
                    var,
                    BtnSize::Sm,
                    t,
                )
                .on_click(move |_, w, cx| on_act(Action::ProviderAction(id), w, cx)),
            );
        }
        foot_right = foot_right.child(
            f_btn(
                gpui::ElementId::Name(format!("{id_pfx}dash-{}", id.0).into()),
                "",
                BtnVariant::Default,
                BtnSize::Sm,
                t,
            )
            .px(px(7.))
            .child(external_arrow_icon(t.text_2, 12.))
            .on_click(move |_, w, cx| on_dash(Action::OpenDashboard(id), w, cx)),
        );

        let mut src_area = div().relative().child(
            f_btn(
                gpui::ElementId::Name(format!("{id_pfx}src-btn-{}", id.0).into()),
                format!("{} ▾", state.source_label(id)),
                BtnVariant::Default,
                BtnSize::Sm,
                t,
            )
            .on_click(move |_, w, cx| on_src(Action::ToggleSourceMenu(id), w, cx)),
        );
        if menu_open || menu_closing {
            let mut menu = div()
                .absolute()
                .top(px(30.))
                .left_0()
                .min_w(px(148.))
                .p(px(4.))
                .rounded(px(7.))
                .bg(c(t.card_solid))
                .border_1()
                .border_color(c(t.stroke_strong))
                .shadow_lg()
                .occlude()
                .flex()
                .flex_col()
                .gap(px(1.));
            let cur_idx = state.sources[id.0];
            for (si, &src) in meta.sources.iter().enumerate() {
                let cb = on_action.clone();
                let active = si == cur_idx;
                menu = menu.child(
                    div()
                        .id(gpui::ElementId::Name(
                            format!("psrc-opt-{}-{si}", id.0).into(),
                        ))
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(8.))
                        .py(px(5.))
                        .rounded(px(5.))
                        .text_size(px(11.5))
                        .cursor_pointer()
                        .when(active, |d| d.bg(c(t.accent_soft)).text_color(c(t.text)))
                        .when(!active, |d| d.text_color(c(t.text_2)))
                        .hover(move |s| s.bg(c(t.card_hover)).text_color(c(t.text)))
                        .on_click(move |_, w, cx| {
                            cb(Action::PickSource { id, source_idx: si }, w, cx)
                        })
                        .child(src)
                        .when(active, |d| {
                            d.child(div().text_color(c(t.accent)).child("✓"))
                        }),
                );
            }
            src_area = src_area.child(
                gpui::deferred(
                    menu.with_animation(
                        gpui::ElementId::Name(
                            format!(
                                "{}-{}",
                                if menu_closing {
                                    "psrc-unbloom"
                                } else {
                                    "psrc-bloom"
                                },
                                id.0
                            )
                            .into(),
                        ),
                        Animation::new(crate::design::dur_ms(
                            if menu_closing { 140 } else { 150 },
                            state.reduced_motion,
                        ))
                        .with_easing(ease_out_quint()),
                        move |el, d| {
                            let p = if menu_closing { d } else { 1.0 - d };
                            el.opacity(1.0 - p).mt(px(-4. * p))
                        },
                    ),
                )
                .with_priority(10),
            );
        }

        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .pt(px(8.))
            .border_t_1()
            .border_color(c(t.stroke))
            .child(
                div()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(src_area),
            )
            .child(
                div()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(foot_right),
            )
            .into_any_element()
    } else {
        // Static footer replica for the floating drag ghost.
        let mut right = div().flex().items_center().gap(px(6.)).child(
            div()
                .h(px(26.))
                .px(px(10.))
                .rounded(px(6.))
                .bg(c(t.card))
                .border_1()
                .border_color(c(t.stroke_strong))
                .flex()
                .items_center()
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(c(t.text))
                .child("Guide"),
        );
        if let Some(act_lbl) = conn.action_label() {
            let is_acc = matches!(conn, ConnectionState::SignedOut | ConnectionState::Error);
            right = right.child(
                div()
                    .h(px(26.))
                    .px(px(10.))
                    .rounded(px(6.))
                    .bg(c(if is_acc { t.accent } else { t.card }))
                    .border_1()
                    .border_color(c(if is_acc { t.accent } else { t.stroke_strong }))
                    .flex()
                    .items_center()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c(if is_acc { t.accent_text } else { t.text }))
                    .child(act_lbl),
            );
        }
        right = right.child(
            div()
                .h(px(26.))
                .px(px(7.))
                .rounded(px(6.))
                .bg(c(t.card))
                .border_1()
                .border_color(c(t.stroke_strong))
                .flex()
                .items_center()
                .child(external_arrow_icon(t.text_2, 12.)),
        );
        div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .pt(px(8.))
            .border_t_1()
            .border_color(c(t.stroke))
            .child(
                div()
                    .h(px(26.))
                    .px(px(10.))
                    .rounded(px(6.))
                    .bg(c(t.card))
                    .border_1()
                    .border_color(c(t.stroke_strong))
                    .flex()
                    .items_center()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(c(t.text))
                    .child(format!("{} ▾", state.source_label(id))),
            )
            .child(right)
            .into_any_element()
    };

    div()
        .flex()
        .flex_col()
        .gap(px(11.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .min_w_0()
                        .child(drag_grip(t, if interactive { 0.35 } else { 0.90 }))
                        .child(provider_logo_tile(id, 38., t))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(3.))
                                .min_w_0()
                                .child(
                                    div()
                                        .text_size(px(13.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(c(t.text))
                                        .truncate()
                                        .child(meta.name),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(5.))
                                        .child(badge_sm(conn.label(), tone, true, t))
                                        .child(badge_sm(
                                            meta.category.label(),
                                            BadgeTone::Neutral,
                                            false,
                                            t,
                                        )),
                                ),
                        ),
                )
                .child(header_right),
        )
        .child(meters)
        .child(footer)
}

fn provider_logo_tile(id: ProviderId, size_px: f32, t: ShellTokens) -> gpui::Div {
    let (bg, light_icon) = match id.0 {
        0 | 1 => (0xffff_ffff, true),
        5 => (0x0000_00ff, false),
        7 => (0x0b12_15ff, false),
        _ => (0x1818_1bff, false),
    };
    div()
        .size(px(size_px))
        .flex_none()
        .rounded(px((size_px * 0.26).round()))
        .bg(c(bg))
        .border_1()
        .border_color(if light_icon {
            rgb_a(0xffffff, 0.22)
        } else {
            c(t.stroke_strong)
        })
        .flex()
        .items_center()
        .justify_center()
        .child(provider_mark_for_bg(id, (size_px * 0.56).round(), light_icon))
}
