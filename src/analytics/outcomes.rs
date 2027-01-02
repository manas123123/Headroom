#![allow(dead_code)]

use crate::domain::{InsightsRange, ProviderId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowOutcomeState {
    Wall,
    Optimal,
    Underused,
}

#[derive(Clone, Debug)]
pub struct WindowOutcome {
    pub index: usize,
    pub label: &'static str,
    pub used_pct: u16,
    pub state: WindowOutcomeState,
    pub lockout_min: u16,
    pub peak_burst: u16,
}

pub fn compute_outcomes(
    sel: &[ProviderId],
    win: usize,
    range: InsightsRange,
    no_history: bool,
) -> Vec<WindowOutcome> {
    let labels: [&'static str; 8] = if win == 0 {
        ["W-8", "W-7", "W-6", "W-5", "W-4", "W-3", "W-2", "W-1"]
    } else {
        [
            "Wk-8", "Wk-7", "Wk-6", "Wk-5", "Wk-4", "Wk-3", "Wk-2", "Wk-1",
        ]
    };
    let seed: usize = sel.iter().map(|id| id.0 * 11 + 5).sum::<usize>()
        + win * 7
        + if range == InsightsRange::D30 { 3 } else { 0 };
    labels
        .into_iter()
        .enumerate()
        .map(|(i, label)| {
            let used_pct = if no_history {
                0
            } else {
                let raw =
                    (seed + i * 29 + if i == 4 { 44 } else { 0 } + if i == 1 { 77 } else { 0 })
                        % 95;
                (36 + raw) as u16
            };
            let state = if used_pct >= 100 {
                WindowOutcomeState::Wall
            } else if used_pct >= 65 {
                WindowOutcomeState::Optimal
            } else {
                WindowOutcomeState::Underused
            };
            let lockout_min = if state == WindowOutcomeState::Wall {
                (18 + ((i * 19 + seed) % 64)) as u16
            } else {
                0
            };
            let peak_burst =
                ((f32::from(used_pct) * 0.28).round() as u16 + ((i * 7) % 10) as u16).clamp(8, 48);
            WindowOutcome {
                index: i,
                label,
                used_pct,
                state,
                lockout_min,
                peak_burst,
            }
        })
        .collect()
}
