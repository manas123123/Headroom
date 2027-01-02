#![allow(dead_code)]

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaceKind {
    Ahead,
    OnPace,
    Reserve,
}

impl PaceKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ahead => "Ahead of pace",
            Self::OnPace => "On pace",
            Self::Reserve => "In reserve",
        }
    }

    #[allow(dead_code)]
    pub fn short_label(self) -> &'static str {
        match self {
            Self::Ahead => "Ahead",
            Self::OnPace => "On pace",
            Self::Reserve => "Reserve",
        }
    }
}

use super::provider::{ConnectionState, ProviderId};

#[derive(Clone, Copy, Debug)]
pub struct QuotaWindow {
    pub remaining: Option<u8>,
    pub reset: Option<&'static str>,
    pub clock: Option<&'static str>,
    pub reset_at: Option<i64>,
    pub elapsed: u8,
    pub unused: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct ProviderSnapshot {
    pub provider_id: ProviderId,
    pub captured_at: i64,
    pub connection: ConnectionState,
    pub windows: [QuotaWindow; 2],
    pub credits: Option<u32>,
    pub resets_avail: Option<u32>,
}

pub fn fmt_countdown_secs(secs: i64) -> String {
    if secs <= 0 {
        return "now".to_string();
    }
    let total_mins = secs / 60;
    let days = total_mins / (60 * 24);
    let hours = (total_mins / 60) % 24;
    let mins = total_mins % 60;
    if days > 0 {
        format!("{days}d {hours}h")
    } else if hours > 0 {
        format!("{hours}h {mins}m")
    } else {
        format!("{mins}m")
    }
}

impl QuotaWindow {
    pub fn used(self) -> Option<u8> {
        self.remaining.map(|r| 100u8.saturating_sub(r))
    }

    pub fn display_value(self, show_used: bool) -> Option<u8> {
        if show_used {
            self.used()
        } else {
            self.remaining
        }
    }

    pub fn pace(self) -> Option<PaceKind> {
        let rem = self.remaining?;
        if self.unused {
            return None;
        }
        let diff = (100i16 - i16::from(rem)) - i16::from(self.elapsed);
        if diff > 10 {
            Some(PaceKind::Ahead)
        } else if diff < -10 {
            Some(PaceKind::Reserve)
        } else {
            Some(PaceKind::OnPace)
        }
    }

    pub fn pace_pct(self) -> u16 {
        let Some(used) = self.used() else {
            return 0;
        };
        if self.unused {
            return 0;
        }
        let elapsed = u16::from(self.elapsed.max(1));
        ((u16::from(used) * 100) + (elapsed / 2)) / elapsed
    }

    pub fn fmt_pct(self, show_used: bool) -> String {
        match self.display_value(show_used) {
            Some(v) => format!("{v}%"),
            None => "—".to_string(),
        }
    }

    pub fn fmt_reset(self, show_clock: bool) -> String {
        if self.unused {
            return "Unused".to_string();
        }
        match if show_clock { self.clock } else { self.reset } {
            Some(s) if show_clock => format!("at {s}"),
            Some(s) => format!("in {s}"),
            None if self.reset_at.is_some() => {
                let target = self.reset_at.unwrap_or(0);
                let now = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .map(|d| d.as_secs() as i64)
                    .unwrap_or(0);
                let diff = target.saturating_sub(now);
                format!("in {}", fmt_countdown_secs(diff))
            }
            None if self.remaining.is_none() => "Unavailable".to_string(),
            None => String::new(),
        }
    }
}
