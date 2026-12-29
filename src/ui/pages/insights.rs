use crate::{
    analytics::{
        burndown::{HIST_STEPS, compute_track, compute_velocity},
        daily_burn::compute_daily_burn,
        heatmap::{
            HM_DAYS, compute_monthly_heatmap_for_offset, compute_weekly_heatmap, intensity_level,
        },
        outcomes::{WindowOutcomeState, compute_outcomes},
        resets::make_reset_row,
        routing::routing_points,
    },
    design::{ShellTokens, c, rgb_a},
    domain::{HeatmapMode, InsightsCardId, InsightsRange, Page, ProviderId, Scenario},
    providers::{provider_color, registry},
    state::{Action, AppState},
    ui::{
        components::{
            BadgeTone, BtnSize, BtnVariant, badge_sm, f_btn, f_card, page_title, paint_dashed_line,
            paint_filled_area, paint_polyline, rgba_from_rgb, seg_btn, seg_group, subtitle,
        },
        shell::ClosingFlags,
    },
};
use gpui::{
    Animation, AnimationExt, AnyElement, FontWeight, canvas, div, ease_out_quint, prelude::*, px,
    relative, rgb,
};

pub fn render_insights(
    state: &AppState,
    t: ShellTokens,
    closing: &ClosingFlags,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let active = state.active_providers();
    if active.is_empty() {
        let on_browse = on_action.clone();
        return div()
            .flex()
            .flex_col()
            .gap(px(18.))
            .child(page_title("Insights", t))
            .child(
                f_card(t)
                    .items_center()
                    .py(px(40.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c(t.text))
                            .child("No providers enabled"),
                    )
                    .child(subtitle(
                        "Enable at least one provider to unlock burn-down forecasts, burst tracking, and routing insights.",
                        t,
                    ))
                    .child(
                        f_btn(
                            "ins-browse",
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

    let sel = state.insights_providers();
    let is_all = state.ins_selected.is_none();
    let is_solo = sel.len() == 1;
    let win = state.ins_window;
    let win_lbl = if win == 0 { "5h limit" } else { "Weekly" };
    let enabled_count = state.enabled_cards_count();

    // Header
    let on_cfg = on_action.clone();
    let on_exp = on_action.clone();
    let on_ref = on_action.clone();
    let sub_str = format!(
        "{} · {} · {}",
        if is_all {
            format!("All {} active providers", active.len())
        } else {
            sel.iter()
                .map(|&id| registry::get(id).meta.short)
                .collect::<Vec<_>>()
                .join(", ")
        },
        win_lbl,
        state.ins_range.long_label()
    );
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
                .child(page_title("Insights", t))
                .child(subtitle(sub_str, t)),
        )
        .child(
            div()
                .flex()
                .gap(px(8.))
                .child(
                    f_btn(
                        "ins-cards-btn",
                        format!("Cards ({enabled_count}/{})", InsightsCardId::ALL.len()),
                        if state.ins_customize_open {
                            BtnVariant::Accent
                        } else {
                            BtnVariant::Default
                        },
                        BtnSize::Md,
                        t,
                    )
                    .on_click(move |_, w, cx| on_cfg(Action::InsightsToggleCustomize, w, cx)),
                )
                .child(
                    f_btn(
                        "ins-export",
                        "Export JSON",
                        BtnVariant::Default,
                        BtnSize::Md,
                        t,
                    )
                    .on_click(move |_, w, cx| on_exp(Action::InsightsExportJson, w, cx)),
                )
                .child(
                    f_btn("ins-ref", "↻ Refresh", BtnVariant::Accent, BtnSize::Md, t)
                        .on_click(move |_, w, cx| on_ref(Action::Refresh, w, cx)),
                ),
        );

    // Filter Toolbar
    let mut chips = div().flex().flex_wrap().items_center().gap(px(6.));
    let on_all = on_action.clone();
    chips = chips.child(filter_chip(
        "ins-chip-all",
        format!("All {}", active.len()),
        t.accent >> 8,
        is_all,
        t,
        move |_, w, cx| on_all(Action::InsightsSelectAll, w, cx),
    ));
    for &id in active {
        let col = provider_color(id, active);
        let on = !is_all && sel.contains(&id);
        let cb = on_action.clone();
        chips = chips.child(filter_chip(
            gpui::ElementId::Name(format!("ins-chip-{}", id.0).into()),
            registry::get(id).meta.short,
            col,
            on,
            t,
            move |_, w, cx| cb(Action::InsightsToggleProvider(id), w, cx),
        ));
    }

    let on_cmp = on_action.clone();
    let on_w0 = on_action.clone();
    let on_w1 = on_action.clone();
    let mut range_seg = seg_group(t);
    for r in InsightsRange::ALL {
        let cb = on_action.clone();
        range_seg = range_seg.child(
            seg_btn(
                gpui::ElementId::Name(format!("ins-rng-{}", r.short_label()).into()),
                r.short_label(),
                state.ins_range == r,
                t,
            )
            .on_click(move |_, w, cx| cb(Action::InsightsSetRange(r), w, cx)),
        );
    }

    let toolbar =
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(12.))
            .px(px(14.))
            .py(px(11.))
            .rounded(px(8.))
            .bg(c(t.card))
            .border_1()
            .border_color(c(t.stroke))
            .shadow(crate::design::card_shadows(t))
            .child(chips)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        f_btn(
                            "ins-cmp-prev",
                            "Compare last week",
                            if state.ins_compare_prev {
                                BtnVariant::Accent
                            } else {
                                BtnVariant::Default
                            },
                            BtnSize::Sm,
                            t,
                        )
                        .on_click(move |_, w, cx| on_cmp(Action::InsightsToggleComparePrev, w, cx)),
                    )
                    .child(
                        seg_group(t)
                            .child(seg_btn("ins-win-0", "5h", win == 0, t).on_click(
                                move |_, w, cx| on_w0(Action::InsightsSetWindow(0), w, cx),
                            ))
                            .child(seg_btn("ins-win-1", "Weekly", win == 1, t).on_click(
                                move |_, w, cx| on_w1(Action::InsightsSetWindow(1), w, cx),
                            )),
                    )
                    .child(range_seg),
            );

    let mut page = div()
        .flex()
        .flex_col()
        .gap(px(18.))
        .child(header)
        .child(toolbar);

    // Collapsible card picker
    let picker_closing = !state.ins_customize_open && closing.ins_customize;
    if state.ins_customize_open || picker_closing {
        let on_show_all = on_action.clone();
        let mut picker_chips = div().flex().flex_wrap().gap(px(6.));
        for cid in InsightsCardId::ALL {
            let on = state.card_enabled(cid);
            let cb = on_action.clone();
            picker_chips = picker_chips.child(filter_chip(
                gpui::ElementId::Name(format!("ins-pick-card-{}", cid.index()).into()),
                cid.name(),
                t.accent >> 8,
                on,
                t,
                move |_, w, cx| cb(Action::InsightsToggleCard(cid), w, cx),
            ));
        }
        page = page.child(
            f_card(t)
                .p(px(13.))
                .gap(px(10.))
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
                                .child("Choose Insights cards"),
                        )
                        .child(
                            f_btn(
                                "ins-cards-all",
                                "Show all",
                                BtnVariant::Default,
                                BtnSize::Sm,
                                t,
                            )
                            .on_click(move |_, w, cx| {
                                on_show_all(Action::InsightsShowAllCards, w, cx)
                            }),
                        ),
                )
                .child(picker_chips)
                .with_animation(
                    if picker_closing {
                        "ins-picker-out"
                    } else {
                        "ins-picker-bloom"
                    },
                    Animation::new(crate::design::dur_ms(
                        if picker_closing { 140 } else { 150 },
                        state.reduced_motion,
                    ))
                    .with_easing(ease_out_quint()),
                    move |el, d| {
                        let p = if picker_closing { d } else { 1.0 - d };
                        el.opacity(1.0 - p).mt(px(-4. * p))
                    },
                ),
        );
    }

    // Shared analytics calculations
    let vel_stats: Vec<_> = sel
        .iter()
        .filter_map(|&id| {
            let q = state.quota(id, win, false);
            compute_velocity(id, q, win, provider_color(id, active))
        })
        .collect();
    let daily_inputs: Vec<(ProviderId, Option<u8>, u32)> = sel
        .iter()
        .map(|&id| {
            (
                id,
                state.quota(id, win, false).remaining,
                provider_color(id, active),
            )
        })
        .collect();
    let daily_report = compute_daily_burn(&daily_inputs, win, state.ins_compare_prev);
    let no_history =
        state.history_cleared || state.scenario == Scenario::New || vel_stats.is_empty();
    let outcomes = compute_outcomes(&sel, win, state.ins_range, no_history);
    let wall_hits = outcomes
        .iter()
        .filter(|o| o.state == WindowOutcomeState::Wall)
        .count();

    let avg_util: Option<u8> = if vel_stats.is_empty() {
        None
    } else {
        Some(
            (vel_stats.iter().map(|v| u32::from(v.used)).sum::<u32>() / vel_stats.len() as u32)
                as u8,
        )
    };
    let peak_rate = vel_stats
        .iter()
        .max_by(|a, b| a.burn_per_hr.total_cmp(&b.burn_per_hr));
    let tightest = vel_stats
        .iter()
        .min_by_key(|v| v.q.remaining.unwrap_or(100));
    let (runway_val, runway_sub, runway_col) = match tightest {
        None => ("—".to_string(), "No active readings".to_string(), t.text),
        Some(v) if v.q.remaining == Some(0) => (
            "Empty".to_string(),
            format!(
                "{} · resets {}",
                registry::get(v.id).meta.short,
                v.q.fmt_reset(state.show_clock)
            ),
            t.err,
        ),
        Some(v) if !v.hits_wall => (
            "Safe".to_string(),
            format!("{} lasts to reset", registry::get(v.id).meta.short),
            t.ok,
        ),
        Some(v) => {
            let h = v.hrs_to_empty;
            let fmt = if h >= 24.0 {
                format!("{:.1}d", h / 24.0)
            } else if h >= 1.0 {
                format!(
                    "{}h {}m",
                    h.floor() as u32,
                    ((h.fract()) * 60.0).round() as u32
                )
            } else {
                format!("{}m", (h * 60.0).round().max(1.0) as u32)
            };
            (
                fmt,
                format!("{} before 0%", registry::get(v.id).meta.short),
                if h < v.rem_hrs * 0.4 { t.err } else { t.warn },
            )
        }
    };

    // 4-across KPI strip
    let kpis = div()
        .grid()
        .grid_cols(4)
        .gap(px(12.))
        .w_full()
        .child(ins_kpi(
            "ins-kpi-burn",
            if win == 0 {
                "AVG DAILY BURN"
            } else {
                "AVG UTILIZATION"
            },
            if win == 0 {
                format!("{}%", daily_report.avg_day)
            } else {
                avg_util.map_or("—".to_string(), |u| format!("{u}%"))
            },
            if win == 0 {
                format!("{:.2}× win/day", daily_report.avg_day as f32 / 100.0)
            } else {
                "Current window avg".to_string()
            },
            if win == 0 && daily_report.avg_day > 100 {
                t.warn
            } else {
                t.text
            },
            t,
        ))
        .child(ins_kpi(
            "ins-kpi-peak",
            "PEAK BURN VELOCITY",
            peak_rate.map_or("—".to_string(), |v| format!("{:.1}%/hr", v.burn_per_hr)),
            peak_rate.map_or("No active readings".to_string(), |v| {
                format!("{} · {win_lbl}", registry::get(v.id).meta.short)
            }),
            t.text,
            t,
        ))
        .child(ins_kpi(
            "ins-kpi-wall",
            "WALL HITS",
            format!("{wall_hits} / 8"),
            if wall_hits > 0 {
                "Recent windows hit 100%".to_string()
            } else {
                "Zero lockouts in last 8".to_string()
            },
            if wall_hits > 0 { t.err } else { t.ok },
            t,
        ))
        .child(ins_kpi(
            "ins-kpi-runway",
            "PROJECTED RUNWAY",
            runway_val,
            runway_sub,
            runway_col,
            t,
        ));
    page = page.child(kpis);

    if enabled_count == 0 {
        let on_show = on_action.clone();
        return page
            .child(
                f_card(t)
                    .items_center()
                    .py(px(36.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c(t.text))
                            .child("All Insights cards are hidden"),
                    )
                    .child(
                        f_btn(
                            "ins-restore-cards",
                            "Show all cards",
                            BtnVariant::Accent,
                            BtnSize::Md,
                            t,
                        )
                        .on_click(move |_, w, cx| on_show(Action::InsightsShowAllCards, w, cx)),
                    ),
            )
            .into_any_element();
    }

    // Hero Card: Burn-Down Forecast & Synchronized Bursts
    if state.card_enabled(InsightsCardId::Burndown) {
        page = page.child(render_burndown_card(
            state, active, &sel, &vel_stats, no_history, win, t, on_action,
        ));
    }

    // 2-column reflow grid for the remaining 5 cards
    let mut grid_cards: Vec<AnyElement> = Vec::new();
    if state.card_enabled(InsightsCardId::Outcomes) {
        grid_cards.push(render_outcomes_card(
            state,
            &outcomes,
            if is_solo {
                provider_color(sel[0], active)
            } else {
                t.accent >> 8
            },
            t,
            on_action,
        ));
    }
    if state.card_enabled(InsightsCardId::Daily) {
        grid_cards.push(render_daily_card(
            state,
            &sel,
            &daily_report,
            active,
            t,
            on_action,
        ));
    }
    if state.card_enabled(InsightsCardId::Heatmap) {
        grid_cards.push(render_heatmap_card(
            state, active, &sel, win, no_history, t, on_action,
        ));
    }
    if state.card_enabled(InsightsCardId::Routing) {
        grid_cards.push(render_routing_card(state, active, &sel, &vel_stats, t));
    }
    if state.card_enabled(InsightsCardId::Resets) {
        grid_cards.push(render_resets_card(state, active, &sel, win, t));
    }

    for pair in grid_cards.chunks_mut(2) {
        if pair.len() == 2 {
            let mut row = div().grid().grid_cols(2).gap(px(14.)).w_full();
            for card in pair.iter_mut() {
                let dummy = div().into_any_element();
                let el = std::mem::replace(card, dummy);
                row = row.child(
                    div()
                        .w_full()
                        .h_full()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(el),
                );
            }
            page = page.child(row);
        } else if let Some(card) = pair.first_mut() {
            let dummy = div().into_any_element();
            let el = std::mem::replace(card, dummy);
            page = page.child(div().w_full().min_w_0().child(el));
        }
    }

    page.into_any_element()
}

fn render_burndown_card(
    state: &AppState,
    active: &[ProviderId],
    sel: &[ProviderId],
    vel_stats: &[crate::analytics::VelocityStat],
    no_history: bool,
    win: usize,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let tracks: Vec<_> = vel_stats.iter().map(|v| compute_track(v, win)).collect();
    let max_burst = tracks
        .iter()
        .flat_map(|tr| tr.bursts.iter().copied())
        .max()
        .unwrap_or(12)
        .max(12);
    let hovered_step = state.ins_bd_hover.filter(|&s| s <= HIST_STEPS);

    let mut legend = div().flex().flex_wrap().gap(px(10.)).items_center();
    for &id in sel {
        let col = provider_color(id, active);
        let q = state.quota(id, win, false);
        legend = legend.child(
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .text_size(px(11.5))
                .text_color(c(t.text_2))
                .child(div().w(px(9.)).h(px(3.)).rounded_full().bg(rgb(col)))
                .child(registry::get(id).meta.short)
                .child(
                    div()
                        .text_color(c(t.text_3))
                        .child(q.fmt_pct(state.show_used)),
                ),
        );
    }

    let alert_y = 1.0 - f32::from(state.alert_threshold) / 100.0;
    let grid_col = rgba_from_rgb(t.text >> 8, 0.08);
    let ideal_col = rgba_from_rgb(t.text >> 8, 0.24);
    let now_col = rgba_from_rgb(t.text >> 8, 0.34);
    let err_col = t.err;
    let err_band = rgba_from_rgb(t.err >> 8, 0.06);
    let tracks_top = tracks.clone();
    let tracks_tip = tracks.clone();
    let tracks_bot = tracks;
    let now_ratio = 0.70f32;

    f_card(t)
        .w_full()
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
                                .child(format!(
                                    "Burn-Down Forecast & Bursts · {}",
                                    if win == 0 { "5h limit" } else { "Weekly" }
                                )),
                        )
                        .child(legend),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(c(t.text_3))
                        .child("Solid = actual · Dashed = projected"),
                ),
        )
        .child(if no_history {
            div()
                .py(px(34.))
                .flex()
                .justify_center()
                .text_color(c(t.text_3))
                .child("No recorded readings for this range yet.")
                .into_any_element()
        } else {
            let dot_ring_col = t.card_solid;
            let alert_lbl = format!("Alert {}%", state.alert_threshold);
            div()
                .p(px(14.))
                .rounded(px(7.))
                .bg(c(t.card_solid))
                .border_1()
                .border_color(c(t.stroke))
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .w_full()
                        .child(
                            div()
                                .w(px(34.))
                                .h(px(176.))
                                .flex_none()
                                .flex()
                                .flex_col()
                                .justify_between()
                                .items_end()
                                .text_size(px(9.5))
                                .text_color(c(t.text_3))
                                .child("100%")
                                .child("75%")
                                .child("50%")
                                .child("25%")
                                .child("0%"),
                        )
                        .child(
                            div()
                                .relative()
                                .flex_1()
                                .min_w_0()
                                .h(px(176.))
                                .child(
                                    canvas(
                                        |_, _, _| (),
                                        move |b, _, w, _| {
                                            let ox = f32::from(b.origin.x);
                                            let oy = f32::from(b.origin.y);
                                            let bw = f32::from(b.size.width);
                                            let bh = f32::from(b.size.height);
                                            // Grid
                                            for s in 0..=4 {
                                                let y = oy + bh * (s as f32 / 4.0);
                                                w.paint_quad(gpui::fill(
                                                    gpui::Bounds::new(
                                                        gpui::point(px(ox), px(y)),
                                                        gpui::size(px(bw), px(1.0)),
                                                    ),
                                                    gpui::rgba(grid_col),
                                                ));
                                            }
                                            // Alert zone
                                            let ay = oy + bh * alert_y;
                                            w.paint_quad(gpui::fill(
                                                gpui::Bounds::new(
                                                    gpui::point(px(ox), px(ay)),
                                                    gpui::size(
                                                        px(bw),
                                                        px((bh - bh * alert_y).max(0.0)),
                                                    ),
                                                ),
                                                gpui::rgba(err_band),
                                            ));
                                            paint_dashed_line(
                                                w, b, 0.0, alert_y, 1.0, alert_y, 1.2, err_col, 24,
                                            );
                                            // Ideal linear pace
                                            paint_dashed_line(
                                                w, b, 0.0, 0.0, 1.0, 1.0, 1.2, ideal_col, 22,
                                            );
                                            // NOW marker
                                            w.paint_quad(gpui::fill(
                                                gpui::Bounds::new(
                                                    gpui::point(
                                                        px(ox + bw * now_ratio - 0.6),
                                                        px(oy),
                                                    ),
                                                    gpui::size(px(1.2), px(bh)),
                                                ),
                                                gpui::rgba(now_col),
                                            ));
                                            // Series + forecast + endpoint dots
                                            for tr in &tracks_top {
                                                let pts: Vec<(f32, f32)> = tr
                                                    .points
                                                    .iter()
                                                    .enumerate()
                                                    .filter_map(|(i, p)| {
                                                        p.map(|v| {
                                                            (
                                                                (i as f32 / HIST_STEPS as f32)
                                                                    * now_ratio,
                                                                1.0 - f32::from(v) / 100.0,
                                                            )
                                                        })
                                                    })
                                                    .collect();
                                                paint_filled_area(
                                                    w,
                                                    b,
                                                    &pts,
                                                    rgba_from_rgb(tr.color, 0.14),
                                                );
                                                paint_polyline(
                                                    w,
                                                    b,
                                                    &pts,
                                                    2.2,
                                                    rgba_from_rgb(tr.color, 1.0),
                                                );
                                                if let Some(&last) = pts.last() {
                                                    let (fx, fy) = if let Some(wf) = tr.wall_frac {
                                                        (now_ratio + (1.0 - now_ratio) * wf, 1.0)
                                                    } else {
                                                        (
                                                            1.0,
                                                            1.0 - f32::from(tr.projected_rem)
                                                                / 100.0,
                                                        )
                                                    };
                                                    paint_dashed_line(
                                                        w,
                                                        b,
                                                        last.0,
                                                        last.1,
                                                        fx,
                                                        fy,
                                                        1.8,
                                                        rgba_from_rgb(tr.color, 0.85),
                                                        10,
                                                    );
                                                    // Projected endpoint marker
                                                    let fpx = ox + bw * fx;
                                                    let fpy = oy + bh * fy;
                                                    let er = 3.2;
                                                    w.paint_quad(
                                                        gpui::fill(
                                                            gpui::Bounds::new(
                                                                gpui::point(
                                                                    px(fpx - er),
                                                                    px(fpy - er),
                                                                ),
                                                                gpui::size(
                                                                    px(er * 2.),
                                                                    px(er * 2.),
                                                                ),
                                                            ),
                                                            gpui::rgba(rgba_from_rgb(
                                                                tr.color, 0.9,
                                                            )),
                                                        )
                                                        .corner_radii(px(er)),
                                                    );
                                                    // Now marker with card-solid outer ring
                                                    let npx = ox + bw * last.0;
                                                    let npy = oy + bh * last.1;
                                                    let ring_r = 5.5;
                                                    w.paint_quad(
                                                        gpui::fill(
                                                            gpui::Bounds::new(
                                                                gpui::point(
                                                                    px(npx - ring_r),
                                                                    px(npy - ring_r),
                                                                ),
                                                                gpui::size(
                                                                    px(ring_r * 2.),
                                                                    px(ring_r * 2.),
                                                                ),
                                                            ),
                                                            c(dot_ring_col),
                                                        )
                                                        .corner_radii(px(ring_r)),
                                                    );
                                                    let nr = 4.0;
                                                    w.paint_quad(
                                                        gpui::fill(
                                                            gpui::Bounds::new(
                                                                gpui::point(
                                                                    px(npx - nr),
                                                                    px(npy - nr),
                                                                ),
                                                                gpui::size(
                                                                    px(nr * 2.),
                                                                    px(nr * 2.),
                                                                ),
                                                            ),
                                                            rgb(tr.color),
                                                        )
                                                        .corner_radii(px(nr)),
                                                    );
                                                }
                                            }
                                            // Hover crosshair + ring highlight on hovered step
                                            if let Some(step) = hovered_step {
                                                let hx =
                                                    (step as f32 / HIST_STEPS as f32) * now_ratio;
                                                paint_dashed_line(
                                                    w, b, hx, 0.0, hx, 1.0, 1.0, now_col, 16,
                                                );
                                                let hpx = ox + bw * hx;
                                                for tr in &tracks_top {
                                                    if let Some(Some(v)) = tr.points.get(step) {
                                                        let hpy =
                                                            oy + bh * (1.0 - f32::from(*v) / 100.0);
                                                        let rr = 5.5;
                                                        w.paint_quad(
                                                            gpui::fill(
                                                                gpui::Bounds::new(
                                                                    gpui::point(
                                                                        px(hpx - rr),
                                                                        px(hpy - rr),
                                                                    ),
                                                                    gpui::size(
                                                                        px(rr * 2.),
                                                                        px(rr * 2.),
                                                                    ),
                                                                ),
                                                                c(dot_ring_col),
                                                            )
                                                            .corner_radii(px(rr)),
                                                        );
                                                        let dr = 3.8;
                                                        w.paint_quad(
                                                            gpui::fill(
                                                                gpui::Bounds::new(
                                                                    gpui::point(
                                                                        px(hpx - dr),
                                                                        px(hpy - dr),
                                                                    ),
                                                                    gpui::size(
                                                                        px(dr * 2.),
                                                                        px(dr * 2.),
                                                                    ),
                                                                ),
                                                                rgb(tr.color),
                                                            )
                                                            .corner_radii(px(dr)),
                                                        );
                                                    }
                                                }
                                            }
                                        },
                                    )
                                    .size_full(),
                                )
                                .child({
                                    let mut hit_row = div()
                                        .absolute()
                                        .top_0()
                                        .bottom_0()
                                        .left_0()
                                        .w(relative(now_ratio))
                                        .flex();
                                    for i in 0..=HIST_STEPS {
                                        let on_cb = on_action.clone();
                                        hit_row = hit_row.child(
                                            div()
                                                .id(gpui::ElementId::Name(
                                                    format!("bd-hit-{i}").into(),
                                                ))
                                                .flex_1()
                                                .h_full()
                                                .on_hover(move |hovered, w, cx| {
                                                    on_cb(
                                                        if *hovered {
                                                            Action::InsightsHoverBurndownEnter(i)
                                                        } else {
                                                            Action::InsightsHoverBurndownLeave(i)
                                                        },
                                                        w,
                                                        cx,
                                                    );
                                                }),
                                        );
                                    }
                                    hit_row
                                })
                                .when_some(hovered_step, |d, step| {
                                    let hx = (step as f32 / HIST_STEPS as f32) * now_ratio;
                                    let elapsed_pct =
                                        (step as f32 / HIST_STEPS as f32 * 70.0).round() as u32;
                                    let mut tip = div()
                                        .absolute()
                                        .top(px(14.))
                                        .min_w(px(154.))
                                        .px(px(10.))
                                        .py(px(8.))
                                        .rounded(px(7.))
                                        .bg(c(t.card))
                                        .border_1()
                                        .border_color(c(t.stroke_strong))
                                        .shadow_lg()
                                        .flex()
                                        .flex_col()
                                        .gap(px(4.))
                                        .child(
                                            div()
                                                .text_size(px(10.))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(c(t.text_2))
                                                .child(format!("{elapsed_pct}% elapsed")),
                                        );
                                    if step >= 7 {
                                        tip = tip.right(relative(1.0 - hx)).mr(px(10.));
                                    } else {
                                        tip = tip.left(relative(hx)).ml(px(10.));
                                    }
                                    for tr in &tracks_tip {
                                        let rem = tr.points.get(step).and_then(|v| *v).unwrap_or(0);
                                        let delta = if step > 0 {
                                            tr.bursts.get(step - 1).copied().unwrap_or(0)
                                        } else {
                                            0
                                        };
                                        tip = tip.child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .justify_between()
                                                .gap(px(12.))
                                                .text_size(px(10.5))
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(5.))
                                                        .text_color(c(t.text))
                                                        .child(
                                                            div()
                                                                .size(px(7.))
                                                                .rounded_full()
                                                                .bg(rgb(tr.color)),
                                                        )
                                                        .child(registry::get(tr.id).meta.short),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .items_center()
                                                        .gap(px(6.))
                                                        .child(
                                                            div()
                                                                .font_weight(FontWeight::SEMIBOLD)
                                                                .text_color(c(t.text))
                                                                .child(format!("{rem}%")),
                                                        )
                                                        .when(step > 0 && delta > 0, |r| {
                                                            r.child(
                                                                div()
                                                                    .text_size(px(9.5))
                                                                    .text_color(c(t.text_3))
                                                                    .child(format!("-{delta}%")),
                                                            )
                                                        }),
                                                ),
                                        );
                                    }
                                    d.child(tip)
                                })
                                .child(
                                    div()
                                        .absolute()
                                        .left(relative(now_ratio))
                                        .top(px(2.))
                                        .ml(px(-16.))
                                        .px(px(4.))
                                        .py(px(1.))
                                        .rounded(px(3.))
                                        .bg(c(t.card))
                                        .border_1()
                                        .border_color(c(t.stroke))
                                        .text_size(px(8.5))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(c(t.text_2))
                                        .child("NOW"),
                                )
                                .child(
                                    div()
                                        .absolute()
                                        .left(relative(0.46))
                                        .top(relative(0.42))
                                        .text_size(px(9.))
                                        .text_color(rgb_a(t.text >> 8, 0.42))
                                        .child("ideal pace"),
                                )
                                .child(
                                    div()
                                        .absolute()
                                        .right(px(6.))
                                        .top(relative((alert_y - 0.11).clamp(0.0, 0.85)))
                                        .text_size(px(9.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(c(t.err))
                                        .child(alert_lbl),
                                ),
                        ),
                )
                .child(
                    div()
                        .pt(px(6.))
                        .border_t_1()
                        .border_color(c(t.stroke))
                        .flex()
                        .justify_between()
                        .text_size(px(10.))
                        .text_color(c(t.text_3))
                        .child("Burn Bursts (Δ% per interval)")
                        .child("Amber bars = peak spikes"),
                )
                .child({
                    let mut burst_row = div()
                        .flex()
                        .items_end()
                        .gap(px(4.))
                        .w(relative(now_ratio))
                        .h(px(48.));
                    for i in 0..HIST_STEPS {
                        let mut grp = div().flex_1().h_full().flex().items_end().gap(px(1.5));
                        for tr in &tracks_bot {
                            let val = tr.bursts.get(i).copied().unwrap_or(0);
                            let h_frac = (f32::from(val) / f32::from(max_burst)).clamp(0.0, 1.0);
                            let is_peak = val > 0 && f32::from(val) >= f32::from(max_burst) * 0.85;
                            let col = if is_peak {
                                c(t.warn)
                            } else {
                                rgb_a(tr.color, 0.72)
                            };
                            grp = grp.child(
                                div()
                                    .flex_1()
                                    .h(relative(if val > 0 { h_frac.max(0.08) } else { 0.0 }))
                                    .rounded(px(2.))
                                    .bg(col),
                            );
                        }
                        burst_row = burst_row.child(grp);
                    }
                    div()
                        .flex()
                        .gap(px(8.))
                        .w_full()
                        .child(div().w(px(34.)).flex_none())
                        .child(
                            div()
                                .relative()
                                .flex_1()
                                .min_w_0()
                                .h(px(48.))
                                .child(burst_row)
                                .child(
                                    canvas(
                                        |_, _, _| (),
                                        move |b, _, w, _| {
                                            paint_dashed_line(
                                                w, b, now_ratio, 0.0, now_ratio, 1.0, 1.0, now_col,
                                                8,
                                            );
                                        },
                                    )
                                    .absolute()
                                    .inset_0(),
                                ),
                        )
                })
                .child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .w_full()
                        .child(div().w(px(34.)).flex_none())
                        .child(
                            div()
                                .flex_1()
                                .flex()
                                .justify_between()
                                .text_size(px(9.5))
                                .text_color(c(t.text_3))
                                .child("Window start")
                                .child("Now (70%)")
                                .child("Reset"),
                        ),
                )
                .into_any_element()
        })
        .into_any_element()
}

fn render_outcomes_card(
    state: &AppState,
    outcomes: &[crate::analytics::outcomes::WindowOutcome],
    accent_rgb: u32,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let wf_max = outcomes
        .iter()
        .map(|o| o.used_pct)
        .max()
        .unwrap_or(100)
        .max(100);
    let wall_cnt = outcomes
        .iter()
        .filter(|o| o.state == WindowOutcomeState::Wall)
        .count();
    let opt_cnt = outcomes
        .iter()
        .filter(|o| o.state == WindowOutcomeState::Optimal)
        .count();
    let low_cnt = outcomes
        .iter()
        .filter(|o| o.state == WindowOutcomeState::Underused)
        .count();
    let active = state
        .ins_selected_win
        .and_then(|i| outcomes.get(i))
        .or_else(|| {
            outcomes
                .iter()
                .find(|o| o.state == WindowOutcomeState::Wall)
        })
        .or_else(|| outcomes.last());

    let mut bars = div().flex().items_end().gap(px(8.)).w_full().pt(px(8.));
    for item in outcomes {
        let h_frac = (f32::from(item.used_pct) / f32::from(wf_max)).clamp(0.08, 1.0);
        let bg = match item.state {
            WindowOutcomeState::Wall => c(t.warn),
            WindowOutcomeState::Optimal => rgb(accent_rgb),
            WindowOutcomeState::Underused => rgb_a(t.text >> 8, 0.22),
        };
        let is_sel = active.is_some_and(|a| a.index == item.index);
        let cb = on_action.clone();
        let idx = item.index;
        bars = bars.child(
            div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(5.))
                .child(
                    div()
                        .text_size(px(9.5))
                        .text_color(c(if item.used_pct > 100 {
                            t.err
                        } else if item.state == WindowOutcomeState::Wall {
                            t.warn
                        } else {
                            t.text_3
                        }))
                        .child(format!("{}%", item.used_pct)),
                )
                .child(
                    div()
                        .id(gpui::ElementId::Name(format!("ins-wf-{idx}").into()))
                        .w_full()
                        .h(px(98.))
                        .rounded(px(6.))
                        .bg(rgb_a(t.text >> 8, 0.05))
                        .border_1()
                        .border_color(c(if is_sel { t.accent } else { 0x0000_0000 }))
                        .overflow_hidden()
                        .flex()
                        .items_end()
                        .cursor_pointer()
                        .on_click(move |_, w, cx| cb(Action::InsightsPickOutcome(idx), w, cx))
                        .child(div().relative().w_full().h(relative(h_frac)).bg(bg).when(
                            item.state == WindowOutcomeState::Wall,
                            |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .top_0()
                                        .left_0()
                                        .right_0()
                                        .h(px(4.))
                                        .bg(c(t.err)),
                                )
                            },
                        )),
                )
                .child(
                    div()
                        .text_size(px(9.5))
                        .text_color(c(t.text_2))
                        .child(item.label),
                ),
        );
    }

    let mut card = f_card(t)
        .w_full()
        .h_full()
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child("Completed Window Outcomes"),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(c(t.text_3))
                        .child(format!(
                            "{wall_cnt} wall · {opt_cnt} optimal · {low_cnt} low"
                        )),
                ),
        )
        .child(bars);

    if let Some(a) = active {
        let (lbl, tone) = match a.state {
            WindowOutcomeState::Wall => (
                format!("Hit wall · {}m wait", a.lockout_min),
                BadgeTone::Err,
            ),
            WindowOutcomeState::Optimal => ("Well utilized".to_string(), BadgeTone::Ok),
            WindowOutcomeState::Underused => (
                format!("{}% left unspent", 100u16.saturating_sub(a.used_pct)),
                BadgeTone::Neutral,
            ),
        };
        card = card.child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .px(px(12.))
                .py(px(9.))
                .rounded(px(7.))
                .bg(c(t.card_solid))
                .border_1()
                .border_color(c(t.stroke))
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(c(t.text_2))
                        .child(format!(
                            "{} · {}% used · Peak burst {}%",
                            a.label, a.used_pct, a.peak_burst
                        )),
                )
                .child(badge_sm(lbl, tone, false, t)),
        );
    }
    card.into_any_element()
}

fn render_daily_card(
    state: &AppState,
    sel: &[ProviderId],
    report: &crate::analytics::daily_burn::DailyBurnReport,
    active: &[ProviderId],
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let max_d = report.max_day.max(100) as f32;
    let ref_px = (100.0 / max_d * 112.0).round();
    let avg_px = ((report.avg_day.min(report.max_day) as f32) / max_d * 112.0).round();

    let mut cols = div().flex().items_end().gap(px(8.)).w_full().pt(px(14.));
    for day in &report.days {
        let is_sel = state.ins_selected_day == Some(day.day_idx);
        let cb = on_action.clone();
        let di = day.day_idx;
        let mut stack = div()
            .relative()
            .w(px(32.))
            .h(px(112.))
            .rounded(px(5.))
            .bg(rgb_a(t.text >> 8, 0.06))
            .flex()
            .flex_col_reverse()
            .overflow_hidden();
        for p in &day.parts {
            let h_frac = (p.val as f32 / max_d).clamp(0.0, 1.0);
            stack = stack.child(div().w_full().h(relative(h_frac)).bg(rgb(p.color)));
        }
        let mut bar_wrap = div().relative().w(px(32.)).h(px(112.)).flex().items_end();
        if state.ins_compare_prev {
            let gh = (day.prev_sum as f32 / max_d).clamp(0.0, 1.0);
            bar_wrap = bar_wrap.child(
                div()
                    .absolute()
                    .left(px(-3.))
                    .right(px(-3.))
                    .bottom_0()
                    .h(relative(gh))
                    .rounded_t(px(5.))
                    .border_1()
                    .border_color(rgb_a(t.text >> 8, 0.28)),
            );
        }
        bar_wrap = bar_wrap.child(stack);

        cols = cols.child(
            div()
                .id(gpui::ElementId::Name(format!("ins-day-{di}").into()))
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(5.))
                .py(px(3.))
                .rounded(px(6.))
                .cursor_pointer()
                .when(is_sel, |d| d.bg(c(t.accent_soft)))
                .hover(move |s| s.bg(rgb_a(t.text >> 8, 0.05)))
                .on_click(move |_, w, cx| cb(Action::InsightsPickDay(di), w, cx))
                .child(
                    div()
                        .text_size(px(10.))
                        .font_weight(if day.sum > 100 {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::MEDIUM
                        })
                        .text_color(c(if day.sum > 200 {
                            t.err
                        } else if day.sum > 100 {
                            t.warn
                        } else {
                            t.text_3
                        }))
                        .child(format!("{}%", day.sum)),
                )
                .child(bar_wrap)
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(c(t.text_2))
                        .child(day.short),
                ),
        );
    }

    let mut chart_area = div().relative().w_full().child(cols).child(
        div()
            .absolute()
            .left_0()
            .right_0()
            .bottom(px(24. + avg_px))
            .h(px(1.))
            .bg(rgb_a(t.text >> 8, 0.28)),
    );
    if report.max_day > 100 {
        chart_area = chart_area.child(
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom(px(24. + ref_px))
                .h(px(1.))
                .bg(rgb_a(t.warn >> 8, 0.55)),
        );
    }

    let mut card = f_card(t)
        .w_full()
        .h_full()
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child("Daily Burn & Week-over-Week"),
                )
                .child(badge_sm(
                    format!("Avg {}%", report.avg_day),
                    if report.avg_day > 100 {
                        BadgeTone::Warn
                    } else {
                        BadgeTone::Neutral
                    },
                    false,
                    t,
                )),
        )
        .child(chart_area);

    if let Some(di) = state.ins_selected_day
        && let Some(d) = report.days.get(di)
    {
        let parts_str = d
            .parts
            .iter()
            .map(|p| format!("{} {}%", registry::get(p.id).meta.short, p.val))
            .collect::<Vec<_>>()
            .join(" · ");
        let delta = d.sum as i64 - d.prev_sum as i64;
        card = card.child(
            div()
                .flex()
                .flex_wrap()
                .justify_between()
                .gap(px(8.))
                .px(px(12.))
                .py(px(8.))
                .rounded(px(7.))
                .bg(c(t.card_solid))
                .border_1()
                .border_color(c(t.stroke))
                .text_size(px(11.5))
                .child(div().text_color(c(t.text_2)).child(format!(
                    "{} · {}% ({:.1}×) · {}",
                    d.name,
                    d.sum,
                    d.sum as f32 / 100.0,
                    parts_str
                )))
                .child(
                    div()
                        .text_color(c(if delta > 0 { t.warn } else { t.ok }))
                        .child(format!(
                            "{}{} vs prev",
                            if delta >= 0 { "+" } else { "" },
                            delta
                        )),
                ),
        );
    } else {
        card = card.child(div().text_size(px(11.)).text_color(c(t.text_3)).child(
            if state.ins_compare_prev {
                "Outline = previous week · Click any day to break down"
            } else {
                "Click any day to break down providers"
            },
        ));
    }

    if sel.len() >= 2 {
        let vals: Vec<(ProviderId, u32, u32)> = sel
            .iter()
            .map(|&id| {
                let u = state.quota(id, state.ins_window, false).used().unwrap_or(0);
                (id, u32::from(u.max(4)), provider_color(id, active))
            })
            .collect();
        let sum = vals.iter().map(|v| v.1).sum::<u32>().max(1);
        let mut bar = div()
            .flex()
            .gap(px(2.))
            .w_full()
            .h(px(10.))
            .rounded_full()
            .overflow_hidden();
        let mut leg = div().flex().flex_wrap().gap(px(10.));
        for (id, v, col) in vals {
            bar = bar.child(
                div()
                    .h_full()
                    .w(relative(v as f32 / sum as f32))
                    .bg(rgb(col)),
            );
            leg = leg.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(11.))
                    .text_color(c(t.text_2))
                    .child(div().size(px(7.)).rounded_full().bg(rgb(col)))
                    .child(format!(
                        "{} {}%",
                        registry::get(id).meta.short,
                        ((v * 100) + sum / 2) / sum
                    )),
            );
        }
        card = card.child(
            div()
                .pt(px(9.))
                .border_t_1()
                .border_color(c(t.stroke))
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(bar)
                .child(leg),
        );
    }

    card.into_any_element()
}

fn render_heatmap_card(
    state: &AppState,
    active: &[ProviderId],
    sel: &[ProviderId],
    win: usize,
    no_history: bool,
    t: ShellTokens,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let tint = if sel.len() == 1 {
        provider_color(sel[0], active)
    } else {
        t.accent >> 8
    };
    let inputs: Vec<(ProviderId, Option<u8>)> = sel
        .iter()
        .map(|&id| (id, state.quota(id, win, false).remaining))
        .collect();
    let w_hm = compute_weekly_heatmap(&inputs, no_history);
    let m_hm = compute_monthly_heatmap_for_offset(&inputs, no_history, state.ins_hm_month_offset);

    let on_wk = on_action.clone();
    let on_mo = on_action.clone();

    let mut card = f_card(t).w_full().h_full().child(
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c(t.text))
                            .child("Activity Heatmap"),
                    )
                    .child(badge_sm(
                        format!("Peak: {}", w_hm.peak_badge),
                        BadgeTone::Neutral,
                        false,
                        t,
                    )),
            )
            .child(
                seg_group(t)
                    .child(
                        seg_btn(
                            "hm-mode-wk",
                            "Weekly",
                            state.ins_hm_mode == HeatmapMode::Weekly,
                            t,
                        )
                        .on_click(move |_, w, cx| {
                            on_wk(Action::InsightsSetHmMode(HeatmapMode::Weekly), w, cx)
                        }),
                    )
                    .child(
                        seg_btn(
                            "hm-mode-mo",
                            "Monthly",
                            state.ins_hm_mode == HeatmapMode::Monthly,
                            t,
                        )
                        .on_click(move |_, w, cx| {
                            on_mo(Action::InsightsSetHmMode(HeatmapMode::Monthly), w, cx)
                        }),
                    ),
            ),
    );

    let alphas = [0.0, 0.22, 0.42, 0.68, 0.94];
    let cell_info = |label: &str, total: u32, parts: &[(ProviderId, u32)], is_future: bool| {
        if is_future {
            return format!("{label} · upcoming");
        }
        let split = parts
            .iter()
            .filter(|(_, v)| *v > 0)
            .map(|(id, v)| format!("{} {v}%", registry::get(*id).meta.short))
            .collect::<Vec<_>>()
            .join(" · ");
        if split.is_empty() {
            format!("{label} · {total}% burn")
        } else {
            format!("{label} · {total}% burn · {split}")
        }
    };

    let active_info: String;
    if state.ins_hm_mode == HeatmapMode::Monthly {
        let on_prev_m = on_action.clone();
        let on_next_m = on_action.clone();
        let on_today_m = on_action.clone();
        let mut cal = div().flex().flex_col().gap(px(5.));
        cal = cal.child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .text_size(px(11.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .child(
                            f_btn("hm-mo-prev", "‹", BtnVariant::Default, BtnSize::Sm, t).on_click(
                                move |_, w, cx| on_prev_m(Action::InsightsStepHmMonth(-1), w, cx),
                            ),
                        )
                        .child(
                            div()
                                .min_w(px(68.))
                                .flex()
                                .justify_center()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c(t.text))
                                .child(m_hm.month_label.clone()),
                        )
                        .child(
                            f_btn("hm-mo-next", "›", BtnVariant::Default, BtnSize::Sm, t).on_click(
                                move |_, w, cx| on_next_m(Action::InsightsStepHmMonth(1), w, cx),
                            ),
                        ),
                )
                .child(if m_hm.is_current_month {
                    div()
                        .text_color(c(t.text_3))
                        .child("Today highlighted")
                        .into_any_element()
                } else {
                    f_btn(
                        "hm-mo-today",
                        "Current month",
                        BtnVariant::Ghost,
                        BtnSize::Sm,
                        t,
                    )
                    .on_click(move |_, w, cx| on_today_m(Action::InsightsResetHmMonth, w, cx))
                    .into_any_element()
                }),
        );
        let mut hdr = div().flex().gap(px(5.));
        for d in HM_DAYS {
            hdr = hdr.child(
                div()
                    .flex_1()
                    .flex()
                    .justify_center()
                    .text_size(px(9.))
                    .text_color(c(t.text_3))
                    .child(d),
            );
        }
        cal = cal.child(hdr);

        // Pad leading days + chunk into 7-day rows
        let mut slots: Vec<Option<usize>> = vec![None; m_hm.first_dow_mon];
        for i in 0..m_hm.cells.len() {
            slots.push(Some(i));
        }
        while !slots.len().is_multiple_of(7) {
            slots.push(None);
        }
        for week in slots.chunks(7) {
            let mut row = div().flex().gap(px(5.));
            for slot in week {
                match slot {
                    None => row = row.child(div().flex_1().h(px(30.))),
                    Some(idx) => {
                        let cell = &m_hm.cells[*idx];
                        let lvl = intensity_level(cell.total, m_hm.max_burn);
                        let bg = if cell.is_future || lvl == 0 {
                            rgb_a(t.text >> 8, 0.06)
                        } else {
                            rgb_a(tint, alphas[lvl])
                        };
                        let is_sel = state.ins_selected_cell.as_deref() == Some(cell.key.as_str());
                        let key = cell.key.clone();
                        let cb = on_action.clone();
                        row = row.child(
                            div()
                                .id(gpui::ElementId::Name(format!("hm-mo-{}", cell.key).into()))
                                .flex_1()
                                .h(px(30.))
                                .rounded(px(5.))
                                .bg(bg)
                                .border_1()
                                .border_color(if is_sel || cell.is_today {
                                    c(t.text)
                                } else {
                                    c(0x0000_0000)
                                })
                                .hover(move |s| s.border_color(rgb_a(t.text >> 8, 0.55)))
                                .when(cell.is_future, |d| d.opacity(0.32))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_size(px(9.5))
                                .text_color(rgb_a(t.text >> 8, 0.78))
                                .cursor_pointer()
                                .on_click(move |_, w, cx| {
                                    cb(Action::InsightsPickHmCell(key.clone()), w, cx)
                                })
                                .child(format!("{}", idx + 1)),
                        );
                    }
                }
            }
            cal = cal.child(row);
        }
        let picked = state
            .ins_selected_cell
            .as_deref()
            .and_then(|k| m_hm.cells.iter().find(|c| c.key == k))
            .or_else(|| m_hm.cells.iter().find(|c| c.key == m_hm.peak_key))
            .or_else(|| m_hm.cells.first());
        active_info = picked.map_or("—".to_string(), |c| {
            cell_info(&c.label, c.total, &c.parts, c.is_future)
        });
        card = card.child(
            cal.with_animation(
                "hm-morph-mo",
                Animation::new(crate::design::dur_ms(
                    crate::design::MS_HEATMAP_MORPH,
                    state.reduced_motion,
                ))
                .with_easing(ease_out_quint()),
                |el, d| el.opacity(d).mt(px(5. * (1.0 - d))),
            ),
        );
    } else {
        let mut grid = div().flex().flex_col().gap(px(4.));
        let mut hdr = div().flex().gap(px(4.)).child(div().w(px(28.)));
        for lbl in ["12a", "", "4a", "", "8a", "", "12p", "", "4p", "", "8p", ""] {
            hdr = hdr.child(
                div()
                    .flex_1()
                    .flex()
                    .justify_center()
                    .text_size(px(8.5))
                    .text_color(c(t.text_3))
                    .child(lbl),
            );
        }
        hdr = hdr.child(
            div()
                .w(px(32.))
                .flex()
                .justify_end()
                .text_size(px(8.5))
                .text_color(c(t.text_3))
                .child("Sum"),
        );
        grid = grid.child(hdr);

        for (r, row_cells) in w_hm.rows.iter().enumerate() {
            let mut row = div().flex().items_center().gap(px(4.)).child(
                div()
                    .w(px(28.))
                    .text_size(px(9.5))
                    .text_color(c(t.text_3))
                    .child(HM_DAYS[r]),
            );
            for cell in row_cells {
                let lvl = intensity_level(cell.total, w_hm.max_burn);
                let bg = if lvl == 0 {
                    rgb_a(t.text >> 8, 0.06)
                } else {
                    rgb_a(tint, alphas[lvl])
                };
                let is_sel = state.ins_selected_cell.as_deref() == Some(cell.key.as_str());
                let key = cell.key.clone();
                let cb = on_action.clone();
                row = row.child(
                    div()
                        .id(gpui::ElementId::Name(format!("hm-wk-{}", cell.key).into()))
                        .flex_1()
                        .h(px(20.))
                        .rounded(px(4.))
                        .bg(bg)
                        .border_1()
                        .border_color(if is_sel { c(t.text) } else { c(0x0000_0000) })
                        .hover(move |s| s.border_color(rgb_a(t.text >> 8, 0.55)))
                        .cursor_pointer()
                        .on_click(move |_, w, cx| {
                            cb(Action::InsightsPickHmCell(key.clone()), w, cx)
                        }),
                );
            }
            row = row.child(
                div()
                    .w(px(32.))
                    .flex()
                    .justify_end()
                    .text_size(px(9.5))
                    .text_color(c(t.text_3))
                    .child(format!("{}%", w_hm.row_sums[r])),
            );
            grid = grid.child(row);
        }
        let picked = state
            .ins_selected_cell
            .as_deref()
            .and_then(|k| w_hm.rows.iter().flatten().find(|c| c.key == k))
            .or_else(|| w_hm.rows.iter().flatten().find(|c| c.key == w_hm.peak_key));
        active_info = picked.map_or("—".to_string(), |c| {
            cell_info(&c.label, c.total, &c.parts, false)
        });
        card = card.child(
            grid.with_animation(
                "hm-morph-wk",
                Animation::new(crate::design::dur_ms(
                    crate::design::MS_HEATMAP_MORPH,
                    state.reduced_motion,
                ))
                .with_easing(ease_out_quint()),
                |el, d| el.opacity(d).mt(px(5. * (1.0 - d))),
            ),
        );
    }

    let mut legend = div()
        .flex()
        .items_center()
        .gap(px(4.))
        .text_size(px(10.))
        .text_color(c(t.text_3))
        .child("Less");
    for a in alphas {
        legend = legend.child(div().size(px(9.)).rounded(px(2.)).bg(if a == 0.0 {
            rgb_a(t.text >> 8, 0.08)
        } else {
            rgb_a(tint, a)
        }));
    }
    legend = legend.child("More");

    card.child(
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .px(px(10.))
            .py(px(8.))
            .rounded(px(6.))
            .bg(c(t.card_solid))
            .border_1()
            .border_color(c(t.stroke))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(11.))
                    .text_color(c(t.text_2))
                    .child(active_info),
            )
            .child(legend),
    )
    .into_any_element()
}

fn render_routing_card(
    state: &AppState,
    active: &[ProviderId],
    sel: &[ProviderId],
    vel_stats: &[crate::analytics::VelocityStat],
    t: ShellTokens,
) -> AnyElement {
    let solo = if sel.len() == 1 {
        let id = sel[0];
        Some((
            registry::get(id).meta.short,
            state.quota(id, 0, false),
            state.quota(id, 1, false),
            provider_color(id, active),
        ))
    } else {
        None
    };
    let pts = routing_points(vel_stats, solo);
    let max_vel = pts
        .iter()
        .map(|p| p.velocity * 1.28)
        .fold(12.0f32, f32::max);
    let border_col = rgba_from_rgb(t.text >> 8, 0.14);
    let ok_tint = rgba_from_rgb(t.ok >> 8, 0.07);
    let err_tint = rgba_from_rgb(t.err >> 8, 0.06);

    let mut dots = div().absolute().inset_0();
    for pt in &pts {
        let x = (f32::from(pt.remaining) / 100.0).clamp(0.06, 0.94);
        let y = (1.0 - (pt.velocity / max_vel)).clamp(0.12, 0.88);
        let dot_el = div()
            .size(px(11.))
            .flex_none()
            .rounded_full()
            .bg(rgb(pt.color))
            .border_2()
            .border_color(c(t.card_solid));
        let lbl_el = div()
            .text_size(px(10.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(c(t.text))
            .whitespace_nowrap()
            .child(pt.label.clone());
        let marker = div()
            .absolute()
            .top(relative(y))
            .mt(px(-6.))
            .flex()
            .items_center()
            .gap(px(4.));
        let marker = if x > 0.62 {
            marker
                .right(relative(1.0 - x))
                .mr(px(-5.))
                .child(lbl_el)
                .child(dot_el)
        } else {
            marker
                .left(relative(x))
                .ml(px(-5.))
                .child(dot_el)
                .child(lbl_el)
        };
        dots = dots.child(marker);
    }

    f_card(t)
        .w_full()
        .h_full()
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child("Routing Matrix"),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(c(t.text_3))
                        .child("Headroom vs velocity"),
                ),
        )
        .child(
            div()
                .relative()
                .overflow_hidden()
                .w_full()
                .h(px(184.))
                .p(px(10.))
                .rounded(px(7.))
                .bg(c(t.card_solid))
                .border_1()
                .border_color(c(t.stroke))
                .child(
                    canvas(
                        |_, _, _| (),
                        move |b, _, w, _| {
                            let hw = b.size.width * 0.5;
                            let hh = b.size.height * 0.5;
                            // Quadrant fills (subtle top-left alert, bottom-right ideal)
                            w.paint_quad(gpui::fill(
                                gpui::Bounds::new(b.origin, gpui::size(hw, hh)),
                                gpui::rgba(err_tint),
                            ));
                            w.paint_quad(gpui::fill(
                                gpui::Bounds::new(
                                    gpui::point(b.origin.x + hw, b.origin.y + hh),
                                    gpui::size(hw, hh),
                                ),
                                gpui::rgba(ok_tint),
                            ));
                            paint_dashed_line(w, b, 0.5, 0.0, 0.5, 1.0, 1.0, border_col, 14);
                            paint_dashed_line(w, b, 0.0, 0.5, 1.0, 0.5, 1.0, border_col, 18);
                        },
                    )
                    .absolute()
                    .inset_0(),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(6.))
                        .left(px(8.))
                        .text_size(px(9.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.err))
                        .child("Switch away"),
                )
                .child(
                    div()
                        .absolute()
                        .top(px(6.))
                        .right(px(8.))
                        .text_size(px(9.))
                        .text_color(c(t.text_3))
                        .child("Active & healthy"),
                )
                .child(
                    div()
                        .absolute()
                        .bottom(px(6.))
                        .left(px(8.))
                        .text_size(px(9.))
                        .text_color(c(t.text_3))
                        .child("Coast to reset"),
                )
                .child(
                    div()
                        .absolute()
                        .bottom(px(6.))
                        .right(px(8.))
                        .text_size(px(9.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.ok))
                        .child("Best to use now"),
                )
                .child(dots),
        )
        .into_any_element()
}

fn render_resets_card(
    state: &AppState,
    active: &[ProviderId],
    sel: &[ProviderId],
    win: usize,
    t: ShellTokens,
) -> AnyElement {
    let rows = if sel.len() == 1 {
        let id = sel[0];
        let short = registry::get(id).meta.short;
        let col = provider_color(id, active);
        vec![
            make_reset_row(format!("{short} · 5h"), col, state.quota(id, 0, false)),
            make_reset_row(format!("{short} · Weekly"), col, state.quota(id, 1, false)),
        ]
    } else {
        sel.iter()
            .map(|&id| {
                make_reset_row(
                    registry::get(id).meta.short,
                    provider_color(id, active),
                    state.quota(id, win, false),
                )
            })
            .collect()
    };

    let mut list = div().flex().flex_col().gap(px(13.));
    for r in rows {
        let elapsed = r.q.elapsed.min(100);
        let pace_tone = if r.q.unused {
            BadgeTone::Neutral
        } else if r.pace_pct > 150 {
            BadgeTone::Err
        } else if r.pace_pct > 110 {
            BadgeTone::Warn
        } else if r.pace_pct < 90 {
            BadgeTone::Ok
        } else {
            BadgeTone::Neutral
        };
        list = list.child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(5.))
                .child(
                    div()
                        .w_full()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(10.))
                        .text_size(px(12.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(c(t.text))
                                .child(div().size(px(8.)).rounded_full().bg(rgb(r.color)))
                                .child(r.label),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .child(badge_sm(
                                    format!("{}% pace", r.pace_pct),
                                    pace_tone,
                                    false,
                                    t,
                                ))
                                .child(
                                    div()
                                        .text_size(px(11.))
                                        .text_color(c(t.text_2))
                                        .child(r.q.fmt_reset(state.show_clock)),
                                ),
                        ),
                )
                .child(
                    div()
                        .relative()
                        .w_full()
                        .h(px(8.))
                        .rounded_full()
                        .bg(rgb_a(t.text >> 8, 0.10))
                        .child(
                            div()
                                .h_full()
                                .w(relative(f32::from(elapsed) / 100.0))
                                .rounded_full()
                                .bg(rgb_a(r.color, 0.78)),
                        )
                        .child(
                            div()
                                .absolute()
                                .top(px(-3.))
                                .bottom(px(-3.))
                                .left(relative(f32::from(elapsed) / 100.0))
                                .w(px(2.5))
                                .rounded_full()
                                .bg(c(t.text)),
                        ),
                )
                .child(
                    div()
                        .w_full()
                        .flex()
                        .flex_wrap()
                        .justify_between()
                        .gap(px(12.))
                        .text_size(px(10.5))
                        .text_color(c(t.text_3))
                        .child(format!("{elapsed}% elapsed · {} left", r.q.fmt_pct(false)))
                        .child(format!("{} used", r.q.fmt_pct(true))),
                ),
        );
    }

    f_card(t)
        .w_full()
        .h_full()
        .child(
            div()
                .w_full()
                .flex()
                .flex_wrap()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child("Upcoming Resets & Pace"),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(c(t.text_3))
                        .child(if win == 0 { "0h → 5h" } else { "0d → 7d" }),
                ),
        )
        .child(list)
        .into_any_element()
}

fn filter_chip(
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
    dot_rgb: u32,
    active: bool,
    t: ShellTokens,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id.into())
        .flex()
        .items_center()
        .gap(px(6.))
        .px(px(10.))
        .py(px(5.))
        .rounded_full()
        .text_size(px(12.))
        .cursor_pointer()
        .border_1()
        .when(active, |d| {
            d.bg(rgb_a(dot_rgb, 0.16))
                .border_color(rgb_a(dot_rgb, 0.58))
                .text_color(c(t.text))
                .font_weight(FontWeight::SEMIBOLD)
        })
        .when(!active, |d| {
            d.bg(c(t.card_solid))
                .border_color(c(t.stroke))
                .text_color(c(t.text_2))
                .hover(move |s| s.border_color(c(t.stroke_strong)).text_color(c(t.text)))
        })
        .on_click(on_click)
        .child(
            div()
                .size(px(8.))
                .rounded_full()
                .bg(rgb_a(dot_rgb, if active { 1.0 } else { 0.45 })),
        )
        .child(label.into())
}

fn ins_kpi(
    id: &'static str,
    label: &'static str,
    val: String,
    sub: String,
    val_col: u32,
    t: ShellTokens,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .w_full()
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
        .child(
            div()
                .text_size(px(10.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(c(t.text_3))
                .child(label),
        )
        .child(
            div()
                .text_size(px(22.))
                .font_weight(FontWeight::BOLD)
                .text_color(c(val_col))
                .child(val),
        )
        .child(
            div()
                .text_size(px(11.5))
                .text_color(c(t.text_2))
                .truncate()
                .child(sub),
        )
}
