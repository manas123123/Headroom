use serde::Deserialize;

use crate::{
    auth::{now_epoch_secs, parse_iso8601_epoch},
    domain::{ConnectionState, ProviderId, ProviderSnapshot, QuotaWindow},
    providers::adapter::{FetchError, http_status_error},
};

const USAGE_URL: &str = "https://api.anthropic.com/api/oauth/usage";
const BETA_HEADER: &str = "oauth-2025-04-20";

#[derive(Deserialize)]
struct ClaudeUsageResponse {
    #[serde(default)]
    five_hour: Option<ClaudeWindow>,
    #[serde(default)]
    seven_day: Option<ClaudeWindow>,
}

#[derive(Deserialize)]
struct ClaudeWindow {
    #[serde(default)]
    utilization: f64,
    #[serde(default)]
    resets_at: Option<String>,
}

pub fn fetch_usage(token: &str) -> Result<ProviderSnapshot, FetchError> {
    let resp = ureq::get(USAGE_URL)
        .set("Authorization", &format!("Bearer {token}"))
        .set("anthropic-beta", BETA_HEADER)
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
    let data: ClaudeUsageResponse =
        serde_json::from_str(raw).map_err(|e| FetchError::Parse(e.to_string()))?;
    Ok(ProviderSnapshot {
        provider_id: ProviderId(4),
        captured_at,
        connection: ConnectionState::Ready,
        windows: [map_window(data.five_hour), map_window(data.seven_day)],
        credits: None,
        resets_avail: None,
    })
}

fn map_window(win: Option<ClaudeWindow>) -> QuotaWindow {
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
    let used = w.utilization.clamp(0.0, 100.0).round() as u8;
    QuotaWindow {
        remaining: Some(100u8.saturating_sub(used)),
        reset: None,
        clock: None,
        reset_at: w.resets_at.as_deref().and_then(parse_iso8601_epoch),
        elapsed: 0,
        unused: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_claude_oauth_usage_fixture() {
        let json = r#"{
            "five_hour": { "utilization": 51.0, "resets_at": "2027-01-02T09:00:00Z" },
            "seven_day": { "utilization": 36.0, "resets_at": "2027-01-06T00:00:00Z" }
        }"#;
        let snap = parse_usage_json(json, 1700000000).unwrap();
        assert_eq!(snap.windows[0].remaining, Some(49));
        assert!(snap.windows[0].reset_at.is_some());
        assert_eq!(snap.windows[1].remaining, Some(64));
    }
}
