#![allow(dead_code)]

use crate::{analytics::VelocityStat, domain::QuotaWindow};

#[derive(Clone, Debug)]
pub struct RoutingPoint {
    pub label: String,
    pub remaining: u8,
    pub velocity: f32,
    pub color: u32,
}

pub fn routing_points(
    stats: &[VelocityStat],
    solo_windows: Option<(&str, QuotaWindow, QuotaWindow, u32)>,
) -> Vec<RoutingPoint> {
    if let Some((short, q5, qw, col)) = solo_windows {
        let mut pts = Vec::new();
        for (wi, q, lbl) in [(0usize, q5, "5h"), (1usize, qw, "Wk")] {
            if let Some(rem) = q.remaining {
                let used = 100u8.saturating_sub(rem);
                let total_h = if wi == 0 { 5.0 } else { 168.0 };
                let elapsed_h = ((f32::from(q.elapsed.max(8)) / 100.0) * total_h).max(0.25);
                let vel = if q.unused {
                    0.0
                } else {
                    f32::from(used) / elapsed_h
                };
                pts.push(RoutingPoint {
                    label: format!("{short} {lbl}"),
                    remaining: rem,
                    velocity: vel,
                    color: col,
                });
            }
        }
        return pts;
    }
    stats
        .iter()
        .filter_map(|v| {
            let rem = v.q.remaining?;
            Some(RoutingPoint {
                label: crate::providers::registry::get(v.id).meta.short.to_string(),
                remaining: rem,
                velocity: v.burn_per_hr,
                color: v.color,
            })
        })
        .collect()
}
