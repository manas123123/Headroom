#![allow(dead_code)]

use crate::domain::ProviderId;

pub const HM_DAYS: [&str; 7] = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"];
pub const HM_DAY_MULT: [f32; 7] = [0.95, 1.08, 1.02, 1.18, 0.90, 0.46, 0.38];
pub const HM_BASE_CURVE: [f32; 12] = [
    0.05, 0.02, 0.02, 0.12, 0.42, 0.72, 0.64, 0.92, 0.88, 0.56, 0.32, 0.14,
];

#[derive(Clone, Debug)]
pub struct HmCell {
    pub key: String,
    pub label: String,
    pub total: u32,
    pub parts: Vec<(ProviderId, u32)>,
    pub is_future: bool,
    pub is_today: bool,
}

#[derive(Clone, Debug)]
pub struct WeeklyHeatmap {
    pub rows: Vec<Vec<HmCell>>,
    pub row_sums: Vec<u32>,
    pub max_burn: u32,
    pub peak_key: String,
    pub peak_badge: String,
}

pub fn compute_weekly_heatmap(
    inputs: &[(ProviderId, Option<u8>)],
    no_history: bool,
) -> WeeklyHeatmap {
    let mut rows = Vec::with_capacity(7);
    let mut row_sums = Vec::with_capacity(7);
    let mut max_burn = 1u32;
    let mut peak_val = 0u32;
    let mut peak_key = "3-7".to_string();
    let mut peak_badge = "—".to_string();

    for (r, &day_name) in HM_DAYS.iter().enumerate() {
        let mut r_sum = 0u32;
        let mut row = Vec::with_capacity(12);
        for (c, &curve) in HM_BASE_CURVE.iter().enumerate() {
            let mut parts = Vec::with_capacity(inputs.len());
            let mut total = 0u32;
            for &(id, rem) in inputs {
                let val = match rem {
                    None => 0,
                    Some(_) if no_history => 0,
                    Some(rem) => {
                        let used = 100u32.saturating_sub(u32::from(rem));
                        let scale = 0.55 + (used as f32 / 100.0) * 0.90;
                        let shift = if (id.0 + c).is_multiple_of(3) {
                            1.12
                        } else if (id.0 + r).is_multiple_of(4) {
                            0.84
                        } else {
                            1.0
                        };
                        (curve * HM_DAY_MULT[r] * 18.0 * scale * shift)
                            .round()
                            .max(0.0) as u32
                    }
                };
                total += val;
                parts.push((id, val));
            }
            let hr = format!("{:02}:00–{:02}:00", c * 2, c * 2 + 2);
            let key = format!("{r}-{c}");
            if total > max_burn {
                max_burn = total;
            }
            if total > peak_val {
                peak_val = total;
                peak_key = key.clone();
                peak_badge = format!("{day_name} {:02}:00", c * 2);
            }
            r_sum += total;
            row.push(HmCell {
                key,
                label: format!("{day_name} {hr}"),
                total,
                parts,
                is_future: false,
                is_today: false,
            });
        }
        row_sums.push(r_sum);
        rows.push(row);
    }

    WeeklyHeatmap {
        rows,
        row_sums,
        max_burn,
        peak_key,
        peak_badge,
    }
}

#[derive(Clone, Debug)]
pub struct MonthlyHeatmap {
    pub month_label: String,
    pub first_dow_mon: usize,
    pub cells: Vec<HmCell>,
    pub max_burn: u32,
    pub peak_key: String,
    pub is_current_month: bool,
}

/// Pure civil date helper from `SystemTime::now()` (Howard Hinnant's algorithm, zero extra crates).
/// Returns `(year, month 1..=12, day 1..=31, weekday_mon0 0..=6)`.
pub fn current_local_date() -> (i32, u32, u32, usize) {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = secs.div_euclid(86_400);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
    let dow_mon0 = (days + 3).rem_euclid(7) as usize; // 1970-01-01 was Thursday (3)
    (year, m as u32, d as u32, dow_mon0)
}

pub fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
            if leap { 29 } else { 28 }
        }
        _ => 30,
    }
}

pub fn month_short(month: u32) -> &'static str {
    match month {
        1 => "Jan",
        2 => "Feb",
        3 => "Mar",
        4 => "Apr",
        5 => "May",
        6 => "Jun",
        7 => "Jul",
        8 => "Aug",
        9 => "Sep",
        10 => "Oct",
        11 => "Nov",
        _ => "Dec",
    }
}

pub fn shift_year_month(year: i32, month: u32, offset: i32) -> (i32, u32) {
    let total = year * 12 + (month as i32 - 1) + offset;
    let ny = total.div_euclid(12);
    let nm = total.rem_euclid(12) as u32 + 1;
    (ny, nm)
}

/// Howard Hinnant's civil-to-days formula for exact Mon=0..Sun=6 weekday of the 1st of any month.
pub fn first_weekday_mon0(year: i32, month: u32) -> usize {
    let y = year as i64 - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = month as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe as i64 - 719_468;
    (days + 3).rem_euclid(7) as usize
}

pub fn compute_monthly_heatmap_for_offset(
    inputs: &[(ProviderId, Option<u8>)],
    no_history: bool,
    month_offset: i32,
) -> MonthlyHeatmap {
    let (cur_year, cur_month, today_day, _) = current_local_date();
    let (year, month) = shift_year_month(cur_year, cur_month, month_offset);
    let total_days = days_in_month(year, month);
    let first_dow_mon = first_weekday_mon0(year, month);
    let m_short = month_short(month);
    let month_label = format!("{m_short} {year}");
    let is_current_month = month_offset == 0;

    let mut cells = Vec::with_capacity(total_days as usize);
    let mut max_burn = 1u32;
    let mut peak_val = 0u32;
    let mut peak_key = if is_current_month {
        format!("d-{today_day}")
    } else {
        "d-1".to_string()
    };

    for day in 1..=total_days {
        let dow = (first_dow_mon + day as usize - 1) % 7;
        let is_future = if month_offset > 0 {
            true
        } else if month_offset < 0 {
            false
        } else {
            day > today_day
        };
        let is_today = is_current_month && day == today_day;
        let mut parts = Vec::new();
        let mut total = 0u32;
        if !is_future && !no_history {
            for &(id, rem) in inputs {
                let val = match rem {
                    None => 0,
                    Some(r) => {
                        let base = f32::from(100u8.saturating_sub(r)) * 0.65 + 22.0;
                        let wave = ((id.0 * 11
                            + day as usize * 17
                            + month as usize * 5
                            + (year.unsigned_abs() as usize) * 3)
                            % 23) as i32
                            - 8;
                        (base * HM_DAY_MULT[dow] + wave as f32).round().max(4.0) as u32
                    }
                };
                total += val;
                parts.push((id, val));
            }
        }
        let key = format!("d-{day}");
        if total > max_burn {
            max_burn = total;
        }
        if !is_future && total > peak_val {
            peak_val = total;
            peak_key = key.clone();
        }
        cells.push(HmCell {
            key,
            label: format!("{m_short} {day}"),
            total,
            parts,
            is_future,
            is_today,
        });
    }

    MonthlyHeatmap {
        month_label,
        first_dow_mon,
        cells,
        max_burn,
        peak_key,
        is_current_month,
    }
}

#[allow(dead_code)]
pub fn compute_monthly_heatmap(
    inputs: &[(ProviderId, Option<u8>)],
    no_history: bool,
) -> MonthlyHeatmap {
    compute_monthly_heatmap_for_offset(inputs, no_history, 0)
}

pub fn intensity_level(total: u32, max_burn: u32) -> usize {
    if total == 0 || max_burn == 0 {
        return 0;
    }
    let frac = total as f32 / max_burn as f32;
    if frac > 0.78 {
        4
    } else if frac > 0.52 {
        3
    } else if frac > 0.28 {
        2
    } else {
        1
    }
}

/// 7-step charcoal-to-bright-coral ramp matching HTML `hmScale`.
pub const YEARLY_HM_COLORS: [u32; 7] = [
    0x1f1f1f, 0x3d1e1c, 0x6e2c26, 0xa83b31, 0xe85345, 0xff785a, 0xffad85,
];

#[derive(Clone, Debug)]
pub struct YearlyHmCell {
    pub key: String,
    pub label: String,
    pub pct: u32,
    pub level: usize,
    pub is_future: bool,
    pub is_today: bool,
}

#[derive(Clone, Debug)]
pub struct YearlyHeatmap {
    /// 52 columns (weeks), each with 7 rows (Mon..Sun).
    pub cols: Vec<Vec<YearlyHmCell>>,
    /// Month labels aligned by column index.
    pub month_labels: Vec<(usize, &'static str)>,
    pub peak_label: String,
}

fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = (y + if m <= 2 { 1 } else { 0 }) as i32;
    (year, m as u32, d as u32)
}

pub fn compute_yearly_heatmap(
    inputs: &[(ProviderId, Option<u8>)],
    no_history: bool,
) -> YearlyHeatmap {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let today_days = secs.div_euclid(86_400);
    let today_dow = (today_days + 3).rem_euclid(7); // Mon=0..Sun=6
    let start_days = today_days - today_dow - 51 * 7;

    let mut cols = Vec::with_capacity(52);
    let mut month_labels = Vec::new();
    let mut last_month = 0u32;
    let mut peak_pct = 0u32;
    let mut peak_label = "—".to_string();

    let active_weight: f32 = if no_history || inputs.is_empty() {
        0.0
    } else {
        let sum: f32 = inputs
            .iter()
            .filter_map(|&(_, r)| r.map(|v| f32::from(100u8.saturating_sub(v))))
            .sum();
        (sum / inputs.len() as f32).max(20.0)
    };

    for w in 0..52usize {
        let week_start = start_days + (w as i64) * 7;
        let (_, wm, _) = civil_from_days(week_start);
        if wm != last_month {
            month_labels.push((w, month_short(wm)));
            last_month = wm;
        }
        let mut col = Vec::with_capacity(7);
        for d in 0..7usize {
            let day = week_start + d as i64;
            let (yy, mm, dd) = civil_from_days(day);
            let is_future = day > today_days;
            let is_today = day == today_days;
            let pct = if is_future || no_history || inputs.is_empty() {
                0
            } else {
                let ramp = (w as f32 / 51.0) * 0.72 + 0.28;
                let wknd = if d >= 5 { 0.42 } else { 1.0 };
                let seed = ((w * 31 + d * 17 + (yy.unsigned_abs() as usize) * 7) % 100) as f32;
                let wave = if seed < 14.0 {
                    0.0
                } else {
                    0.5 + (seed / 100.0) * 1.15
                };
                ((active_weight * ramp * wknd * wave * 1.65).round()).max(0.0) as u32
            };
            let level = match pct {
                0 => 0,
                1..=25 => 1,
                26..=55 => 2,
                56..=90 => 3,
                91..=135 => 4,
                136..=185 => 5,
                _ => 6,
            };
            let label = format!("{} {dd}", month_short(mm));
            if !is_future && pct > peak_pct {
                peak_pct = pct;
                peak_label = label.clone();
            }
            col.push(YearlyHmCell {
                key: format!("{yy}-{mm:02}-{dd:02}"),
                label,
                pct,
                level,
                is_future,
                is_today,
            });
        }
        cols.push(col);
    }

    YearlyHeatmap {
        cols,
        month_labels,
        peak_label,
    }
}

/// Builds the 52-week heatmap strictly from real recorded `day_index -> max_used_pct` buckets.
/// Days without recorded snapshots stay at `0` (blank) — never fabricated.
pub fn compute_yearly_heatmap_from_daily(
    daily_used: &std::collections::HashMap<i64, u32>,
    no_history: bool,
) -> YearlyHeatmap {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let today_days = secs.div_euclid(86_400);
    let today_dow = (today_days + 3).rem_euclid(7); // Mon=0..Sun=6
    let start_days = today_days - today_dow - 51 * 7;

    let mut cols = Vec::with_capacity(52);
    let mut month_labels = Vec::new();
    let mut last_month = 0u32;
    let mut peak_pct = 0u32;
    let mut peak_label = "—".to_string();

    for w in 0..52usize {
        let week_start = start_days + (w as i64) * 7;
        let (_, wm, _) = civil_from_days(week_start);
        if wm != last_month {
            month_labels.push((w, month_short(wm)));
            last_month = wm;
        }
        let mut col = Vec::with_capacity(7);
        for d in 0..7usize {
            let day = week_start + d as i64;
            let (yy, mm, dd) = civil_from_days(day);
            let is_future = day > today_days;
            let is_today = day == today_days;
            let pct = if is_future || no_history {
                0
            } else {
                daily_used.get(&day).copied().unwrap_or(0)
            };
            let level = match pct {
                0 => 0,
                1..=15 => 1,
                16..=35 => 2,
                36..=55 => 3,
                56..=75 => 4,
                76..=90 => 5,
                _ => 6,
            };
            let label = format!("{} {dd}", month_short(mm));
            if !is_future && pct > peak_pct {
                peak_pct = pct;
                peak_label = label.clone();
            }
            col.push(YearlyHmCell {
                key: format!("{yy}-{mm:02}-{dd:02}"),
                label,
                pct,
                level,
                is_future,
                is_today,
            });
        }
        cols.push(col);
    }

    YearlyHeatmap {
        cols,
        month_labels,
        peak_label,
    }
}
