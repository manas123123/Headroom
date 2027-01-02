use std::{cell::RefCell, sync::Arc};

use crate::{
    domain::{InsightsRange, ProviderId, Scenario, ThemeId},
    state::AppState,
};

#[derive(PartialEq, Eq)]
struct InsightsCacheKey {
    active: Vec<ProviderId>,
    ins_selected: Option<Vec<ProviderId>>,
    ins_window: usize,
    ins_range: InsightsRange,
    alert_pct: u8,
    history_cleared: bool,
    scenario: Scenario,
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
        scenario: state.scenario,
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
    let valid_sel: Vec<(ProviderId, u8, bool, u32)> = sel
        .iter()
        .filter_map(|&id| {
            let q = state.quota(id, win, false);
            q.remaining
                .map(|rem| (id, rem, q.unused, state.series_color(id)))
        })
        .collect();
    let tl_empty = state.history_cleared
        || state.scenario == Scenario::New
        || valid_sel.is_empty();

    let n = TIMELINE_STEPS;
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

    let mut series_list = Vec::with_capacity(valid_sel.len());
    let mut limit_hit_pts = Vec::new();
    let mut cycle_used_vals = Vec::new();
    let mut recent_cycles = Vec::new();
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
                        && (state.scenario == Scenario::Zero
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
            for (i, slot) in step_vals.iter_mut().enumerate().take(b + 1).skip(a) {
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
                *slot = v;
                coords.push((
                    (i as f32 / n as f32) * SVG_W,
                    (1.0 - f32::from(v) / 100.0) * SVG_H,
                ));
            }
            if !is_last {
                reset_jumps.push((
                    (b as f32 / n as f32) * SVG_W,
                    (1.0 - f32::from(target_min) / 100.0) * SVG_H,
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
    share_raw.sort_by_key(|a| std::cmp::Reverse(a.1));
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
