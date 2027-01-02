#![allow(dead_code)]

use crate::domain::ProviderId;

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct DailyBurnPart {
    pub id: ProviderId,
    pub val: u32,
    pub prev: u32,
    pub color: u32,
}

#[derive(Clone, Debug)]
pub struct DailyBurnDay {
    pub day_idx: usize,
    pub name: &'static str,
    pub short: &'static str,
    pub parts: Vec<DailyBurnPart>,
    pub sum: u32,
    pub prev_sum: u32,
}

#[derive(Clone, Debug)]
pub struct DailyBurnReport {
    pub days: Vec<DailyBurnDay>,
    pub max_day: u32,
    pub avg_day: u32,
}

pub fn compute_daily_burn(
    inputs: &[(ProviderId, Option<u8>, u32)],
    win: usize,
    compare_prev: bool,
) -> DailyBurnReport {
    const NAMES: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
    const SHORTS: [&str; 7] = ["M", "T", "W", "T", "F", "S", "S"];

    let mut days = Vec::with_capacity(7);
    let mut max_day = 100u32;
    let mut sum_all = 0u32;

    for d in 0..7 {
        let is_wknd = d >= 5;
        let mut parts = Vec::with_capacity(inputs.len());
        let mut sum = 0u32;
        let mut prev_sum = 0u32;
        for &(id, rem, color) in inputs {
            let (val, prev) = match rem {
                None => (0, 0),
                Some(r) => {
                    let used = 100u32.saturating_sub(u32::from(r));
                    let wave = (id.0 * 17
                        + d * 23
                        + if d == 3 { 34 } else { 0 }
                        + if d == 1 { 18 } else { 0 })
                        % 46;
                    let raw = if win == 0 {
                        ((used as f32 * 1.15 + 32.0 + wave as f32)
                            * if is_wknd { 0.52 } else { 1.0 })
                        .round()
                        .max(18.0) as u32
                    } else {
                        ((8.0 + used as f32 * 0.22 + (wave % 14) as f32)
                            * if is_wknd { 0.6 } else { 1.0 })
                        .round()
                        .max(6.0) as u32
                    };
                    let drift = (((id.0 * 7 + d * 13) % 29) as i32 - 12) as f32 / 100.0;
                    let prev = (raw as f32 * (1.0 - drift)).round().max(0.0) as u32;
                    (raw, prev)
                }
            };
            sum += val;
            prev_sum += prev;
            parts.push(DailyBurnPart {
                id,
                val,
                prev,
                color,
            });
        }
        max_day = max_day.max(sum);
        if compare_prev {
            max_day = max_day.max(prev_sum);
        }
        sum_all += sum;
        days.push(DailyBurnDay {
            day_idx: d,
            name: NAMES[d],
            short: SHORTS[d],
            parts,
            sum,
            prev_sum,
        });
    }

    DailyBurnReport {
        days,
        max_day,
        avg_day: (sum_all + 3) / 7,
    }
}
