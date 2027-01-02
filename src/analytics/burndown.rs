#![allow(dead_code)]

use crate::{
    analytics::VelocityStat,
    domain::{ProviderId, QuotaWindow},
};

pub const HIST_STEPS: usize = 10;

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct BurnDownTrack {
    pub id: ProviderId,
    pub color: u32,
    pub points: Vec<Option<u8>>,
    pub bursts: Vec<u8>,
    pub wall_frac: Option<f32>,
    pub projected_rem: u8,
}

pub fn compute_velocity(
    id: ProviderId,
    q: QuotaWindow,
    win: usize,
    color: u32,
) -> Option<VelocityStat> {
    let rem = q.remaining?;
    let used = 100u8.saturating_sub(rem);
    let hours_total = if win == 0 { 5.0 } else { 168.0 };
    let elapsed_pct = q.elapsed.max(8);
    let elapsed_hrs = ((f32::from(elapsed_pct) / 100.0) * hours_total).max(0.25);
    let rem_hrs = (hours_total - elapsed_hrs).max(0.0);
    let burn_per_hr = if q.unused {
        0.0
    } else {
        f32::from(used) / elapsed_hrs
    };
    let pace_pct = q.pace_pct();
    let hrs_to_empty = if burn_per_hr > 0.05 {
        f32::from(rem) / burn_per_hr
    } else {
        f32::INFINITY
    };
    let hits_wall = !q.unused && (rem == 0 || hrs_to_empty < rem_hrs);
    Some(VelocityStat {
        id,
        q,
        used,
        elapsed_pct,
        elapsed_hrs,
        rem_hrs,
        burn_per_hr,
        pace_pct,
        hrs_to_empty,
        hits_wall,
        color,
    })
}

pub fn compute_track(stat: &VelocityStat, win: usize) -> BurnDownTrack {
    let end = stat.q.remaining.unwrap_or(55);
    let seed = (stat.id.0 as f32 + 1.0) * 2.71 + win as f32 * 1.63;
    let mut points = Vec::with_capacity(HIST_STEPS + 1);
    for i in 0..=HIST_STEPS {
        let t = i as f32 / HIST_STEPS as f32;
        let linear = 100.0 - (100.0 - f32::from(end)) * t;
        let shape = (t * std::f32::consts::PI * 1.6 + seed).sin() * (1.0 - t) * 7.5
            + (1.0 - t) * if t > 0.35 { 4.0 } else { -2.0 };
        let v = if i == 0 {
            100
        } else if i == HIST_STEPS {
            end
        } else {
            (linear + shape).round().clamp(0.0, 100.0) as u8
        };
        points.push(Some(v));
    }
    // Keep burn-down monotonic for realistic level history.
    for i in 1..HIST_STEPS {
        if let (Some(prev), Some(curr)) = (points[i - 1], points[i])
            && curr > prev
        {
            points[i] = Some(prev);
        }
    }
    if let (Some(prev), Some(curr)) = (points[HIST_STEPS - 1], points[HIST_STEPS])
        && curr > prev
    {
        points[HIST_STEPS - 1] = Some((curr.saturating_add(4)).min(100));
    }

    let mut bursts = Vec::with_capacity(HIST_STEPS);
    for i in 1..=HIST_STEPS {
        let delta = match (points[i - 1], points[i]) {
            (Some(a), Some(b)) => a.saturating_sub(b),
            _ => 0,
        };
        bursts.push(delta);
    }

    let wall_frac = if stat.hits_wall && stat.rem_hrs > 0.0 && stat.hrs_to_empty.is_finite() {
        Some((stat.hrs_to_empty / stat.rem_hrs).clamp(0.04, 1.0))
    } else if stat.hits_wall && stat.q.remaining == Some(0) {
        Some(0.04)
    } else {
        None
    };

    let projected_rem = (f32::from(stat.q.remaining.unwrap_or(0)) - stat.burn_per_hr * stat.rem_hrs)
        .round()
        .clamp(0.0, 100.0) as u8;

    BurnDownTrack {
        id: stat.id,
        color: stat.color,
        points,
        bursts,
        wall_frac,
        projected_rem,
    }
}
