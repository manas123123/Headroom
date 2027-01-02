use serde::Deserialize;

use crate::{
    auth::{now_epoch_secs, parse_iso8601_epoch},
    domain::{ConnectionState, ProviderId, ProviderSnapshot, QuotaWindow},
    providers::adapter::{FetchError, http_status_error},
};

const QUOTA_URL: &str = "https://cloudcode-pa.googleapis.com/v1internal:retrieveUserQuota";

#[derive(Deserialize)]
struct GeminiQuotaResponse {
    #[serde(default)]
    buckets: Vec<GeminiQuotaBucket>,
}

#[derive(Deserialize)]
struct GeminiQuotaBucket {
    #[serde(default, alias = "remainingFraction")]
    remaining_fraction: Option<f64>,
    #[serde(default, alias = "resetTime")]
    reset_time: Option<String>,
}

pub fn fetch_usage(token: &str) -> Result<ProviderSnapshot, FetchError> {
    let resp = ureq::post(QUOTA_URL)
        .set("Authorization", &format!("Bearer {token}"))
        .set("Accept", "application/json")
        .send_json(serde_json::json!({}));
    match resp {
        Ok(ok) => {
            let body = ok
                .into_string()
                .map_err(|e| FetchError::Parse(e.to_string()))?;
            parse_quota_json(&body, now_epoch_secs())
        }
        Err(ureq::Error::Status(code, r)) => {
            Err(http_status_error(code, r.into_string().unwrap_or_default()))
        }
        Err(ureq::Error::Transport(t)) => Err(FetchError::Network(t.to_string())),
    }
}

pub(super) fn parse_quota_json(raw: &str, captured_at: i64) -> Result<ProviderSnapshot, FetchError> {
    let data: GeminiQuotaResponse =
        serde_json::from_str(raw).map_err(|e| FetchError::Parse(e.to_string()))?;
    let tightest = data
        .buckets
        .iter()
        .filter_map(|b| {
            let pct = (b.remaining_fraction?.clamp(0.0, 1.0) * 100.0).round() as u8;
            let reset_at = b.reset_time.as_deref().and_then(parse_iso8601_epoch);
            Some((pct, reset_at))
        })
        .min_by_key(|p| p.0);
    let w0 = QuotaWindow {
        remaining: tightest.map(|p| p.0),
        reset: None,
        clock: None,
        reset_at: tightest.and_then(|p| p.1),
        elapsed: 0,
        unused: false,
    };
    let w1 = QuotaWindow {
        remaining: None,
        reset: None,
        clock: None,
        reset_at: None,
        elapsed: 0,
        unused: false,
    };
    Ok(ProviderSnapshot {
        provider_id: ProviderId(2),
        captured_at,
        connection: if tightest.is_some() {
            ConnectionState::Ready
        } else {
            ConnectionState::Error
        },
        windows: [w0, w1],
        credits: None,
        resets_avail: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_gemini_retrieve_user_quota_fixture() {
        let json = r#"{
            "buckets": [
                { "remainingFraction": 0.72, "resetTime": "2027-01-03T00:00:00Z" },
                { "remainingFraction": 0.24, "resetTime": "2027-01-02T12:00:00Z" }
            ]
        }"#;
        let snap = parse_quota_json(json, 1700000000).unwrap();
        assert_eq!(snap.windows[0].remaining, Some(24));
        assert!(snap.windows[0].reset_at.is_some());
    }
}
