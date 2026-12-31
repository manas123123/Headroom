#![allow(dead_code)]

use crate::domain::QuotaWindow;

#[derive(Clone, Debug)]
pub struct ResetRow {
    pub label: String,
    pub color: u32,
    pub q: QuotaWindow,
    pub pace_pct: u16,
}

pub fn make_reset_row(label: impl Into<String>, color: u32, q: QuotaWindow) -> ResetRow {
    ResetRow {
        label: label.into(),
        color,
        q,
        pace_pct: q.pace_pct(),
    }
}
