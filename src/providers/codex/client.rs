use serde::Deserialize;

use crate::{
    auth::{now_epoch_secs, parse_iso8601_epoch},
    domain::{ConnectionState, ProviderId, ProviderSnapshot, QuotaWindow},
    providers::adapter::{FetchError, http_status_error},
};

#[derive(Deserialize)]
struct CodexUsageResponse {
    #[serde(default)]
    rate_limit: Option<CodexRateLimit>,
    #[serde(default)]
    credits: Option<CodexCredits>,
}

#[derive(Deserialize)]
struct CodexRateLimit {
    #[serde(default)]
    primary_window: Option<CodexWindow>,
    #[serde(default)]
    secondary_window: Option<CodexWindow>,
}

#[derive(Deserialize)]
struct CodexWindow {
    #[serde(default)]
    used_percent: f64,
    #[serde(default)]
    limit_window_seconds: Option<i64>,
    #[serde(default)]
    reset_after_seconds: Option<i64>,
    #[serde(default)]
    reset_at: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct CodexCredits {
    #[serde(default)]
    balance: Option<serde_json::Value>,
}

pub fn fetch_usage(base_url: &str, token: &str) -> Result<ProviderSnapshot, FetchError> {
    let url = format!("{}/wham/usage", base_url.trim_end_matches('/'));
    let resp = ureq::get(&url)
        .set("Authorization", &format!("Bearer {token}"))
        .set("Accept", "application/json")
        .call();
    match resp {
        Ok(ok) => {
            let body = ok
                .into_string()
                .map_err(|e| FetchError::Parse(e.to_string()))?;
            parse_usage_json(&body, now_epoch_secs())
        }
        Err(ureq::Error::Status(code, r)) => {
            Err(http_status_error(code, r.into_string().unwrap_or_default()))
        }
        Err(ureq::Error::Transport(t)) => Err(FetchError::Network(t.to_string())),
    }
}

pub(super) fn parse_usage_json(raw: &str, captured_at: i64) -> Result<ProviderSnapshot, FetchError> {
    let data: CodexUsageResponse =
        serde_json::from_str(raw).map_err(|e| FetchError::Parse(e.to_string()))?;
    let rl = data.rate_limit.unwrap_or(CodexRateLimit {
        primary_window: None,
        secondary_window: None,
    });
    let w0 = map_window(rl.primary_window);
    let w1 = map_window(rl.secondary_window);
    let credits = data.credits.and_then(|c| c.balance).and_then(|v| {
        v.as_f64()
            .or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()))
            .map(|b| b.max(0.0).floor() as u32)
    });
    Ok(ProviderSnapshot {
        provider_id: ProviderId(0),
        captured_at,
        connection: ConnectionState::Ready,
        windows: [w0, w1],
        credits,
        resets_avail: None,
    })
}

fn map_window(win: Option<CodexWindow>) -> QuotaWindow {
    let Some(w) = win else {
        return QuotaWindow {
            remaining: None,
            reset: None,
            clock: None,
            reset_at: None,
            elapsed: 0,
            unused: false,
        };
    };
    let used = w.used_percent.clamp(0.0, 100.0).round() as u8;
    let reset_at = w.reset_at.and_then(|v| {
        v.as_i64()
            .or_else(|| v.as_str().and_then(parse_iso8601_epoch))
    });
    let elapsed = match (w.limit_window_seconds, w.reset_after_seconds) {
        (Some(total), Some(left)) if total > 0 => {
            (((total - left).max(0) as f64 / total as f64) * 100.0)
                .round()
                .clamp(0.0, 100.0) as u8
        }
        _ => 0,
    };
    QuotaWindow {
        remaining: Some(100u8.saturating_sub(used)),
        reset: None,
        clock: None,
        reset_at,
        elapsed,
        unused: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_codex_wham_usage_fixture() {
        let json = r#"{
            "rate_limit": {
                "primary_window": { "used_percent": 32.0, "limit_window_seconds": 18000, "reset_after_seconds": 9000, "reset_at": 1700003600 },
                "secondary_window": { "used_percent": 58.0, "reset_at": "2025-01-02T00:00:00Z" }
            },
            "credits": { "balance": "2.5" }
        }"#;
        let snap = parse_usage_json(json, 1700000000).unwrap();
        assert_eq!(snap.windows[0].remaining, Some(68));
        assert_eq!(snap.windows[0].elapsed, 50);
        assert_eq!(snap.windows[0].reset_at, Some(1700003600));
        assert_eq!(snap.windows[1].remaining, Some(42));
        assert!(snap.windows[1].reset_at.is_some());
        assert_eq!(snap.credits, Some(2));
    }
}
