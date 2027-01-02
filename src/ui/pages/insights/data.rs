use std::{cell::RefCell, collections::HashMap, sync::Arc};

use crate::{
    auth::now_epoch_secs,
    domain::{InsightsRange, ProviderId, ThemeId},
    state::AppState,
    storage::{DbHandle, history_repo::snapshots_since},
};

#[derive(PartialEq, Eq)]
struct InsightsCacheKey {
    active: Vec<ProviderId>,
    ins_selected: Option<Vec<ProviderId>>,
    ins_window: usize,
    ins_range: InsightsRange,
    alert_pct: u8,
    history_cleared: bool,
    quota_rems: Vec<(ProviderId, Option<u8>, bool)>,
    theme_id: ThemeId,
    custom_theme: (u32, u32, u32, u32, u32),
}

thread_local! {
    static INS_CACHE: RefCell<Option<(InsightsCacheKey, Arc<InsightsData>)>> =
        const { RefCell::new(None) };
}

pub(super) fn clear_cache() {
    INS_CACHE.with(|c| *c.borrow_mut() = None);
}

pub(super) fn cached_insights_data(state: &AppState) -> Arc<InsightsData> {
    let active = state.active_providers();
    let win = state.ins_window;
    let alert_pct = if win == 0 {
        state.alert_5h_pct
    } else {
        state.alert_wk_pct
    };
    let ct = &state.custom_theme;
    let key = InsightsCacheKey {
        active: active.to_vec(),
        ins_selected: state.ins_selected.clone(),
        ins_window: win,
        ins_range: state.ins_range,
        alert_pct,
        history_cleared: state.history_cleared,
        quota_rems: active
            .iter()
            .map(|&id| {
                let q = state.quota(id, win, false);
                (id, q.remaining, q.unused)
            })
            .collect(),
        theme_id: state.theme_id,
        custom_theme: (ct.bg, ct.card, ct.accent, ct.text, ct.alert),
    };
    INS_CACHE.with(|cache| {
        let mut slot = cache.borrow_mut();
        if let Some((prev_key, prev_data)) = slot.as_ref()
            && *prev_key == key
        {
            return prev_data.clone();
        }
        let built = Arc::new(compute_insights_data(state));
        *slot = Some((key, built.clone()));
        built
    })
}

pub(super) const TIMELINE_STEPS: usize = 28;
pub(super) const SVG_W: f32 = 1000.0;
pub(super) const SVG_H: f32 = 180.0;

pub(super) struct CycleEntry {
    pub(super) id: ProviderId,
    pub(super) col: u32,
    pub(super) used: u8,
    pub(super) hits_zero: bool,
    pub(super) wait_min: u32,
    pub(super) end_idx: usize,
    pub(super) is_current: bool,
}

pub(super) struct TimelineSeries {
    pub(super) id: ProviderId,
    pub(super) col: u32,
    pub(super) end_rem: u8,
    pub(super) seg_polys: Vec<Vec<(f32, f32)>>,
    pub(super) reset_jumps: Vec<(f32, f32)>,
    pub(super) step_vals: Vec<u8>,
}

pub(super) struct InsightsData {
    pub(super) active: Vec<ProviderId>,
    pub(super) sel: Vec<ProviderId>,
    pub(super) is_all: bool,
    pub(super) tl_empty: bool,
    pub(super) cycles: usize,
    pub(super) alert_pct: u8,
    pub(super) series_list: Vec<TimelineSeries>,
    pub(super) limit_hit_pts: Vec<usize>,
    pub(super) limit_hits: usize,
    pub(super) avg_cycle_used: u8,
    pub(super) max_cycle_peak: u8,
    pub(super) share_data: Vec<(ProviderId, u8, u32)>,
    pub(super) top_share: (ProviderId, u8, u32),
    pub(super) filtered_pct: u8,
    pub(super) hour_pcts: Vec<u8>,
    pub(super) max_h_pct: u8,
    pub(super) peak_idx: usize,
    pub(super) peak_pct: u8,
    pub(super) peak_range: &'static str,
    pub(super) recent_cycles: Vec<CycleEntry>,
    pub(super) cap_hits_in_log: usize,
    pub(super) solo_streak: u32,
}

pub(super) fn compute_insights_data(state: &AppState) -> InsightsData {
    let active = state.active_providers().to_vec();
    let win = state.ins_window;
    let range = state.ins_range;
    let alert_pct = if win == 0 {
        state.alert_5h_pct
    } else {
        state.alert_wk_pct
    };
    let sel = state.insights_providers();
    let is_all = state
        .ins_selected
        .as_ref()
        .is_none_or(|v| v.is_empty() || v.len() == active.len());

    let now = now_epoch_secs();
    let range_secs: i64 = match range {
        InsightsRange::H24 => 86_400,
        InsightsRange::D7 => 7 * 86_400,
        InsightsRange::D30 => 30 * 86_400,
        InsightsRange::D90 => 90 * 86_400,
        InsightsRange::Y1 => 365 * 86_400,
        InsightsRange::All => now,
    };
    let since_epoch = (now - range_secs).max(0);
    let span_secs = (now - since_epoch).max(1) as f32;
    let db = (!state.history_cleared)
        .then(DbHandle::open_default)
        .and_then(|r| r.ok());

    let mut series_list = Vec::with_capacity(sel.len());
    let mut limit_hit_pts = Vec::new();
    let mut recent_cycles: Vec<CycleEntry> = Vec::new();
    let mut cycle_used_vals: Vec<u32> = Vec::new();
    let mut max_cycle_peak = 0u8;
    let mut hour_counts = [0u32; 8];
    let mut total_points = 0usize;

    let n = TIMELINE_STEPS;
    for &id in &sel {
        let q_now = state.quota(id, win, false);
        let col = state.series_color(id);
        let rows = db
            .as_ref()
            .and_then(|d| snapshots_since(d, id.0, win, since_epoch).ok())
            .unwrap_or_default();

        // Filter to rows that actually contain a remaining percentage.
        let mut pts: Vec<(i64, u8, Option<i64>)> = rows
            .into_iter()
            .filter_map(|r| r.remaining.map(|rem| (r.captured_at, rem, r.reset_at)))
            .collect();

        // Include live reading at `now` so the chart reflects current state immediately.
        if let Some(live_rem) = q_now.remaining {
            let push_live = pts
                .last()
                .is_none_or(|&(ts, rem, _)| now - ts >= 30 || rem != live_rem);
            if push_live && !state.history_cleared {
                pts.push((now, live_rem, q_now.reset_at));
            }
        }
        if pts.is_empty() {
            continue;
        }
        total_points += pts.len();
        let end_rem = pts.last().map_or(0, |p| p.1);

        // Group real snapshots into cycles keyed by `reset_at` (0 when absent).
        let mut by_cycle: HashMap<i64, Vec<(i64, u8)>> = HashMap::new();
        for &(ts, rem, rst) in &pts {
            let bucket = ((ts.rem_euclid(86_400)) / 10_800) as usize;
            if bucket < 8 {
                hour_counts[bucket] += u32::from(100u8.saturating_sub(rem));
            }
            by_cycle.entry(rst.unwrap_or(0)).or_default().push((ts, rem));
        }

        let latest_rst = pts.last().and_then(|p| p.2).unwrap_or(0);
        for (rst_key, c_pts) in &by_cycle {
            let min_rem = c_pts.iter().map(|p| p.1).min().unwrap_or(100);
            let used = 100u8.saturating_sub(min_rem);
            let hits_zero = min_rem == 0;
            let last_ts = c_pts.last().map_or(now, |p| p.0);
            let end_idx = (((last_ts - since_epoch) as f32 / span_secs) * n as f32)
                .round()
                .clamp(0.0, n as f32) as usize;
            cycle_used_vals.push(u32::from(used));
            if used > max_cycle_peak {
                max_cycle_peak = used;
            }
            recent_cycles.push(CycleEntry {
                id,
                col,
                used,
                hits_zero,
                wait_min: 0,
                end_idx,
                is_current: *rst_key == latest_rst,
            });
        }

        // Map real points onto the SVG polyline (no synthetic noise or interpolation gaps).
        let mut seg_polys: Vec<Vec<(f32, f32)>> = Vec::new();
        let mut reset_jumps: Vec<(f32, f32)> = Vec::new();
        let mut cur_seg: Vec<(f32, f32)> = Vec::new();
        let mut step_vals = vec![end_rem; n + 1];

        for (pi, &(ts, rem, rst)) in pts.iter().enumerate() {
            let frac = ((ts - since_epoch) as f32 / span_secs).clamp(0.0, 1.0);
            let x = frac * SVG_W;
            let y = (1.0 - f32::from(rem) / 100.0) * SVG_H;
            let step = (frac * n as f32).round() as usize;
            if step <= n {
                step_vals[step] = rem;
            }
            if pi > 0 {
                let prev = pts[pi - 1];
                let jumped_reset = rem > prev.1.saturating_add(15)
                    || (rst.is_some() && prev.2.is_some() && rst != prev.2);
                if jumped_reset && !cur_seg.is_empty() {
                    reset_jumps.push((x, y));
                    seg_polys.push(std::mem::take(&mut cur_seg));
                }
            }
            if rem == 0 && step <= n && !limit_hit_pts.contains(&step) {
                limit_hit_pts.push(step);
            }
            cur_seg.push((x, y));
        }
        // If only 1 real snapshot exists so far, draw a short horizontal tick so it is visible.
        if cur_seg.len() == 1 {
            let (x0, y0) = cur_seg[0];
            cur_seg.insert(0, ((x0 - 24.0).max(0.0), y0));
        }
        if !cur_seg.is_empty() {
            seg_polys.push(cur_seg);
        }

        // Fill unvisited earlier step_vals with nearest subsequent real value for clean hover scrubbing.
        let mut fill_v = pts[0].1;
        for sv in &mut step_vals {
            if *sv != end_rem {
                fill_v = *sv;
            } else {
                *sv = fill_v;
            }
        }
        step_vals[n] = end_rem;

        series_list.push(TimelineSeries {
            id,
            col,
            end_rem,
            seg_polys,
            reset_jumps,
            step_vals,
        });
    }

    let tl_empty = state.history_cleared || total_points == 0 || series_list.is_empty();
    let cycles = recent_cycles.len();
    let limit_hits = if tl_empty { 0 } else { limit_hit_pts.len() };
    let avg_cycle_used: u8 = if tl_empty || cycle_used_vals.is_empty() {
        0
    } else {
        (cycle_used_vals.iter().sum::<u32>() / cycle_used_vals.len() as u32) as u8
    };

    // Real usage share from current active remaining %.
    let mut share_raw: Vec<(ProviderId, u32, u32)> = active
        .iter()
        .map(|&id| {
            let q = state.quota(id, win, false);
            let used = q
                .remaining
                .map_or(0u32, |r| u32::from(100u8.saturating_sub(r)));
            (id, used, state.series_color(id))
        })
        .collect();
    share_raw.sort_by_key(|a| std::cmp::Reverse(a.1));
    let share_sum: u32 = share_raw.iter().map(|x| x.1).sum();
    let share_data: Vec<(ProviderId, u8, u32)> = if share_sum == 0 {
        share_raw.iter().map(|&(id, _, col)| (id, 0, col)).collect()
    } else {
        let mut pct_left = 100i32;
        share_raw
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
            .collect()
    };
    let top_share = share_data
        .first()
        .copied()
        .unwrap_or((active[0], 0, state.series_color(active[0])));
    let filtered_pct: u8 = if is_all {
        100
    } else {
        share_data
            .iter()
            .filter(|x| sel.contains(&x.0))
            .map(|x| x.1)
            .sum()
    };

    let hour_short = [
        "12a–3a", "3a–6a", "6a–9a", "9a–12p", "12p–3p", "3p–6p", "6p–9p", "9p–12a",
    ];
    let h_sum: u32 = hour_counts.iter().sum();
    let hour_pcts: Vec<u8> = if h_sum == 0 {
        vec![0; 8]
    } else {
        hour_counts
            .iter()
            .map(|&c| ((c as f32 / h_sum as f32) * 100.0).round() as u8)
            .collect()
    };
    let max_h_pct = hour_pcts.iter().copied().max().unwrap_or(1).max(1);
    let peak_idx = hour_pcts
        .iter()
        .enumerate()
        .max_by_key(|&(_, &p)| p)
        .map_or(0, |(i, _)| i);
    let peak_pct = hour_pcts[peak_idx];
    let peak_range = if h_sum == 0 { "—" } else { hour_short[peak_idx] };

    recent_cycles.sort_by(|a, b| b.end_idx.cmp(&a.end_idx).then_with(|| b.used.cmp(&a.used)));
    recent_cycles.truncate(6);
    let cap_hits_in_log = recent_cycles.iter().filter(|c| c.hits_zero).count();
    let solo_streak = recent_cycles.iter().filter(|c| !c.hits_zero).count() as u32;

    InsightsData {
        active,
        sel,
        is_all,
        tl_empty,
        cycles,
        alert_pct,
        series_list,
        limit_hit_pts,
        limit_hits,
        avg_cycle_used,
        max_cycle_peak,
        share_data,
        top_share,
        filtered_pct,
        hour_pcts,
        max_h_pct,
        peak_idx,
        peak_pct,
        peak_range,
        recent_cycles,
        cap_hits_in_log,
        solo_streak,
    }
}

pub(super) fn format_ago(range: InsightsRange, frac_from_now: f32) -> String {
    match range {
        InsightsRange::H24 => format!("{}h ago", (frac_from_now * 24.0).round().max(1.0) as u32),
        InsightsRange::D7 => format!("{:.1}d ago", frac_from_now * 7.0),
        InsightsRange::D30 => format!("{}d ago", (frac_from_now * 30.0).round().max(1.0) as u32),
        InsightsRange::D90 => format!("{}d ago", (frac_from_now * 90.0).round().max(1.0) as u32),
        InsightsRange::Y1 => format!("{}mo ago", (frac_from_now * 12.0).round().max(1.0) as u32),
        InsightsRange::All => format!("{}mo ago", (frac_from_now * 18.0).round().max(1.0) as u32),
    }
}
