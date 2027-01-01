use crate::{
    design::{ShellTokens, c, dur_ms, rgb_a},
    domain::{ConnectionState, ProviderCategory, ProviderFilter, ProviderId},
    providers::registry,
    state::{Action, AppState},
    surfaces::readout::provider_mark_for_bg,
    ui::{
        components::{
            BadgeTone, BtnSize, BtnVariant, badge_sm, external_arrow_icon, f_btn, f_card,
            page_title, section_lbl, seg_btn, seg_group, subtitle, toggle_switch,
        },
        shell::ClosingFlags,
    },
};
use gpui::{
    Animation, AnimationExt, AnyElement, Context, FontWeight, Render, Window, div, ease_out_quint,
    prelude::*, px, relative,
};

#[derive(Clone, Copy, Debug)]
struct DragProvider(ProviderId);

thread_local! {
    static ACTIVE_DRAG: std::cell::Cell<Option<ProviderId>> = const { std::cell::Cell::new(None) };
    static FLIP_POS: std::cell::RefCell<std::collections::HashMap<ProviderId, (f32, f32)>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
    static FLIP_ANIM: std::cell::RefCell<std::collections::HashMap<ProviderId, (f32, f32, std::time::Instant)>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

fn wrap_flip(
    id: ProviderId,
    reduced_motion: bool,
    el: gpui::Div,
) -> AnyElement {
    let dur = dur_ms(280, reduced_motion);
    let anim = if reduced_motion {
        None
    } else {
        FLIP_ANIM.with(|m| {
            let mut map = m.borrow_mut();
            if let Some(&(dx, dy, t0)) = map.get(&id) {
                if t0.elapsed() < dur {
                    Some((dx, dy, t0))
                } else {
                    map.remove(&id);
                    None
                }
            } else {
                None
            }
        })
    };
    let probe = gpui::canvas(
        move |b, _, _| {
            let nx = f32::from(b.origin.x);
            let ny = f32::from(b.origin.y);
            let changed = FLIP_POS.with(|p| {
                let mut map = p.borrow_mut();
                if let Some((ox, oy)) = map.insert(id, (nx, ny)) {
                    let dx = ox - nx;
                    let dy = oy - ny;
                    if dx.abs() > 2.0 || dy.abs() > 2.0 {
                        Some((dx, dy))
                    } else {
                        None
                    }
                } else {
                    None
                }
            });
            if let Some((dx, dy)) = changed
                && !reduced_motion
            {
                FLIP_ANIM.with(|m| {
                    m.borrow_mut().insert(id, (dx, dy, std::time::Instant::now()));
                });
                #[cfg(windows)]
                crate::tray::mark_ui_active_ms(320);
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0();

    let wrapped = div().relative().w_full().min_w_0().child(el).child(probe);
    if let Some((dx, dy, t0)) = anim {
        wrapped
            .with_animation(
                gpui::ElementId::Name(format!("flip-{}-{}", id.0, t0.elapsed().as_millis() / 4).into()),
                Animation::new(dur).with_easing(ease_out_quint()),
                move |d_el, d| {
                    let p = 1.0 - d;
                    d_el.ml(px(dx * p)).mt(px(dy * p))
                },
            )
            .into_any_element()
    } else {
        wrapped.into_any_element()
    }
}

struct DragProviderGhost {
    id: ProviderId,
    name: &'static str,
    conn_label: &'static str,
    conn_tone: BadgeTone,
    bar_pct: f32,
    bar_col: u32,
    pct_label: String,
    source_label: &'static str,
    card_w: f32,
    t: ShellTokens,
}

impl Render for DragProviderGhost {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(windows)]
        crate::tray::mark_drag_active_ms(300);
        let t = self.t;
        div()
            .w(px(self.card_w.clamp(300., 460.)))
            .flex()
            .flex_col()
            .gap(px(11.))
            .p(px(15.))
            .rounded(px(8.))
            .bg(c(t.card))
            .border_1()
            .border_color(c(t.accent))
            .shadow_lg()
            .opacity(0.95)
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
                            .child(drag_grip(t))
                            .child(provider_mark_for_bg(self.id, 30., t.is_light()))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_size(px(13.5))
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(c(t.text))
                                            .truncate()
                                            .child(self.name),
                                    )
                                    .child(badge_sm(self.conn_label, self.conn_tone, true, t)),
                            ),
                    )
                    .child(
                        // Static visual replica of the enabled toggle pill
                        div()
                            .w(px(38.))
                            .h(px(20.))
                            .rounded_full()
                            .bg(c(t.accent))
                            .p(px(3.))
                            .flex()
                            .items_center()
                            .justify_end()
                            .child(div().size(px(14.)).rounded_full().bg(c(t.accent_text))),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex_1()
                            .h(px(6.))
                            .rounded_full()
                            .bg(rgb_a(t.text >> 8, 0.14))
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .w(relative(self.bar_pct))
                                    .rounded_full()
                                    .bg(c(self.bar_col)),
                            ),
                    )
                    .child(
                        div()
                            .w(px(34.))
                            .flex()
                            .justify_end()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c(t.text_2))
                            .child(self.pct_label.clone()),
                    ),
            )
            .child(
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
                            .px(px(10.))
                            .py(px(4.))
                            .rounded(px(6.))
                            .bg(c(t.card))
                            .border_1()
                            .border_color(c(t.stroke_strong))
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(c(t.text))
                            .child(format!("{} ▾", self.source_label)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(c(t.text_2))
                            .child("Guide")
                            .child(external_arrow_icon(t.text_2, 11.)),
                    ),
            )
    }
}

fn drag_grip(t: ShellTokens) -> gpui::Div {
    let dot = || div().size(px(2.5)).rounded_full().bg(c(t.text_3));
    div()
        .flex()
        .flex_col()
        .gap(px(2.5))
        .px(px(2.))
        .flex_none()
        .cursor_grab()
        .child(div().flex().gap(px(2.5)).child(dot()).child(dot()))
        .child(div().flex().gap(px(2.5)).child(dot()).child(dot()))
        .child(div().flex().gap(px(2.5)).child(dot()).child(dot()))
}

pub fn render_providers(
    state: &AppState,
    t: ShellTokens,
    closing: &ClosingFlags,
    content_width: f32,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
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

    if !enabled.is_empty() {
        use std::cell::RefCell;
        use std::collections::HashSet;
        thread_local! {
            static SEEN_ENABLED: RefCell<(bool, HashSet<ProviderId>)> =
                RefCell::new((false, HashSet::new()));
        }
        let newly_added: HashSet<ProviderId> = SEEN_ENABLED.with(|c| {
            let mut st = c.borrow_mut();
            let cur: HashSet<ProviderId> = enabled.iter().copied().collect();
            if !st.0 {
                st.0 = true;
                st.1 = cur;
                HashSet::new()
            } else {
                let added: HashSet<ProviderId> = cur.difference(&st.1).copied().collect();
                st.1 = cur;
                added
            }
        });
        let card_w =
            ((content_width - 12. * (enabled_cols - 1) as f32) / enabled_cols as f32).max(300.);
        page = page.child(section_lbl("Enabled", t));
        let mut grid = div().grid().grid_cols(enabled_cols).gap(px(12.)).w_full();
        for &id in &enabled {
            let card = div().w_full().min_w_0().child(render_enabled_card(
                state, id, card_w, t, closing, on_action,
            ));
            if newly_added.contains(&id) {
                grid = grid.child(wrap_flip(
                    id,
                    state.reduced_motion,
                    div().w_full().min_w_0().child(card.with_animation(
                        gpui::ElementId::Name(format!("prov-en-in-{}", id.0).into()),
                        Animation::new(dur_ms(260, state.reduced_motion))
                            .with_easing(ease_out_quint()),
                        |el, d| el.opacity(d),
                    )),
                ));
            } else {
                grid = grid.child(wrap_flip(id, state.reduced_motion, card));
            }
        }
        page = page.child(grid);
    }

    if !available.is_empty() {
        page = page.child(section_lbl("Available", t));
        let mut grid = div().grid().grid_cols(avail_cols).gap(px(12.)).w_full();
        for &id in &available {
            let meta = registry::get(id).meta;
            let cb = on_action.clone();
            grid = grid.child(wrap_flip(
                id,
                state.reduced_motion,
                div().w_full().min_w_0().child(
                    div()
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
                    .hover(move |s| {
                        s.border_color(rgb_a(meta.brand_hex, 0.55))
                            .bg(c(t.card_hover))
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
                    ),
                ),
            ));
        }
        page = page.child(grid);
    }

    page.into_any_element()
}

fn render_enabled_card(
    state: &AppState,
    id: ProviderId,
    card_w: f32,
    t: ShellTokens,
    closing: &ClosingFlags,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let meta = registry::get(id).meta;
    let conn = state.conn(id);
    let q5 = state.quota(id, 0, false);
    let bar_col = match q5.remaining {
        Some(r) if r <= state.alert_threshold => t.err,
        Some(r) if r <= 35 => t.warn,
        _ => t.accent,
    };
    let tone = match conn {
        ConnectionState::Ready => BadgeTone::Ok,
        ConnectionState::SignedOut | ConnectionState::Stale => BadgeTone::Warn,
        ConnectionState::Error | ConnectionState::Outage => BadgeTone::Err,
        ConnectionState::Checking => BadgeTone::Neutral,
    };

    let on_tog = on_action.clone();
    let on_src = on_action.clone();
    let on_guide = on_action.clone();
    let on_dash = on_action.clone();
    let on_act = on_action.clone();
    let on_move_cb = on_action.clone();
    let on_drop_cb = on_action.clone();
    let menu_open = state.open_src_menu == Some(id);
    let menu_closing = !menu_open && closing.src_menu == Some(id);

    let mut foot_right = div().flex().items_center().gap(px(6.)).child(
        f_btn(
            gpui::ElementId::Name(format!("pguide-{}", id.0).into()),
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
                gpui::ElementId::Name(format!("pact-{}", id.0).into()),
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
            gpui::ElementId::Name(format!("pdash-{}", id.0).into()),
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
            gpui::ElementId::Name(format!("psrc-btn-{}", id.0).into()),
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
                    .on_click(move |_, w, cx| cb(Action::PickSource { id, source_idx: si }, w, cx))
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
                    Animation::new(dur_ms(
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

    let bar_pct = f32::from(q5.remaining.unwrap_or(0)) / 100.0;
    let pct_label = q5.fmt_pct(state.show_used);
    let src_label = state.source_label(id);
    let is_dragging_self = ACTIVE_DRAG.with(|c| c.get() == Some(id));
    f_card(t)
        .w_full()
        .id(gpui::ElementId::Name(format!("pcard-drag-{}", id.0).into()))
        .gap(px(11.))
        .p(px(15.))
        .when(is_dragging_self, |d| d.opacity(0.32))
        .hover(move |s| s.border_color(c(t.stroke_strong)).bg(c(t.card_hover)))
        .on_drag(DragProvider(id), {
            let pct_label = pct_label.clone();
            move |_, _, _, cx| {
                ACTIVE_DRAG.with(|c| c.set(Some(id)));
                #[cfg(windows)]
                crate::tray::mark_drag_active_ms(300);
                let pct_label = pct_label.clone();
                cx.new(|_| DragProviderGhost {
                    id,
                    name: meta.name,
                    conn_label: conn.label(),
                    conn_tone: tone,
                    bar_pct,
                    bar_col,
                    pct_label,
                    source_label: src_label,
                    card_w,
                    t,
                })
            }
        })
        .drag_over::<DragProvider>(move |style, _, _, _| {
            style.border_color(c(t.accent)).bg(c(t.accent_soft))
        })
        .on_drag_move::<DragProvider>(move |ev, w, cx| {
            let from = ev.drag(cx).0;
            ACTIVE_DRAG.with(|c| c.set(Some(from)));
            if from != id && ev.bounds.contains(&ev.event.position) {
                on_move_cb(Action::ReorderProvider { from, to: id }, w, cx);
            }
        })
        .on_drop(move |drag: &DragProvider, w, cx| {
            ACTIVE_DRAG.with(|c| c.set(None));
            if drag.0 != id {
                on_drop_cb(
                    Action::ReorderProvider {
                        from: drag.0,
                        to: id,
                    },
                    w,
                    cx,
                );
            }
        })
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
                        .child(drag_grip(t))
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
                                        .child(badge_sm(meta.category.label(), BadgeTone::Neutral, false, t)),
                                ),
                        ),
                )
                .child(
                    toggle_switch(
                        gpui::ElementId::Name(format!("ptog-on-{}", id.0).into()),
                        true,
                        state.reduced_motion,
                        t,
                    )
                    .on_click(move |_, w, cx| on_tog(Action::ToggleProvider(id), w, cx)),
                ),
        )
        .child({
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
                                        .child(
                                            div()
                                                .text_color(c(t.text_3))
                                                .child(q.reset.unwrap_or("—")),
                                        )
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
            meters
        })
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .pt(px(8.))
                .border_t_1()
                .border_color(c(t.stroke))
                .child(src_area)
                .child(foot_right),
        )
        .into_any_element()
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
