#![allow(dead_code)]

pub mod burndown;
pub mod daily_burn;
pub mod heatmap;
pub mod outcomes;
pub mod resets;
pub mod routing;

use crate::domain::{InsightsRange, ProviderId, QuotaWindow};

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct HistoryPoint {
    pub value: Option<u8>,
    pub is_gap: bool,
    pub is_reset: bool,
}

pub fn overview_history(range: InsightsRange, remaining: u8) -> Vec<HistoryPoint> {
    let offsets: &[i16] = match range {
        InsightsRange::H24 => &[31, 31, 29, 28, 26, 26, 23, 20, -1, 17, 15, 14, 11, 7, 3, 0],
        InsightsRange::D7 => &[29, 28, 24, 26, 23, -1, 20, -2, 32, 19, 16, 28, 24, 15, 6, 0],
        InsightsRange::D30 | InsightsRange::D90 | InsightsRange::Y1 | InsightsRange::All => {
            &[22, 31, 16, -1, 28, -2, 30, 20, 24, 19, 29, -2, 25, 15, 8, 0]
        }
    };
    offsets
        .iter()
        .map(|&o| match o {
            -1 => HistoryPoint {
                value: None,
                is_gap: true,
                is_reset: false,
            },
            -2 => HistoryPoint {
                value: None,
                is_gap: false,
                is_reset: true,
            },
            d => HistoryPoint {
                value: Some((i16::from(remaining) + d).clamp(0, 100) as u8),
                is_gap: false,
                is_reset: false,
            },
        })
        .collect()
}

pub fn dot_fraction(val: u8, idx: usize) -> f32 {
    (f32::from(val) / 5.0 - idx as f32).clamp(0.0, 1.0)
}

pub fn grid_filled(val: u8, row: usize, col: usize) -> bool {
    col * 4 + (3 - row) < usize::from(val)
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct VelocityStat {
    pub id: ProviderId,
    pub q: QuotaWindow,
    pub used: u8,
    pub elapsed_pct: u8,
    pub elapsed_hrs: f32,
    pub rem_hrs: f32,
    pub burn_per_hr: f32,
    pub pace_pct: u16,
    pub hrs_to_empty: f32,
    pub hits_wall: bool,
    pub color: u32,
}
