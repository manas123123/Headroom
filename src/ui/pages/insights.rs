use crate::{
    design::{ShellTokens, c, dur_ms, rgb_a},
    domain::{InsightsRange, Page, ProviderId},
    providers::registry,
    state::{Action, AppState},
    surfaces::readout::provider_mark_for_bg,
    ui::components::{
        BtnSize, BtnVariant, f_btn, f_card, page_title, rgba_from_rgb, ring_gauge_el, seg_btn,
        seg_group, subtitle, svg_hex_alpha, svg_icon,
    },
};
use gpui::{
    Animation, AnimationExt, AnyElement, FontWeight, div, ease_out_quint, prelude::*, px,
    relative, rgb,
};
use std::f32::consts::PI;

struct CycleEntry {
    id: ProviderId,
    col: u32,
    used: u8,
    hits_zero: bool,
    wait_min: u32,
    end_idx: usize,
    is_current: bool,
}

struct TimelineSeries {
    id: ProviderId,
    col: u32,
    end_rem: u8,
    seg_polys: Vec<Vec<(f32, f32)>>,
    reset_jumps: Vec<(f32, f32)>,
    step_vals: Vec<u8>,
}

pub fn render_insights(
    state: &AppState,
    t: ShellTokens,
    _closing: &crate::ui::shell::ClosingFlags,
    content_width: f32,
    _scale_factor: f32,
    on_action: &(impl Fn(Action, &mut gpui::Window, &mut gpui::App) + 'static + Clone),
) -> AnyElement {
    let active = state.active_providers();
    let win = state.ins_window;
    let range = state.ins_range;
    let alert_pct = if win == 0 {
        state.alert_5h_pct
    } else {
        state.alert_wk_pct
    };

    if active.is_empty() {
        let on_browse = on_action.clone();
        return div()
            .flex()
            .flex_col()
            .gap(px(16.))
            .child(page_title("Insights", t))
            .child(
                f_card(t)
                    .items_center()
                    .py(px(44.))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c(t.text))
                            .child("No providers enabled"),
                    )
                    .child(subtitle(
                        "Enable at least one provider to explore usage patterns and cycles.",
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
    let is_all = state
        .ins_selected
        .as_ref()
        .is_none_or(|v| v.is_empty() || v.len() == active.len());
    let valid_sel: Vec<(ProviderId, u8, bool, u32)> = sel
        .iter()
        .filter_map(|&id| {
            let q = state.quota(id, win, false);
            q.remaining.map(|rem| (id, rem, q.unused, state.series_color(id)))
        })
        .collect();
    let tl_empty = state.history_cleared
        || state.scenario == crate::domain::Scenario::New
        || valid_sel.is_empty();

    // 1. Sawtooth Quota Timeline (N = 28 intervals, contiguous cycles with true vertical resets)
    let n = 28usize;
    let cycles = if win == 0 {
        match range {
            InsightsRange::H24 => 4,
            InsightsRange::D7 => 6,
            InsightsRange::D30 => 8,
            InsightsRange::D90 => 9,
            InsightsRange::Y1 => 10,
            InsightsRange::All => 12,
        }
    } else {
        match range {
            InsightsRange::H24 => 1,
            InsightsRange::D7 => 2,
            InsightsRange::D30 => 4,
            InsightsRange::D90 => 6,
            InsightsRange::Y1 => 8,
            InsightsRange::All => 10,
        }
    };
    let range_seed: usize = match range {
        InsightsRange::H24 => 1,
        InsightsRange::D7 => 2,
        InsightsRange::D30 => 3,
        InsightsRange::D90 => 4,
        InsightsRange::Y1 => 5,
        InsightsRange::All => 6,
    };

    let mut reset_indices = Vec::new();
    if cycles >= 2 {
        for ci in 1..cycles {
            reset_indices.push(((ci as f32 / cycles as f32) * n as f32).round() as usize);
        }
    }
    let mut seg_bounds = Vec::with_capacity(reset_indices.len() + 2);
    seg_bounds.push(0usize);
    seg_bounds.extend(reset_indices.iter().copied());
    seg_bounds.push(n);

    let w_svg = 1000.0_f32;
    let h_svg = 180.0_f32;

    let mut series_list: Vec<TimelineSeries> = Vec::new();
    let mut limit_hit_pts: Vec<usize> = Vec::new();
    let mut cycle_used_vals: Vec<u32> = Vec::new();
    let mut recent_cycles: Vec<CycleEntry> = Vec::new();
    let mut max_cycle_peak = 0u8;

    for &(id, end_rem, unused, col) in &valid_sel {
        let base_used = 100u8.saturating_sub(end_rem);
        let mut seg_polys = Vec::new();
        let mut reset_jumps = Vec::new();
        let mut step_vals = vec![end_rem; n + 1];

        for ci in 0..(seg_bounds.len() - 1) {
            let a = seg_bounds[ci];
            let b = seg_bounds[ci + 1];
            let is_last = ci == seg_bounds.len() - 2;
            let hash = ((id.0 + 1) * 37 + (ci + 1) * 53 + win * 19 + range_seed * 29) % 100;
            let hits_zero = !unused
                && ((is_last && end_rem == 0)
                    || (!is_last
                        && (state.scenario == crate::domain::Scenario::Zero
                            || (base_used >= 35 && hash > 68)
                            || (base_used >= 65 && hash > 45))));
            let target_min: u8 = if is_last {
                end_rem
            } else if hits_zero {
                0
            } else {
                let used_guess = (f32::from(base_used) * 0.8 + (hash % 42) as f32).max(28.0);
                (100.0 - used_guess).round().clamp(8.0, 82.0) as u8
            };

            let used_this_cycle = 100u8.saturating_sub(target_min);
            cycle_used_vals.push(u32::from(used_this_cycle));
            if used_this_cycle > max_cycle_peak {
                max_cycle_peak = used_this_cycle;
            }
            if !is_last || cycles == 1 {
                recent_cycles.push(CycleEntry {
                    id,
                    col,
                    used: used_this_cycle,
                    hits_zero,
                    wait_min: if hits_zero {
                        (14 + ((id.0 * 17 + ci * 23) % 48)) as u32
                    } else {
                        0
                    },
                    end_idx: b,
                    is_current: is_last,
                });
            }

            let span = (b.saturating_sub(a)).max(1) as f32;
            let mut prev = 100u8;
            let mut coords = Vec::with_capacity(b - a + 1);
            for i in a..=b {
                let frac = (i - a) as f32 / span;
                let v = if i == a {
                    100
                } else if i == b {
                    target_min
                } else {
                    let eased = if frac < 0.25 {
                        frac * 0.55
                    } else if frac < 0.72 {
                        0.14 + (frac - 0.25) * 1.38
                    } else {
                        0.79 + (frac - 0.72) * 0.75
                    };
                    let noise = ((id.0 * 17 + i * 31 + ci * 13 + range_seed * 7) % 15) as f32 - 7.0;
                    let raw = 100.0 - f32::from(100 - target_min) * eased + noise;
                    raw.round().clamp(f32::from(target_min), f32::from(prev)) as u8
                };
                prev = v;
                step_vals[i] = v;
                coords.push((
                    (i as f32 / n as f32) * w_svg,
                    (1.0 - f32::from(v) / 100.0) * h_svg,
                ));
            }
            if !is_last {
                reset_jumps.push((
                    (b as f32 / n as f32) * w_svg,
                    (1.0 - f32::from(target_min) / 100.0) * h_svg,
                ));
            }
            if hits_zero {
                limit_hit_pts.push(b);
            }
            seg_polys.push(coords);
        }

        series_list.push(TimelineSeries {
            id,
            col,
            end_rem,
            seg_polys,
            reset_jumps,
            step_vals,
        });
    }

    let limit_hits = if tl_empty { 0 } else { limit_hit_pts.len() };
    let avg_cycle_used: u8 = if tl_empty || cycle_used_vals.is_empty() {
        0
    } else {
        (cycle_used_vals.iter().sum::<u32>() / cycle_used_vals.len() as u32) as u8
    };

    // 2. Provider Share (across all active providers)
    let mut share_raw: Vec<(ProviderId, u32, u32)> = active
        .iter()
        .map(|&id| {
            let q = state.quota(id, win, false);
            let used = q
                .remaining
                .map_or(0u32, |r| u32::from(100u8.saturating_sub(r)).max(8));
            let m = ((id.0 * 13 + win * 7 + range_seed * 11) % 18) as u32;
            let wt = if q.remaining.is_some() {
                (used + m).max(6)
            } else {
                0
            };
            (id, wt, state.series_color(id))
        })
        .collect();
    share_raw.sort_by(|a, b| b.1.cmp(&a.1));
    let share_sum: u32 = share_raw.iter().map(|x| x.1).sum::<u32>().max(1);
    let mut pct_left = 100i32;
    let share_data: Vec<(ProviderId, u8, u32)> = share_raw
        .iter()
        .enumerate()
        .map(|(idx, &(id, wt, col))| {
            let pct = if idx + 1 == share_raw.len() {
                pct_left.max(0) as u8
            } else {
                ((wt as f32 / share_sum as f32) * 100.0).round() as u8
            };
            pct_left -= i32::from(pct);
            (id, pct, col)
        })
        .collect();
    let top_share = share_data
        .first()
        .copied()
        .unwrap_or((active[0], 100, state.series_color(active[0])));
    let filtered_pct: u8 = if is_all {
        100
    } else {
        share_data
            .iter()
            .filter(|x| sel.contains(&x.0))
            .map(|x| x.1)
            .sum()
    };

    // 3. Peak Time (8 x 3h blocks, drives top KPI + 8-bar sparkline)
    let hour_short = [
        "12a–3a", "3a–6a", "6a–9a", "9a–12p", "12p–3p", "3p–6p", "6p–9p", "9p–12a",
    ];
    let base_w: [i32; 8] = [5, 2, 4, 15, 19, 25, 18, 12];
    let shift_seed: i32 = sel.iter().map(|id| id.0 as i32 * 5).sum::<i32>()
        + (win * 3 + range_seed * 2) as i32;
    let raw_h: Vec<i32> = base_w
        .iter()
        .enumerate()
        .map(|(i, &w)| (w + ((shift_seed + i as i32 * 7).rem_euclid(7)) - 3).max(1))
        .collect();
    let h_sum: i32 = raw_h.iter().sum::<i32>().max(1);
    let mut h_left = 100i32;
    let hour_pcts: Vec<u8> = raw_h
        .iter()
        .enumerate()
        .map(|(i, &w)| {
            let p = if i == 7 {
                h_left.max(0) as u8
            } else {
                ((w as f32 / h_sum as f32) * 100.0).round() as u8
            };
            h_left -= i32::from(p);
            p
        })
        .collect();
    let max_h_pct = hour_pcts.iter().copied().max().unwrap_or(1).max(1);
    let peak_idx = hour_pcts
        .iter()
        .enumerate()
        .max_by_key(|&(_, &p)| p)
        .map_or(5, |(i, _)| i);
    let peak_pct = hour_pcts[peak_idx];
    let peak_range = hour_short[peak_idx];

    // Recent Cycles (top 6)
    recent_cycles.sort_by(|a, b| b.end_idx.cmp(&a.end_idx).then_with(|| b.used.cmp(&a.used)));
    recent_cycles.truncate(6);
    let cap_hits_in_log = recent_cycles.iter().filter(|c| c.hits_zero).count();
    let solo_streak: u32 = match range {
        InsightsRange::H24 => 1,
        InsightsRange::D7 => 6,
        InsightsRange::D30 => 19,
        InsightsRange::D90 => 42,
        InsightsRange::Y1 => 64,
        InsightsRange::All => 88,
    };

    // Attached Header
    let on_w0 = on_action.clone();
    let on_w1 = on_action.clone();
    let on_exp = on_action.clone();
    let mut range_seg = seg_group(t);
    for r in InsightsRange::ALL {
        let on_r = on_action.clone();
        range_seg = range_seg.child(
            seg_btn(
                gpui::ElementId::Name(format!("ins-r-{}", r.short_label()).into()),
                r.short_label(),
                range == r,
                t,
            )
            .on_click(move |_, w, cx| on_r(Action::InsightsSetRange(r), w, cx)),
        );
    }

    let header = div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .child(page_title("Insights", t))
        .child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.))
                .child(
                    seg_group(t)
                        .child(seg_btn("ins-w-0", "5h", win == 0, t).on_click(
                            move |_, w, cx| on_w0(Action::InsightsSetWindow(0), w, cx),
                        ))
                        .child(seg_btn("ins-w-1", "Weekly", win == 1, t).on_click(
                            move |_, w, cx| on_w1(Action::InsightsSetWindow(1), w, cx),
                        )),
                )
                .child(range_seg)
                .child(
                    f_btn("ins-export", "Export", BtnVariant::Default, BtnSize::Sm, t)
                        .on_click(move |_, w, cx| on_exp(Action::InsightsExportJson, w, cx)),
                ),
        );

    // Top 4 refined KPI cards with 24×24 icon badges, context pills, and micro-visualizers
    let hit_col = if limit_hits == 0 {
        t.ok
    } else if limit_hits >= 3 {
        t.err
    } else {
        t.warn
    };
    let hit_tag = if limit_hits == 0 {
        if range == InsightsRange::All {
            "none all time".to_string()
        } else {
            format!("none in {}", range.short_label())
        }
    } else if range == InsightsRange::All {
        "all time".to_string()
    } else {
        format!("in last {}", range.short_label())
    };
    let mut pips = div().flex().items_center().gap(px(3.5));
    for i in 0..5usize {
        let lit = i < limit_hits.min(5);
        pips = pips.child(
            div()
                .size(px(5.))
                .rounded_full()
                .bg(if lit { c(hit_col) } else { rgb_a(t.text >> 8, 0.14) }),
        );
    }

    let mut spark = div().flex().items_end().gap(px(2.5)).h(px(18.));
    for (i, &p) in hour_pcts.iter().enumerate() {
        let bh = ((f32::from(p) / f32::from(max_h_pct)) * 18.0).max(4.0);
        spark = spark.child(
            div()
                .w(px(3.))
                .h(px(bh))
                .rounded(px(2.))
                .bg(if i == peak_idx {
                    c(t.accent)
                } else {
                    rgb_a(t.text >> 8, 0.20)
                }),
        );
    }

    let ico_hit = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" width="13" height="13" fill="none"><path d="M8 2.4L14 13H2L8 2.4Z" stroke="#{hex:06x}" stroke-width="1.4" stroke-linejoin="round"/><path d="M8 6.4v3M8 11.2h.01" stroke="#{hex:06x}" stroke-width="1.4" stroke-linecap="round"/></svg>"##,
        hex = hit_col >> 8
    );
    let ico_cyc = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" width="13" height="13" fill="none"><circle cx="8" cy="8" r="5.3" stroke="#{hex:06x}" stroke-width="1.4" stroke-dasharray="22 12" stroke-linecap="round"/></svg>"##,
        hex = t.text_2 >> 8
    );
    let ico_top = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" width="13" height="13" fill="none"><path d="M8 2.2l1.6 3.5 3.8.5-2.8 2.6.7 3.8L8 10.7 4.7 12.6l.7-3.8L2.6 6.2l3.8-.5L8 2.2Z" stroke="#{hex:06x}" stroke-width="1.35" stroke-linejoin="round"/></svg>"##,
        hex = t.text_2 >> 8
    );
    let ico_clk = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" width="13" height="13" fill="none"><circle cx="8" cy="8" r="5.5" stroke="#{hex:06x}" stroke-width="1.4"/><path d="M8 5v3.2l2.1 1.3" stroke="#{hex:06x}" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/></svg>"##,
        hex = t.text_2 >> 8
    );

    let kpi_row = div()
        .flex()
        .gap(px(12.))
        .w_full()
        .child(ins_kpi_card(
            ico_hit,
            rgb_a(hit_col >> 8, 0.14),
            "Limit hits",
            hit_tag,
            div()
                .text_size(px(23.))
                .font_weight(FontWeight::BOLD)
                .text_color(c(hit_col))
                .child(format!("{limit_hits}")),
            Some(pips.into_any_element()),
            t,
        ))
        .child(ins_kpi_card(
            ico_cyc,
            rgb_a(t.text >> 8, 0.07),
            "Avg cycle used",
            "before reset".to_string(),
            div()
                .text_size(px(23.))
                .font_weight(FontWeight::BOLD)
                .text_color(c(t.text))
                .child(format!("{avg_cycle_used}%")),
            Some(ring_gauge_el(
                f32::from(avg_cycle_used) / 100.0,
                22.,
                2.6,
                rgba_from_rgb(t.text >> 8, 0.12),
                t.accent,
            )),
            t,
        ))
        .child(if active.len() >= 2 {
            let (top_id, top_pct, top_col) = top_share;
            ins_kpi_card(
                ico_top,
                rgb_a(t.text >> 8, 0.07),
                "Most used",
                format!("{top_pct}% share"),
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(17.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(c(t.text))
                    .child(provider_mark_for_bg(top_id, 22., t.is_light()))
                    .child(registry::get(top_id).meta.short),
                Some(
                    div()
                        .w(px(44.))
                        .h(px(5.))
                        .rounded_full()
                        .bg(rgb_a(t.text >> 8, 0.10))
                        .overflow_hidden()
                        .child(
                            div()
                                .h_full()
                                .w(relative((f32::from(top_pct) / 100.0).clamp(0.05, 1.0)))
                                .rounded_full()
                                .bg(rgb(top_col)),
                        )
                        .into_any_element(),
                ),
                t,
            )
        } else {
            ins_kpi_card(
                ico_top,
                rgb_a(t.text >> 8, 0.07),
                "Active streak",
                if range == InsightsRange::All {
                    "all time".to_string()
                } else {
                    format!("in last {}", range.short_label())
                },
                div()
                    .text_size(px(23.))
                    .font_weight(FontWeight::BOLD)
                    .text_color(c(t.text))
                    .child(format!("{solo_streak}d")),
                None,
                t,
            )
        })
        .child(ins_kpi_card(
            ico_clk,
            rgb_a(t.text >> 8, 0.07),
            "Peak time",
            format!("{peak_pct}% of usage"),
            div()
                .text_size(px(20.))
                .font_weight(FontWeight::BOLD)
                .text_color(c(t.text))
                .child(peak_range),
            Some(spark.into_any_element()),
            t,
        ));

    // Hero Quota Timeline Card (edge-to-edge, smooth Bezier curves, true vertical resets)
    let mut tl_legend = div().flex().flex_wrap().items_center().gap(px(10.));
    for s in series_list.iter().take(4) {
        tl_legend = tl_legend.child(
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .text_size(px(11.))
                .text_color(c(t.text_2))
                .child(div().w(px(8.)).h(px(3.)).rounded_full().bg(rgb(s.col)))
                .child(registry::get(s.id).meta.short),
        );
    }
    if series_list.len() > 4 {
        tl_legend = tl_legend.child(
            div()
                .text_size(px(10.5))
                .text_color(c(t.text_3))
                .child(format!("+{}", series_list.len() - 4)),
        );
    }

    let x_ticks: Vec<&str> = match range {
        InsightsRange::H24 => vec!["24h ago", "18h ago", "12h ago", "6h ago", "Now"],
        InsightsRange::D7 => vec![
            "7d ago", "6d ago", "5d ago", "4d ago", "3d ago", "2d ago", "1d ago", "Now",
        ],
        InsightsRange::D30 => vec!["30d ago", "22d ago", "15d ago", "7d ago", "Now"],
        InsightsRange::D90 => vec!["90d ago", "68d ago", "45d ago", "22d ago", "Now"],
        InsightsRange::Y1 => vec!["12m ago", "9m ago", "6m ago", "3m ago", "Now"],
        InsightsRange::All => vec!["Start", "1y ago", "6m ago", "2m ago", "Now"],
    };

    let timeline_svg = build_sawtooth_svg(&series_list, alert_pct, t, w_svg, h_svg);
    let chart_w = (content_width - 88.).clamp(280., 1240.);
    let chart_h = 192.0_f32;
    let mut plot = div()
        .relative()
        .flex_1()
        .h(px(chart_h))
        .child(
            div()
                .absolute()
                .inset_0()
                .child(svg_icon(timeline_svg, chart_w, chart_h)),
        )
        .child(
            div()
                .absolute()
                .right(px(4.))
                .bottom(relative(f32::from(alert_pct) / 100.0 + 0.02))
                .text_size(px(9.5))
                .text_color(rgb_a(t.err >> 8, 0.8))
                .child(format!("Alert {alert_pct}%")),
        );
    for &idx in &limit_hit_pts {
        plot = plot.child(
            div()
                .absolute()
                .left(relative(idx as f32 / n as f32))
                .bottom(px(-3.5))
                .ml(px(-3.5))
                .size(px(7.))
                .rounded_full()
                .bg(c(t.err))
                .border_1()
                .border_color(c(t.card)),
        );
    }
    for s in &series_list {
        plot = plot.child(
            div()
                .absolute()
                .right(px(-4.))
                .top(relative(1.0 - f32::from(s.end_rem) / 100.0))
                .mt(px(-4.))
                .size(px(8.))
                .rounded_full()
                .bg(rgb(s.col)),
        );
    }
    // Interactive hover columns & floating tooltip (matches HTML .ins-tl-tip)
    let mut hover_layer = div().absolute().inset_0().flex();
    for hi in 0..=crate::analytics::burndown::HIST_STEPS {
        let on_enter = on_action.clone();
        let on_leave = on_action.clone();
        hover_layer = hover_layer.child(
            div()
                .id(gpui::ElementId::Name(format!("ins-tl-hv-{hi}").into()))
                .flex_1()
                .h_full()
                .on_hover(move |hovered, w, cx| {
                    if *hovered {
                        on_enter(Action::InsightsHoverBurndownEnter(hi), w, cx);
                    } else {
                        on_leave(Action::InsightsHoverBurndownLeave(hi), w, cx);
                    }
                }),
        );
    }
    plot = plot.child(hover_layer);
    if let Some(hi) = state.ins_bd_hover
        && !tl_empty
    {
        let frac = hi as f32 / crate::analytics::burndown::HIST_STEPS as f32;
        let sample_idx = ((frac * n as f32).round() as usize).min(n);
        let tip_hdr = if hi == crate::analytics::burndown::HIST_STEPS {
            "Now".to_string()
        } else {
            let rem_f = 1.0 - frac;
            match range {
                InsightsRange::H24 => format!("{}h ago", (rem_f * 24.0).round().max(1.0) as u32),
                InsightsRange::D7 => format!("{:.1}d ago", rem_f * 7.0),
                InsightsRange::D30 => format!("{}d ago", (rem_f * 30.0).round().max(1.0) as u32),
                InsightsRange::D90 => format!("{}d ago", (rem_f * 90.0).round().max(1.0) as u32),
                InsightsRange::Y1 => format!("{}mo ago", (rem_f * 12.0).round().max(1.0) as u32),
                InsightsRange::All => format!("{}mo ago", (rem_f * 18.0).round().max(1.0) as u32),
            }
        };
        plot = plot.child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(relative(frac))
                .w(px(1.))
                .bg(rgb_a(t.text >> 8, 0.28)),
        );
        for s in &series_list {
            let v = s.step_vals[sample_idx];
            plot = plot.child(
                div()
                    .absolute()
                    .left(relative(frac))
                    .top(relative(1.0 - f32::from(v) / 100.0))
                    .ml(px(-4.))
                    .mt(px(-4.))
                    .size(px(8.))
                    .rounded_full()
                    .bg(rgb(s.col))
                    .border_1()
                    .border_color(c(t.card)),
            );
        }
        let mut tip = div()
            .absolute()
            .top(px(8.))
            .min_w(px(138.))
            .p(px(9.))
            .rounded(px(8.))
            .bg(rgb_a(t.card_solid >> 8, 0.96))
            .border_1()
            .border_color(c(t.stroke_strong))
            .shadow_lg()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .pb(px(3.))
                    .border_b_1()
                    .border_color(c(t.stroke))
                    .text_size(px(10.))
                    .text_color(c(t.text_3))
                    .child(tip_hdr),
            );
        if hi >= 7 {
            tip = tip.right(px(12.));
        } else {
            tip = tip.left(relative((frac + 0.03).min(0.75)));
        }
        for s in series_list.iter().take(5) {
            let v = s.step_vals[sample_idx];
            tip = tip.child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(10.))
                    .text_size(px(11.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(5.))
                            .text_color(c(t.text_2))
                            .child(div().size(px(6.)).rounded_full().bg(rgb(s.col)))
                            .child(registry::get(s.id).meta.short),
                    )
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(c(t.text))
                            .child(format!("{v}%")),
                    ),
            );
        }
        plot = plot.child(tip);
    }

    let hero_card = f_card(t)
        .h(px(292.))
        .flex_none()
        .overflow_hidden()
        .p(px(16.))
        .gap(px(12.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(12.))
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c(t.text))
                                .child("Quota Timeline"),
                        )
                        .child(tl_legend),
                )
                .child(
                    div()
                        .px(px(8.))
                        .py(px(2.))
                        .rounded_full()
                        .bg(rgb_a(t.text >> 8, 0.06))
                        .text_size(px(10.5))
                        .text_color(c(t.text_3))
                        .child(format!(
                            "{} · {}",
                            if win == 0 { "5h" } else { "Weekly" },
                            if range == InsightsRange::All {
                                "All time"
                            } else {
                                range.short_label()
                            }
                        )),
                ),
        )
        .child(if tl_empty {
            div()
                .h(px(216.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.))
                .text_color(c(t.text_3))
                .child("No recorded readings yet.")
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .flex()
                        .gap(px(10.))
                        .child(
                            div()
                                .w(px(32.))
                                .h(px(chart_h))
                                .flex_none()
                                .flex()
                                .flex_col()
                                .justify_between()
                                .items_end()
                                .text_size(px(10.))
                                .text_color(c(t.text_3))
                                .child("100%")
                                .child("50%")
                                .child("0%"),
                        )
                        .child(plot),
                )
                .child(
                    div()
                        .pl(px(42.))
                        .flex()
                        .justify_between()
                        .text_size(px(10.))
                        .text_color(c(t.text_3))
                        .children(x_ticks),
                )
                .into_any_element()
        });

    // Bottom Left: Provider Share Donut (or Cycle Efficiency when solo)
    let on_show_all = on_action.clone();
    let share_card = f_card(t)
        .flex_1()
        .h_full()
        .min_w_0()
        .overflow_hidden()
        .p(px(16.))
        .gap(px(12.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(13.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child(if active.len() >= 2 {
                            "Provider Share"
                        } else {
                            "Cycle Efficiency"
                        }),
                )
                .child(if active.len() >= 2 && !is_all {
                    f_btn("ins-show-all", "Show all", BtnVariant::Default, BtnSize::Sm, t)
                        .on_click(move |_, w, cx| on_show_all(Action::InsightsSelectAll, w, cx))
                        .into_any_element()
                } else {
                    div()
                        .text_size(px(11.))
                        .text_color(c(t.text_3))
                        .child(if active.len() >= 2 {
                            format!("{} providers", active.len())
                        } else {
                            registry::get(active[0]).meta.short.to_string()
                        })
                        .into_any_element()
                }),
        )
        .child(if active.len() >= 2 {
            let mut seg_specs = Vec::new();
            for &(id, pct, col) in &share_data {
                let muted = !is_all && !sel.contains(&id);
                seg_specs.push((pct, col, muted));
            }
            let donut_svg = build_donut_svg(&seg_specs, t);
            let center_sub = if is_all {
                format!("{} active", active.len())
            } else if sel.len() == 1 {
                registry::get(sel[0]).meta.short.to_string()
            } else {
                format!("{} selected", sel.len())
            };
            let mut list = div()
                .id("ins-share-list")
                .flex_1()
                .h_full()
                .min_w_0()
                .min_h_0()
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(6.));
            for &(id, pct, col) in &share_data {
                let is_sel = !is_all && sel.contains(&id);
                let is_muted = !is_all && !sel.contains(&id);
                let on_pick = on_action.clone();
                list = list.child(
                    div()
                        .id(gpui::ElementId::Name(format!("ins-sh-{}", id.0).into()))
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .px(px(10.))
                        .py(px(7.))
                        .rounded(px(9.))
                        .bg(if is_sel {
                            rgb_a(t.accent >> 8, 0.10)
                        } else {
                            rgb_a(t.text >> 8, 0.03)
                        })
                        .border_1()
                        .border_color(if is_sel { c(t.accent) } else { c(t.stroke) })
                        .when(is_muted, |d| d.opacity(0.42))
                        .cursor_pointer()
                        .hover(move |s| s.border_color(c(t.stroke_strong)))
                        .on_click(move |_, w, cx| {
                            on_pick(Action::InsightsToggleProvider(id), w, cx)
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(7.))
                                .min_w_0()
                                .child(div().size(px(8.)).rounded_full().bg(rgb(col)))
                                .child(provider_mark_for_bg(id, 18., t.is_light()))
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(c(t.text))
                                        .truncate()
                                        .child(registry::get(id).meta.short),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(c(t.text))
                                .child(format!("{pct}%")),
                        ),
                );
            }
            div()
                .flex_1()
                .flex()
                .items_center()
                .gap(px(18.))
                .child(
                    div()
                        .relative()
                        .size(px(140.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(svg_icon(donut_svg, 140., 140.))
                        .child(
                            div()
                                .absolute()
                                .inset_0()
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .child(
                                    div()
                                        .text_size(px(20.))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(c(t.text))
                                        .child(format!("{filtered_pct}%")),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .text_color(c(t.text_3))
                                        .child(center_sub),
                                ),
                        ),
                )
                .child(list)
                .into_any_element()
        } else {
            let eff_svg = build_donut_svg(&[(avg_cycle_used, t.accent >> 8, false)], t);
            div()
                .flex_1()
                .flex()
                .items_center()
                .gap(px(18.))
                .child(
                    div()
                        .relative()
                        .size(px(140.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(svg_icon(eff_svg, 140., 140.))
                        .child(
                            div()
                                .absolute()
                                .inset_0()
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .child(
                                    div()
                                        .text_size(px(20.))
                                        .font_weight(FontWeight::BOLD)
                                        .text_color(c(t.text))
                                        .child(format!("{avg_cycle_used}%")),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .text_color(c(t.text_3))
                                        .child("avg used"),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(solo_stat_row("Completed cycles", format!("{cycles}"), t.text, t))
                        .child(solo_stat_row(
                            "Avg unspent",
                            format!("{}%", 100u8.saturating_sub(avg_cycle_used)),
                            t.text,
                            t,
                        ))
                        .child(solo_stat_row(
                            "Peak cycle",
                            format!("{max_cycle_peak}%"),
                            if max_cycle_peak >= 100 { t.err } else { t.text },
                            t,
                        )),
                )
                .into_any_element()
        });

    // Bottom Right: Recent Cycles compact log
    let mut cyc_list = div()
        .id("ins-cyc-list")
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(6.));
    for (ci, ce) in recent_cycles.iter().enumerate() {
        let meta = registry::get(ce.id).meta;
        let when_str = if ce.is_current {
            "Now".to_string()
        } else {
            let frac = 1.0 - ce.end_idx as f32 / n as f32;
            match range {
                InsightsRange::H24 => format!("{}h ago", (frac * 24.0).round().max(1.0) as u32),
                InsightsRange::D7 => format!("{:.1}d ago", frac * 7.0),
                InsightsRange::D30 => format!("{}d ago", (frac * 30.0).round().max(1.0) as u32),
                InsightsRange::D90 => format!("{}d ago", (frac * 90.0).round().max(1.0) as u32),
                InsightsRange::Y1 => format!("{}mo ago", (frac * 12.0).round().max(1.0) as u32),
                InsightsRange::All => format!("{}mo ago", (frac * 18.0).round().max(1.0) as u32),
            }
        };
        let bar_col = if ce.hits_zero {
            c(t.err)
        } else if ce.used >= 60 {
            rgb(ce.col).into()
        } else {
            rgb_a(t.text >> 8, 0.34)
        };
        let (tag_lbl, tag_fg, tag_bg) = if ce.hits_zero {
            ("Hit cap", c(t.err), rgb_a(t.err >> 8, 0.15))
        } else if ce.used >= 65 {
            ("Optimal", c(t.ok), rgb_a(t.ok >> 8, 0.13))
        } else {
            ("Spare", c(t.text_3), rgb_a(t.text >> 8, 0.07))
        };
        cyc_list = cyc_list.child(
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(10.))
                .py(px(7.))
                .rounded(px(9.))
                .bg(rgb_a(t.text >> 8, 0.03))
                .border_1()
                .border_color(c(t.stroke))
                .hover(move |s| {
                    s.border_color(c(t.stroke_strong))
                        .bg(rgb_a(t.text >> 8, 0.055))
                })
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .w(px(128.))
                        .flex_none()
                        .child(provider_mark_for_bg(ce.id, 18., t.is_light()))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_size(px(12.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(c(t.text))
                                        .truncate()
                                        .child(meta.short),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.))
                                        .text_color(c(t.text_3))
                                        .child(if ce.hits_zero && ce.wait_min > 0 {
                                            format!("{when_str} · {}m wait", ce.wait_min)
                                        } else {
                                            when_str
                                        }),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .h(px(5.))
                        .rounded_full()
                        .bg(rgb_a(t.text >> 8, 0.08))
                        .overflow_hidden()
                        .child(
                            div()
                                .h_full()
                                .rounded_full()
                                .bg(bar_col)
                                .with_animation(
                                    gpui::ElementId::Name(
                                        format!("ins-cb-{win}-{range:?}-{ci}").into(),
                                    ),
                                    Animation::new(dur_ms(320, state.reduced_motion))
                                        .with_easing(ease_out_quint()),
                                    {
                                        let target = (f32::from(ce.used) / 100.0).max(0.04);
                                        move |el, d| el.w(relative(target * d))
                                    },
                                ),
                        ),
                )
                .child(
                    div()
                        .w(px(36.))
                        .flex_none()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child(format!("{}%", ce.used)),
                )
                .child(
                    div()
                        .px(px(7.))
                        .py(px(2.))
                        .rounded_full()
                        .bg(tag_bg)
                        .text_size(px(10.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(tag_fg)
                        .whitespace_nowrap()
                        .child(tag_lbl),
                ),
        );
    }

    let cycles_card = f_card(t)
        .flex_1()
        .h_full()
        .min_w_0()
        .overflow_hidden()
        .p(px(16.))
        .gap(px(12.))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(px(13.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(c(t.text))
                        .child("Recent Cycles"),
                )
                .child(
                    div()
                        .px(px(8.))
                        .py(px(2.))
                        .rounded_full()
                        .bg(if cap_hits_in_log > 0 {
                            rgb_a(t.err >> 8, 0.13)
                        } else {
                            rgb_a(t.ok >> 8, 0.11)
                        })
                        .text_size(px(10.5))
                        .text_color(c(if cap_hits_in_log > 0 { t.err } else { t.ok }))
                        .child(if cap_hits_in_log > 0 {
                            format!("{cap_hits_in_log} hit cap")
                        } else {
                            "No cap hits".to_string()
                        }),
                ),
        )
        .child(if tl_empty || recent_cycles.is_empty() {
            div()
                .flex_1()
                .min_h(px(140.))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.))
                .text_color(c(t.text_3))
                .child("No completed cycles yet.")
                .into_any_element()
        } else {
            cyc_list.into_any_element()
        });

    let bottom_row = div()
        .flex()
        .gap(px(14.))
        .w_full()
        .h(px(268.))
        .flex_none()
        .child(share_card)
        .child(cycles_card);

    div()
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(header)
        .child(kpi_row.with_animation(
            gpui::ElementId::Name(format!("ins-kpi-{win}-{range:?}").into()),
            Animation::new(dur_ms(220, state.reduced_motion)).with_easing(ease_out_quint()),
            |el, d| el.opacity(0.25 + 0.75 * d).mt(px(6. * (1.0 - d))),
        ))
        .child(hero_card.with_animation(
            gpui::ElementId::Name(format!("ins-hero-{win}-{range:?}").into()),
            Animation::new(dur_ms(260, state.reduced_motion)).with_easing(ease_out_quint()),
            |el, d| {
                let p = ((d - 0.1) / 0.9).clamp(0.0, 1.0);
                el.opacity(0.2 + 0.8 * p).mt(px(6. * (1.0 - p)))
            },
        ))
        .child(bottom_row.with_animation(
            gpui::ElementId::Name(format!("ins-bot-{win}-{range:?}").into()),
            Animation::new(dur_ms(300, state.reduced_motion)).with_easing(ease_out_quint()),
            |el, d| {
                let p = ((d - 0.18) / 0.82).clamp(0.0, 1.0);
                el.opacity(0.2 + 0.8 * p).mt(px(6. * (1.0 - p)))
            },
        ))
        .into_any_element()
}

fn ins_kpi_card(
    icon_svg: String,
    icon_bg: gpui::Rgba,
    label: &'static str,
    pill: String,
    value: gpui::Div,
    right_vis: Option<AnyElement>,
    t: ShellTokens,
) -> gpui::Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .justify_between()
        .gap(px(11.))
        .px(px(15.))
        .py(px(13.))
        .rounded(px(12.))
        .bg(c(t.card))
        .border_1()
        .border_color(c(t.stroke))
        .shadow(crate::design::card_shadows(t))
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
                        .gap(px(8.))
                        .min_w_0()
                        .child(
                            div()
                                .size(px(24.))
                                .flex_none()
                                .rounded(px(7.))
                                .bg(icon_bg)
                                .flex()
                                .items_center()
                                .justify_center()
                                .child(svg_icon(icon_svg, 13., 13.)),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(c(t.text_2))
                                .truncate()
                                .child(label),
                        ),
                )
                .child(
                    div()
                        .px(px(7.))
                        .py(px(2.))
                        .rounded_full()
                        .bg(rgb_a(t.text >> 8, 0.05))
                        .text_size(px(10.5))
                        .text_color(c(t.text_3))
                        .whitespace_nowrap()
                        .child(pill),
                ),
        )
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .child(value)
                .when_some(right_vis, |d, el| d.child(el)),
        )
}

fn solo_stat_row(label: &'static str, value: String, fg: u32, t: ShellTokens) -> gpui::Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(10.))
        .px(px(12.))
        .py(px(9.))
        .rounded(px(9.))
        .bg(rgb_a(t.text >> 8, 0.03))
        .border_1()
        .border_color(c(t.stroke))
        .text_size(px(12.))
        .child(div().text_color(c(t.text_2)).child(label))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(c(fg))
                .child(value),
        )
}

fn build_sawtooth_svg(
    series: &[TimelineSeries],
    alert_pct: u8,
    t: ShellTokens,
    w: f32,
    h: f32,
) -> String {
    let (grid_hex, _) = svg_hex_alpha(t.text);
    let (err_hex, _) = svg_hex_alpha(t.err);
    let mut defs = String::new();
    let mut body = String::new();

    for v in [0.0_f32, 50.0, 100.0] {
        let y = (1.0 - v / 100.0) * h;
        body.push_str(&format!(
            r#"<line x1="0" y1="{y:.1}" x2="{w:.1}" y2="{y:.1}" stroke="{grid_hex}" stroke-opacity="0.08" stroke-width="1"/>"#
        ));
    }
    let alert_y = (1.0 - f32::from(alert_pct) / 100.0) * h;
    body.push_str(&format!(
        r#"<line x1="0" y1="{alert_y:.1}" x2="{w:.1}" y2="{alert_y:.1}" stroke="{err_hex}" stroke-opacity="0.34" stroke-width="1" stroke-dasharray="4 4"/>"#
    ));

    for s in series {
        let col_hex = format!("#{:06x}", s.col);
        defs.push_str(&format!(
            r#"<linearGradient id="g{id}" x1="0" y1="0" x2="0" y2="1"><stop offset="0%" stop-color="{col_hex}" stop-opacity="0.14"/><stop offset="100%" stop-color="{col_hex}" stop-opacity="0.00"/></linearGradient>"#,
            id = s.id.0
        ));
        for coords in &s.seg_polys {
            if coords.is_empty() {
                continue;
            }
            let mut d = format!("M{:.1},{:.1}", coords[0].0, coords[0].1);
            for i in 1..coords.len() {
                let p0 = coords[i - 1];
                let p1 = coords[i];
                let cx = (p0.0 + p1.0) * 0.5;
                d.push_str(&format!(
                    " C{cx:.1},{:.1} {cx:.1},{:.1} {:.1},{:.1}",
                    p0.1, p1.1, p1.0, p1.1
                ));
            }
            let first = coords[0];
            let last = coords[coords.len() - 1];
            let area = format!("{d} L{:.1},{h:.1} L{:.1},{h:.1} Z", last.0, first.0);
            body.push_str(&format!(
                r#"<path d="{area}" fill="url(#g{id})"/><path d="{d}" fill="none" stroke="{col_hex}" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"#,
                id = s.id.0
            ));
        }
        for &(jx, jy_low) in &s.reset_jumps {
            body.push_str(&format!(
                r#"<line x1="{jx:.1}" y1="{jy_low:.1}" x2="{jx:.1}" y2="0" stroke="{col_hex}" stroke-opacity="0.34" stroke-width="1.2" stroke-dasharray="2 3"/>"#
            ));
        }
    }

    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{rw:.0}" height="{rh:.0}" viewBox="0 0 {w:.0} {h:.0}" preserveAspectRatio="none"><defs>{defs}</defs>{body}</svg>"#,
        rw = w * 2.0,
        rh = h * 2.0,
    )
}

fn build_donut_svg(segs: &[(u8, u32, bool)], t: ShellTokens) -> String {
    let r = 52.0_f32;
    let circ = 2.0 * PI * r;
    let (trk_hex, _) = svg_hex_alpha(t.text);
    let mut circles = format!(
        r#"<circle cx="70" cy="70" r="{r}" fill="none" stroke="{trk_hex}" stroke-opacity="0.08" stroke-width="15"/>"#
    );
    let mut offset = 0.0_f32;
    let gap = if segs.len() > 1 { 2.5 } else { 0.0 };
    for &(pct, col, muted) in segs {
        let raw_len = (f32::from(pct) / 100.0) * circ;
        let draw_len = (raw_len - gap).max(0.0);
        let col_hex = format!("#{:06x}", col);
        let op = if muted { 0.24 } else { 1.0 };
        circles.push_str(&format!(
            r#"<circle cx="70" cy="70" r="{r}" fill="none" stroke="{col_hex}" stroke-opacity="{op:.2}" stroke-width="15" stroke-dasharray="{draw_len:.2} {:.2}" stroke-dashoffset="{:.2}" transform="rotate(-90 70 70)"/>"#,
            (circ - draw_len).max(0.0),
            -offset
        ));
        offset += raw_len;
    }
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="560" height="560" viewBox="0 0 140 140">{circles}</svg>"#
    )
}
