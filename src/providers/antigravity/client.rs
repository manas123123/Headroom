use std::process::Command;

use serde::Deserialize;

use crate::{
    auth::{now_epoch_secs, parse_iso8601_epoch},
    domain::{ConnectionState, ProviderId, ProviderSnapshot, QuotaWindow},
    providers::adapter::FetchError,
};

use super::auth::locate_agy_binary;

/// Single Antigravity probe returning BOTH Gemini and Claude model pools keyed by model/group ID.
#[derive(Clone, Copy, Debug)]
pub struct AntigravityPools {
    pub gemini: ProviderSnapshot,
    pub claude: Option<ProviderSnapshot>,
}

#[derive(Deserialize)]
struct AgyUsageResponse {
    #[serde(default)]
    command: Option<AgyCommand>,
    #[serde(default)]
    models: Vec<AgyModelBucket>,
}

#[derive(Deserialize)]
struct AgyCommand {
    #[serde(default)]
    data: Option<AgyCommandData>,
}

#[derive(Deserialize)]
struct AgyCommandData {
    #[serde(default)]
    groups: Vec<AgyGroup>,
}

#[derive(Deserialize)]
struct AgyGroup {
    #[serde(default)]
    name: String,
    #[serde(default)]
    buckets: Vec<AgyBucket>,
}

#[derive(Deserialize)]
struct AgyBucket {
    #[serde(default)]
    id: String,
    #[serde(default)]
    window: String,
    #[serde(default, alias = "remainingFraction")]
    remaining_fraction: Option<f64>,
    #[serde(default, alias = "resetTime")]
    reset_time: Option<String>,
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
    let is_cmd = bin
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"));
    let mut cmd = if is_cmd {
        let mut c = Command::new("cmd");
        c.args(["/C", &bin.to_string_lossy(), "usage", "--json"]);
        c
    } else {
        let mut c = Command::new(bin);
        c.args(["usage", "--json"]);
        c
    };
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd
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

fn empty_window() -> QuotaWindow {
    QuotaWindow {
        remaining: None,
        reset: None,
        clock: None,
        reset_at: None,
        elapsed: 0,
        unused: false,
    }
}

fn make_window(pair: Option<(u8, Option<i64>)>) -> QuotaWindow {
    match pair {
        Some((rem, reset_at)) => QuotaWindow {
            remaining: Some(rem),
            reset: None,
            clock: None,
            reset_at,
            elapsed: 0,
            unused: false,
        },
        None => empty_window(),
    }
}

pub(super) fn parse_usage_json(
    raw: &str,
    captured_at: i64,
) -> Result<AntigravityPools, FetchError> {
    let data: AgyUsageResponse =
        serde_json::from_str(raw).map_err(|e| FetchError::Parse(e.to_string()))?;

    let mut gemini_5h: Option<(u8, Option<i64>)> = None;
    let mut gemini_wk: Option<(u8, Option<i64>)> = None;
    let mut claude_5h: Option<(u8, Option<i64>)> = None;
    let mut claude_wk: Option<(u8, Option<i64>)> = None;

    // Primary real `agy usage --json` schema: command.data.groups[].buckets[]
    if let Some(cmd) = &data.command
        && let Some(cd) = &cmd.data
    {
        for group in &cd.groups {
            let gname = group.name.to_ascii_lowercase();
            let is_gemini = gname.contains("gemini");
            let is_claude = gname.contains("claude") || gname.contains("3p");
            for b in &group.buckets {
                let Some(frac) = b.remaining_fraction else {
                    continue;
                };
                let pct = (frac.clamp(0.0, 1.0) * 100.0).round() as u8;
                let reset_at = b.reset_time.as_deref().and_then(parse_iso8601_epoch);
                let id = b.id.to_ascii_lowercase();
                let win = b.window.to_ascii_lowercase();
                let is_5h = win == "5h" || id.ends_with("5h");
                let is_wk = win == "weekly" || id.ends_with("weekly");
                if is_gemini || id.starts_with("gemini") {
                    if is_5h {
                        gemini_5h = Some((pct, reset_at));
                    } else if is_wk {
                        gemini_wk = Some((pct, reset_at));
                    }
                } else if is_claude || id.starts_with("3p") || id.contains("claude") {
                    if is_5h {
                        claude_5h = Some((pct, reset_at));
                    } else if is_wk {
                        claude_wk = Some((pct, reset_at));
                    }
                }
            }
        }
    }

    // Legacy fallback: top-level `models[]`
    if gemini_5h.is_none() && gemini_wk.is_none() {
        for m in &data.models {
            let Some(frac) = m.remaining_fraction else {
                continue;
            };
            let pct = (frac.clamp(0.0, 1.0) * 100.0).round() as u8;
            let reset_at = m.reset_time.as_deref().and_then(parse_iso8601_epoch);
            let id = m.model_id.to_ascii_lowercase();
            if id.contains("claude") {
                if claude_5h.is_none_or(|(prev, _)| pct < prev) {
                    claude_5h = Some((pct, reset_at));
                }
            } else if id.contains("gemini") && gemini_5h.is_none_or(|(prev, _)| pct < prev) {
                gemini_5h = Some((pct, reset_at));
            }
        }
    }

    let has_gemini = gemini_5h.is_some() || gemini_wk.is_some();
    let gemini = ProviderSnapshot {
        provider_id: ProviderId(1),
        captured_at,
        connection: if has_gemini {
            ConnectionState::Ready
        } else {
            ConnectionState::Error
        },
        windows: [make_window(gemini_5h), make_window(gemini_wk)],
        credits: None,
        resets_avail: None,
    };
    let claude = (claude_5h.is_some() || claude_wk.is_some()).then_some(ProviderSnapshot {
        provider_id: ProviderId(1),
        captured_at,
        connection: ConnectionState::Ready,
        windows: [make_window(claude_5h), make_window(claude_wk)],
        credits: None,
        resets_avail: None,
    });
    Ok(AntigravityPools { gemini, claude })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_real_agy_groups_payload() {
        let json = r#"{
            "status": "SUCCESS",
            "command": {
                "name": "usage",
                "data": {
                    "groups": [
                        {
                            "name": "Gemini Models",
                            "buckets": [
                                { "id": "gemini-weekly", "window": "weekly", "remaining_fraction": 0.7671103, "reset_time": "2027-01-09T05:13:40Z" },
                                { "id": "gemini-5h", "window": "5h", "remaining_fraction": 0.06844113, "reset_time": "2027-01-02T11:02:28Z" }
                            ]
                        },
                        {
                            "name": "Claude and GPT models",
                            "buckets": [
                                { "id": "3p-weekly", "window": "weekly", "remaining_fraction": 1 },
                                { "id": "3p-5h", "window": "5h", "remaining_fraction": 1 }
                            ]
                        }
                    ]
                }
            }
        }"#;
        let pools = parse_usage_json(json, 1700000000).unwrap();
        assert_eq!(pools.gemini.windows[0].remaining, Some(7));
        assert_eq!(pools.gemini.windows[1].remaining, Some(77));
        assert!(pools.gemini.windows[0].reset_at.is_some());
        let claude = pools.claude.unwrap();
        assert_eq!(claude.windows[0].remaining, Some(100));
        assert_eq!(claude.windows[1].remaining, Some(100));
    }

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
