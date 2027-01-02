#![allow(dead_code)]

pub mod cli_probe;
pub mod cred_manager;
pub mod oauth_pkce;

use std::path::PathBuf;

use crate::domain::ProviderId;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthMethodKind {
    LocalCli,
    OAuthPkce,
    ApiKey,
}

impl AuthMethodKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::LocalCli => "local_cli",
            Self::OAuthPkce => "oauth_pkce",
            Self::ApiKey => "api_key",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ResolvedAuth {
    BearerToken(String),
    ApiKey(String),
    LocalCli,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetectedAccount {
    pub provider_id: ProviderId,
    pub method: AuthMethodKind,
    pub label: String,
    pub source_path: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AuthError {
    NotFound,
    Io(String),
    InvalidFormat(String),
    Platform(String),
}

pub fn now_epoch_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

pub fn user_home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
}

/// Parses ISO-8601 / RFC-3339 UTC timestamps (e.g. `2027-01-02T08:30:00Z` or `.123Z`) to epoch secs.
pub fn parse_iso8601_epoch(raw: &str) -> Option<i64> {
    let s = raw.trim();
    if s.len() < 19 {
        return None;
    }
    let year: i64 = s.get(0..4)?.parse().ok()?;
    let month: u32 = s.get(5..7)?.parse().ok()?;
    let day: u32 = s.get(8..10)?.parse().ok()?;
    let hour: i64 = s.get(11..13)?.parse().ok()?;
    let min: i64 = s.get(14..16)?.parse().ok()?;
    let sec: i64 = s.get(17..19)?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    if !(0..=23).contains(&hour) || !(0..=59).contains(&min) || !(0..=60).contains(&sec) {
        return None;
    }
    // Parse optional trailing offset (+HH:MM / -HH:MM) after fractional seconds.
    let tail = s.get(19..)?;
    let offset_secs: i64 = if tail.ends_with('Z') || tail.ends_with('z') {
        0
    } else {
        let tz_pos = tail.find(['+', '-'])?;
        let tz = tail.get(tz_pos..)?;
        let sign: i64 = if tz.starts_with('-') { -1 } else { 1 };
        let tz_h: i64 = tz.get(1..3)?.parse().ok()?;
        let tz_m: i64 = tz
            .get(4..6)
            .or_else(|| tz.get(3..5))
            .and_then(|m| m.parse().ok())
            .unwrap_or(0);
        sign * (tz_h * 3600 + tz_m * 60)
    };

    let days = days_from_civil(year, month, day);
    Some(days * 86_400 + hour * 3_600 + min * 60 + sec - offset_secs)
}

/// Howard Hinnant's civil-from-days inverse: days since 1970-01-01.
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let m = i64::from(m);
    let d = i64::from(d);
    let y = y - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_iso8601_handles_utc_and_offset() {
        assert_eq!(parse_iso8601_epoch("1970-01-01T00:00:00Z"), Some(0));
        assert_eq!(
            parse_iso8601_epoch("2025-01-01T01:00:00+01:00"),
            parse_iso8601_epoch("2025-01-01T00:00:00.000Z")
        );
        assert!(parse_iso8601_epoch("not-a-date").is_none());
    }
}
