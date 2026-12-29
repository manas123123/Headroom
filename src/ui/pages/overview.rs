use crate::{
    analytics::overview_history,
    design::{ShellTokens, c, rgb_a},
    domain::{InsightsRange, PaceKind, Page},
    providers::{provider_color, registry},
    state::{Action, AppState},
    surfaces::{
        popup::{PopupOpts, render_popup},
        readout::{provider_mark_for_bg, render_readout},
    },
    ui::components::{
        BadgeTone, BtnSize, BtnVariant, badge_sm, external_arrow_icon, f_btn, f_card, page_title,
        paint_polyline, rgba_from_rgb, ring_gauge_el, section_lbl, seg_btn, seg_group, subtitle,
        zebra_well,
    },
};
use gpui::{AnyElement, FontWeight, canvas, div, prelude::*, px, relative, rgb};

pub fn render_overview(
    state: &AppState,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let ids = state.active_providers();
    let total_resets: u32 = ids
        .iter()
        .filter_map(|&id| state.resets_avail(id, false))
        .sum();
    let total_credits: u32 = ids.iter().filter_map(|&id| state.credits(id, false)).sum();
    let mut sub = format!(
        "{} active · refreshes every {}",
        ids.len(),
        state.refresh_label()
    );
    if total_resets > 0 {
        sub.push_str(&format!(" · ↻ {total_resets} resets"));
    }
    if total_credits > 0 {
        sub.push_str(&format!(" · {total_credits} credits"));
    }

    let on_hot = on_action.clone();
    let on_pop = on_action.clone();

    let header = div()
        .flex()
        .flex_wrap()
        .items_end()
        .justify_between()
        .gap(px(12.))
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(page_title("Overview", t))
                .child(subtitle(sub, t)),
        )
        .child(
            div()
                .flex()
                .gap(px(8.))
                .child(
                    f_btn(
                        "ov-test-hot",
                        "Test notch",
                        BtnVariant::Default,
                        BtnSize::Md,
                        t,
                    )
                    .on_click(move |_, w, cx| on_hot(Action::TestNotch, w, cx)),
                )
                .child(
                    f_btn(
                        "ov-float-pop",
                        "Float popup",
                        BtnVariant::Default,
                        BtnSize::Md,
                        t,
                    )
                    .on_click(move |_, w, cx| on_pop(Action::TogglePopup, w, cx)),
                ),
        );

    let mut page = div().flex().flex_col().gap(px(20.)).child(header);

    if ids.is_empty() {
        let on_browse = on_action.clone();
        return page
            .child(
                f_card(t)
                    .items_center()
                    .py(px(38.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c(t.text))
                            .child("No providers enabled"),
                    )
                    .child(subtitle(
                        "Enable at least one provider to track live quotas, resets, and history.",
                        t,
                    ))
                    .child(
                        f_btn(
                            "ov-browse",
                            "Browse providers",
                            BtnVariant::Accent,
                            BtnSize::Md,
                            t,
                        )
                        .on_click(move |_, w, cx| {
                            on_browse(Action::Navigate(Page::Providers), w, cx)
                        }),
                    ),
            )
            .into_any_element();
    }

    // KPI computations
    let mut all_qs = Vec::new();
    let mut q5_rems = Vec::new();
    for &id in ids {
        let q0 = state.quota(id, 0, false);
        let q1 = state.quota(id, 1, false);
        if let Some(r) = q0.remaining {
            q5_rems.push(r);
            all_qs.push((id, 0usize, q0, r));
        }
        if let Some(r) = q1.remaining {
            all_qs.push((id, 1usize, q1, r));
        }
    }
    let avg5: u8 = if q5_rems.is_empty() {
        0
    } else {
        (q5_rems.iter().map(|&r| u32::from(r)).sum::<u32>() / q5_rems.len() as u32) as u8
    };
    let lowest = all_qs.iter().min_by_key(|x| x.3).copied();
    let names_csv = ids
        .iter()
        .map(|&id| registry::get(id).meta.short)
        .collect::<Vec<_>>()
        .join(", ");

    let avg_col = if avg5 <= state.alert_threshold {
        t.err
    } else if avg5 <= 35 {
        t.warn
    } else {
        t.accent
    };
    let avg_frac = f32::from(avg5) / 100.0;
    let avg_trk = rgba_from_rgb(t.text >> 8, 0.14);

    let kpi_strip = div()
        .flex()
        .gap(px(12.))
        .w_full()
        .child(kpi_card(
            "ov-kpi-providers",
            "PROVIDERS",
            Some(badge_sm("Live", BadgeTone::Ok, true, t)),
            div()
                .flex()
                .items_baseline()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(px(23.))
                        .font_weight(FontWeight::BOLD)
                        .child(format!("{}", ids.len())),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .text_color(c(t.text_3))
                        .child(format!("/ {}", registry::PROVIDER_COUNT)),
                ),
            names_csv,
            t,
        ))
        .child(kpi_card(
            "ov-kpi-avg5",
            "AVG 5H HEADROOM",
            None,
            div()
                .flex()
                .items_center()
                .gap(px(9.))
                .child(ring_gauge_el(avg_frac, 30., 3.2, avg_trk, avg_col))
                .child(
                    div()
                        .text_size(px(23.))
                        .font_weight(FontWeight::BOLD)
                        .child(format!("{avg5}%")),
                ),
            format!(
                "{} active window{}",
                q5_rems.len(),
                if q5_rems.len() == 1 { "" } else { "s" }
            ),
            t,
        ))
        .child(kpi_card(
            "ov-kpi-tight",
            "TIGHTEST QUOTA",
            lowest
                .filter(|x| x.3 <= state.alert_threshold)
                .map(|_| badge_sm("Alert", BadgeTone::Err, false, t)),
            div()
                .text_size(px(23.))
                .font_weight(FontWeight::BOLD)
                .text_color(c(match lowest {
                    Some(x) if x.3 <= state.alert_threshold => t.err,
                    Some(x) if x.3 <= 35 => t.warn,
                    _ => t.text,
                }))
                .child(lowest.map_or("—".to_string(), |x| format!("{}%", x.3))),
            lowest.map_or("No active readings".to_string(), |x| {
                format!(
                    "{} · {}",
                    registry::get(x.0).meta.short,
                    if x.1 == 1 { "Weekly" } else { "5h limit" }
                )
            }),
            t,
        ))
        .child(kpi_card(
            "ov-kpi-reset",
            "NEXT RESET",
            None,
            div()
                .text_size(px(22.))
                .font_weight(FontWeight::BOLD)
                .child(lowest.map_or("—".to_string(), |x| x.2.fmt_reset(state.show_clock))),
            lowest.map_or("Waiting for data".to_string(), |x| {
                format!(
                    "{} · {}",
                    registry::get(x.0).meta.short,
                    if x.1 == 1 { "Weekly" } else { "5h limit" }
                )
            }),
            t,
        ));

    page = page.child(kpi_strip);

    // Live App Surfaces Bento (Popup Card left, Taskbar Readout + Hot Corner stacked right)
    let on_studio1 = on_action.clone();
    let on_studio2 = on_action.clone();
    let on_settings = on_action.clone();
    let bento = div()
        .flex()
        .gap(px(12.))
        .w_full()
        .child(
            f_card(t)
                .id("ov-bento-popup")
                .flex_1()
                .min_w_0()
                .gap(px(10.))
                .p(px(14.))
                .hover(move |s| s.border_color(c(t.stroke_strong)).bg(c(t.card_hover)))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(px(12.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text_2))
                        .child(format!("Popup Card · {}", state.skin.name()))
                        .child(
                            f_btn(
                                "ov-to-studio",
                                "Studio →",
                                BtnVariant::Ghost,
                                BtnSize::Sm,
                                t,
                            )
                            .on_click(move |_, w, cx| {
                                on_studio1(Action::Navigate(Page::Studio), w, cx)
                            }),
                        ),
                )
                .child(
                    zebra_well(t)
                        .flex_1()
                        .min_h(px(190.))
                        .p(px(12.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .overflow_hidden()
                        .child(render_popup(
                            state,
                            PopupOpts {
                                skin: state.skin,
                                live: true,
                                interactive: false,
                                fillets: None,
                                external_fillets: false,
                                scaled: false,
                                id_prefix: "ov-prev",
                                max_width: Some(292.),
                                fill_window: false,
                            },
                            on_action.clone(),
                        )),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(12.))
                .child(
                    f_card(t)
                        .id("ov-bento-readout")
                        .flex_1()
                        .gap(px(10.))
                        .p(px(14.))
                        .hover(move |s| s.border_color(c(t.stroke_strong)).bg(c(t.card_hover)))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c(t.text_2))
                                .child(format!("Taskbar Readout · {}", state.readout.name()))
                                .child(
                                    f_btn(
                                        "ov-edit-rd",
                                        "Edit →",
                                        BtnVariant::Ghost,
                                        BtnSize::Sm,
                                        t,
                                    )
                                    .on_click(
                                        move |_, w, cx| {
                                            on_studio2(Action::Navigate(Page::Studio), w, cx)
                                        },
                                    ),
                                ),
                        )
                        .child(
                            zebra_well(t)
                                .flex_1()
                                .min_h(px(76.))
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
                                .child(if state.tray_only {
                                    "Tray only"
                                } else {
                                    "Pinned taskbar"
                                })
                                .child(if state.hover_open {
                                    "Hover to open"
                                } else {
                                    "Click to open"
                                }),
                        ),
                )
                .child(
                    f_card(t)
                        .id("ov-bento-hotcorner")
                        .flex_1()
                        .gap(px(10.))
                        .p(px(14.))
                        .hover(move |s| s.border_color(c(t.stroke_strong)).bg(c(t.card_hover)))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c(t.text_2))
                                .child(format!("Hot Corner · {}", state.hot_position.label()))
                                .child(
                                    f_btn(
                                        "ov-cfg-hot",
                                        "Configure →",
                                        BtnVariant::Ghost,
                                        BtnSize::Sm,
                                        t,
                                    )
                                    .on_click(
                                        move |_, w, cx| {
                                            on_settings(Action::Navigate(Page::Settings), w, cx)
                                        },
                                    ),
                                ),
                        )
                        .child(
                            zebra_well(t)
                                .flex_1()
                                .min_h(px(96.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(mini_monitor_preview(
                                    state.hot_enabled,
                                    state.hot_position,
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
                                    "Turn on in Settings".to_string()
                                })
                                .child(if state.second_display {
                                    "Secondary display"
                                } else {
                                    "Primary display"
                                }),
                        ),
                ),
        );
    page = page.child(bento);

    // Active Windows grid
    page = page.child(section_lbl("Active Windows", t));
    let mut win_grid = div().flex().flex_col().gap(px(14.));
    for pair in ids.chunks(2) {
        let mut row_el = div().flex().gap(px(14.)).w_full();
        for &id in pair {
            let meta = registry::get(id).meta;
            let conn = state.conn(id);
            let cr = state.credits(id, false);
            let tone = match conn {
                crate::domain::ConnectionState::Ready => BadgeTone::Ok,
                crate::domain::ConnectionState::SignedOut
                | crate::domain::ConnectionState::Stale => BadgeTone::Warn,
                crate::domain::ConnectionState::Error | crate::domain::ConnectionState::Outage => {
                    BadgeTone::Err
                }
                crate::domain::ConnectionState::Checking => BadgeTone::Neutral,
            };
            let on_dash = on_action.clone();
            let on_prov_act = on_action.clone();
            let mut card_actions = div().flex().items_center().gap(px(6.));
            if let Some(act_lbl) = conn.action_label() {
                let var = if matches!(
                    conn,
                    crate::domain::ConnectionState::SignedOut
                        | crate::domain::ConnectionState::Error
                ) {
                    BtnVariant::Accent
                } else {
                    BtnVariant::Default
                };
                card_actions = card_actions.child(
                    f_btn(
                        gpui::ElementId::Name(format!("ov-pact-{}", id.0).into()),
                        act_lbl,
                        var,
                        BtnSize::Sm,
                        t,
                    )
                    .on_click(move |_, w, cx| on_prov_act(Action::ProviderAction(id), w, cx)),
                );
            }
            card_actions = card_actions.child(
                f_btn(
                    gpui::ElementId::Name(format!("ov-dash-{}", id.0).into()),
                    "",
                    BtnVariant::Default,
                    BtnSize::Sm,
                    t,
                )
                .child(external_arrow_icon(t.text_2, 12.))
                .on_click(move |_, w, cx| on_dash(Action::OpenDashboard(id), w, cx)),
            );
            let mut card = f_card(t)
                .id(gpui::ElementId::Name(format!("ov-win-{}", id.0).into()))
                .flex_1()
                .min_w_0()
                .gap(px(12.))
                .hover(move |s| s.border_color(c(t.stroke_strong)))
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
                                .gap(px(10.))
                                .child(provider_mark_for_bg(id, 30., t.is_light()))
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap(px(3.))
                                        .child(
                                            div()
                                                .text_size(px(14.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(c(t.text))
                                                .child(meta.name),
                                        )
                                        .child(
                                            div()
                                                .flex()
                                                .gap(px(6.))
                                                .child(badge_sm(conn.label(), tone, true, t))
                                                .when_some(cr, |d, v| {
                                                    d.child(badge_sm(
                                                        format!("{v} cr"),
                                                        BadgeTone::Neutral,
                                                        false,
                                                        t,
                                                    ))
                                                }),
                                        ),
                                ),
                        )
                        .child(card_actions),
                );

            if conn == crate::domain::ConnectionState::Checking {
                card = card.child(
                    div()
                        .p(px(14.))
                        .rounded(px(7.))
                        .bg(c(t.card_solid))
                        .border_1()
                        .border_color(c(t.stroke))
                        .text_size(px(12.))
                        .text_color(c(t.text_3))
                        .child("Checking quota…"),
                );
                row_el = row_el.child(card);
                continue;
            }

            for wi in 0..2 {
                let q = state.quota(id, wi, false);
                let val = q.display_value(state.show_used).unwrap_or(0);
                let bar_col = match q.remaining {
                    Some(r) if r <= state.alert_threshold => t.err,
                    Some(r) if r <= 35 => t.warn,
                    _ => t.text,
                };
                let cb = on_action.clone();
                card = card.child(
                    div()
                        .id(gpui::ElementId::Name(format!("ov-qw-{}-{wi}", id.0).into()))
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .p(px(12.))
                        .rounded(px(7.))
                        .bg(c(t.card_solid))
                        .border_1()
                        .border_color(c(t.stroke))
                        .cursor_pointer()
                        .hover(move |s| s.border_color(c(t.stroke_strong)).bg(c(t.card_hover)))
                        .on_click(move |_, w, cx| {
                            cb(
                                Action::FocusInInsights {
                                    provider: id,
                                    window: wi,
                                },
                                w,
                                cx,
                            );
                        })
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .text_size(px(11.5))
                                .text_color(c(t.text_2))
                                .child(if wi == 1 { "Weekly" } else { "5h limit" })
                                .child(q.fmt_reset(state.show_clock)),
                        )
                        .child(
                            div()
                                .flex()
                                .items_baseline()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .text_size(px(22.))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(c(t.text))
                                        .child(q.fmt_pct(state.show_used)),
                                )
                                .child(div().text_size(px(11.)).text_color(c(t.text_3)).child(
                                    if q.remaining.is_none() {
                                        "no reading"
                                    } else if state.show_used {
                                        "used"
                                    } else {
                                        "left"
                                    },
                                )),
                        )
                        .child(
                            div()
                                .relative()
                                .w_full()
                                .h(px(6.))
                                .rounded_full()
                                .bg(rgb_a(t.text >> 8, 0.14))
                                .child(
                                    div()
                                        .h_full()
                                        .w(relative(f32::from(val) / 100.0))
                                        .rounded_full()
                                        .bg(c(bar_col)),
                                )
                                .when(!q.unused && q.remaining.is_some(), |d| {
                                    let tick = if state.show_used {
                                        q.elapsed
                                    } else {
                                        100u8.saturating_sub(q.elapsed)
                                    };
                                    d.child(
                                        div()
                                            .absolute()
                                            .top(px(-2.))
                                            .bottom(px(-2.))
                                            .left(relative(f32::from(tick) / 100.0))
                                            .w(px(2.))
                                            .bg(rgb_a(t.text >> 8, 0.72)),
                                    )
                                }),
                        )
                        .when_some(q.pace(), |d, pace| {
                            let pc = match pace {
                                PaceKind::Ahead => t.warn,
                                PaceKind::Reserve => t.ok,
                                PaceKind::OnPace => t.text_3,
                            };
                            d.child(
                                div()
                                    .text_size(px(11.))
                                    .text_color(c(pc))
                                    .child(pace.label()),
                            )
                        }),
                );
            }
            row_el = row_el.child(card);
        }
        if pair.len() == 1 {
            row_el = row_el.child(div().flex_1());
        }
        win_grid = win_grid.child(row_el);
    }
    page = page.child(win_grid);

    // Compact color-coded History card
    let on_w0 = on_action.clone();
    let on_w1 = on_action.clone();
    let on_full = on_action.clone();
    let mut legend = div().flex().flex_wrap().gap(px(10.)).items_center();
    let mut series_data: Vec<(u32, Vec<(f32, f32)>)> = Vec::new();
    for &id in ids {
        let col_rgb = provider_color(id, ids);
        let q = state.quota(id, state.overview_window, false);
        legend = legend.child(
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .text_size(px(11.5))
                .text_color(c(t.text_2))
                .child(div().w(px(9.)).h(px(3.)).rounded_full().bg(rgb(col_rgb)))
                .child(registry::get(id).meta.short)
                .child(
                    div()
                        .text_color(c(t.text_3))
                        .child(q.fmt_pct(state.show_used)),
                ),
        );
        if let Some(rem) = q.remaining {
            let hist = overview_history(InsightsRange::H24, rem);
            let n = (hist.len().saturating_sub(1)).max(1) as f32;
            let pts: Vec<(f32, f32)> = hist
                .iter()
                .enumerate()
                .filter_map(|(i, hp)| hp.value.map(|v| (i as f32 / n, 1.0 - f32::from(v) / 100.0)))
                .collect();
            series_data.push((rgba_from_rgb(col_rgb, 1.0), pts));
        }
    }

    let grid_col = rgba_from_rgb(t.text >> 8, 0.08);
    let hist_card = f_card(t)
        .id("ov-history-card")
        .hover(move |s| s.border_color(c(t.stroke_strong)))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(14.))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c(t.text))
                                .child("History"),
                        )
                        .child(legend),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .child(
                            seg_group(t)
                                .child(
                                    seg_btn("ov-hw-0", "5h", state.overview_window == 0, t)
                                        .on_click(move |_, w, cx| {
                                            on_w0(Action::SetOverviewWindow(0), w, cx)
                                        }),
                                )
                                .child(
                                    seg_btn("ov-hw-1", "Wk", state.overview_window == 1, t)
                                        .on_click(move |_, w, cx| {
                                            on_w1(Action::SetOverviewWindow(1), w, cx)
                                        }),
                                ),
                        )
                        .child(
                            f_btn(
                                "ov-full-ins",
                                "Full Insights →",
                                BtnVariant::Ghost,
                                BtnSize::Sm,
                                t,
                            )
                            .on_click(move |_, w, cx| {
                                on_full(Action::Navigate(Page::Insights), w, cx)
                            }),
                        ),
                ),
        )
        .child(
            div()
                .p(px(12.))
                .rounded(px(7.))
                .bg(c(t.card_solid))
                .border_1()
                .border_color(c(t.stroke))
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(if state.history_cleared || series_data.is_empty() {
                    div()
                        .py(px(24.))
                        .flex()
                        .justify_center()
                        .text_color(c(t.text_3))
                        .child("No recorded readings yet.")
                        .into_any_element()
                } else {
                    canvas(
                        |_, _, _| (),
                        move |b, _, w, _| {
                            for step in 0..=4 {
                                let y = step as f32 / 4.0;
                                paint_polyline(w, b, &[(0.0, y), (1.0, y)], 1.0, grid_col);
                            }
                            for (col, pts) in &series_data {
                                paint_polyline(w, b, pts, 2.0, *col);
                            }
                        },
                    )
                    .w_full()
                    .h(px(138.))
                    .into_any_element()
                })
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .text_size(px(10.5))
                        .text_color(c(t.text_3))
                        .child("Window start")
                        .child("Now"),
                ),
        );

    page.child(hist_card).into_any_element()
}

fn kpi_card(
    id: &'static str,
    label: &'static str,
    pill: Option<gpui::Div>,
    value: gpui::Div,
    sub: String,
    t: ShellTokens,
) -> gpui::Stateful<gpui::Div> {
    let mut head = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(6.))
        .text_size(px(10.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(c(t.text_3))
        .child(label);
    if let Some(p) = pill {
        head = head.child(p);
    }
    div()
        .id(id)
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(6.))
        .px(px(16.))
        .py(px(14.))
        .rounded(px(8.))
        .bg(c(t.card))
        .border_1()
        .border_color(c(t.stroke))
        .shadow(crate::design::card_shadows(t))
        .hover(move |s| s.border_color(c(t.stroke_strong)).bg(c(t.card_hover)))
        .child(head)
        .child(value.text_color(c(t.text)))
        .child(
            div()
                .text_size(px(11.5))
                .text_color(c(t.text_2))
                .truncate()
                .child(sub),
        )
}

fn mini_monitor_preview(
    enabled: bool,
    pos: crate::domain::HotPosition,
    t: ShellTokens,
) -> AnyElement {
    let screen_bg = if t.is_light() {
        c(t.mica)
    } else {
        rgb(0x1617_1a)
    };
    let mut mon = div()
        .relative()
        .overflow_hidden()
        .w(px(148.))
        .h(px(86.))
        .rounded(px(7.))
        .border_1()
        .border_color(c(t.stroke_strong))
        .bg(screen_bg)
        .shadow(vec![gpui::BoxShadow {
            color: rgb_a(0x0000_00, 0.36).into(),
            offset: gpui::point(px(0.), px(4.)),
            blur_radius: px(10.),
            spread_radius: px(0.),
        }]);
    if !enabled {
        return mon
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(10.5))
            .text_color(c(t.text_3))
            .child("Disabled")
            .into_any_element();
    }
    let notch = div()
        .absolute()
        .bg(c(t.accent))
        .shadow(vec![gpui::BoxShadow {
            color: rgb_a(t.accent >> 8, 0.55).into(),
            offset: gpui::point(px(0.), px(0.)),
            blur_radius: px(10.),
            spread_radius: px(1.),
        }]);
    let notch = match pos {
        crate::domain::HotPosition::TopLeft => notch
            .top_0()
            .left_0()
            .w(px(24.))
            .h(px(14.))
            .rounded_br(px(6.)),
        crate::domain::HotPosition::TopCenter => notch
            .top_0()
            .left(px(55.))
            .w(px(38.))
            .h(px(11.))
            .rounded_b(px(5.)),
        crate::domain::HotPosition::TopRight => notch
            .top_0()
            .right_0()
            .w(px(24.))
            .h(px(14.))
            .rounded_bl(px(6.)),
        crate::domain::HotPosition::MiddleLeft => notch
            .left_0()
            .top(px(28.))
            .w(px(11.))
            .h(px(30.))
            .rounded_r(px(5.)),
        crate::domain::HotPosition::MiddleRight => notch
            .right_0()
            .top(px(28.))
            .w(px(11.))
            .h(px(30.))
            .rounded_l(px(5.)),
        crate::domain::HotPosition::BottomLeft => notch
            .bottom_0()
            .left_0()
            .w(px(24.))
            .h(px(14.))
            .rounded_tr(px(6.)),
        crate::domain::HotPosition::BottomCenter => notch
            .bottom_0()
            .left(px(55.))
            .w(px(38.))
            .h(px(11.))
            .rounded_t(px(5.)),
        crate::domain::HotPosition::BottomRight => notch
            .bottom_0()
            .right_0()
            .w(px(24.))
            .h(px(14.))
            .rounded_tl(px(6.)),
    };
    mon = mon.child(notch);
    mon.into_any_element()
}
