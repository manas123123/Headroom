use std::process::Command;

use serde::Deserialize;

use crate::{
    auth::{now_epoch_secs, parse_iso8601_epoch},
    domain::{ConnectionState, ProviderId, ProviderSnapshot, QuotaWindow},
    providers::adapter::FetchError,
};

use super::auth::locate_agy_binary;

/// Single Antigravity probe returning BOTH Gemini and Claude model pools keyed by model ID.
#[derive(Clone, Copy, Debug)]
pub struct AntigravityPools {
    pub gemini: ProviderSnapshot,
    pub claude: Option<ProviderSnapshot>,
}

#[derive(Deserialize)]
struct AgyUsageResponse {
    #[serde(default)]
    models: Vec<AgyModelBucket>,
}

#[derive(Deserialize)]
struct AgyModelBucket {
    #[serde(default, alias = "modelId", alias = "id")]
    model_id: String,
    #[serde(default, alias = "remainingFraction")]
    remaining_fraction: Option<f64>,
    #[serde(default, alias = "resetTime")]
    reset_time: Option<String>,
}

pub fn fetch_usage_pools() -> Result<AntigravityPools, FetchError> {
    let bin = locate_agy_binary()
        .ok_or_else(|| FetchError::SignedOut("Antigravity CLI (agy) not found".to_string()))?;
    let out = Command::new(bin)
        .args(["usage", "--json"])
        .output()
        .map_err(|e| FetchError::Network(e.to_string()))?;
    if !out.status.success() {
        return Err(FetchError::SignedOut(
            String::from_utf8_lossy(&out.stderr).trim().to_string(),
        ));
    }
    let body = String::from_utf8_lossy(&out.stdout);
    parse_usage_json(&body, now_epoch_secs())
}

pub(super) fn parse_usage_json(
    raw: &str,
    captured_at: i64,
) -> Result<AntigravityPools, FetchError> {
    let data: AgyUsageResponse =
        serde_json::from_str(raw).map_err(|e| FetchError::Parse(e.to_string()))?;
    let mut gemini_rem: Option<(u8, Option<i64>)> = None;
    let mut claude_rem: Option<(u8, Option<i64>)> = None;

    for m in &data.models {
        let Some(frac) = m.remaining_fraction else {
            continue;
        };
        let pct = (frac.clamp(0.0, 1.0) * 100.0).round() as u8;
        let reset_at = m.reset_time.as_deref().and_then(parse_iso8601_epoch);
        let id = m.model_id.to_ascii_lowercase();
        if id.contains("claude") {
            let pick = claude_rem.is_none_or(|(prev, _)| pct < prev);
            if pick {
                claude_rem = Some((pct, reset_at));
            }
        } else if id.contains("gemini") {
            let pick = gemini_rem.is_none_or(|(prev, _)| pct < prev);
            if pick {
                gemini_rem = Some((pct, reset_at));
            }
        }
    }

    let make_window = |pair: Option<(u8, Option<i64>)>| QuotaWindow {
        remaining: pair.map(|p| p.0),
        reset: None,
        clock: None,
        reset_at: pair.and_then(|p| p.1),
        elapsed: 0,
        unused: false,
    };
    let empty_window = QuotaWindow {
        remaining: None,
        reset: None,
        clock: None,
        reset_at: None,
        elapsed: 0,
        unused: false,
    };
    let gemini = ProviderSnapshot {
        provider_id: ProviderId(1),
        captured_at,
        connection: if gemini_rem.is_some() {
            ConnectionState::Ready
        } else {
            ConnectionState::Error
        },
        windows: [make_window(gemini_rem), empty_window],
        credits: None,
        resets_avail: None,
    };
    let claude = claude_rem.map(|pair| ProviderSnapshot {
        provider_id: ProviderId(1),
        captured_at,
        connection: ConnectionState::Ready,
        windows: [make_window(Some(pair)), empty_window],
        credits: None,
        resets_avail: None,
    });
    Ok(AntigravityPools { gemini, claude })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn separates_gemini_and_claude_pools_by_model_id() {
        let json = r#"{
            "models": [
                { "modelId": "claude-sonnet-4", "remainingFraction": 0.44, "resetTime": "2027-01-02T10:00:00Z" },
                { "modelId": "gemini-2.5-pro", "remainingFraction": 0.81, "resetTime": "2027-01-02T11:00:00Z" },
                { "modelId": "gemini-2.5-flash", "remainingFraction": 0.92, "resetTime": "2027-01-02T11:00:00Z" }
            ]
        }"#;
        let pools = parse_usage_json(json, 1700000000).unwrap();
        assert_eq!(pools.gemini.windows[0].remaining, Some(81));
        assert_eq!(pools.claude.unwrap().windows[0].remaining, Some(44));
    }
}
