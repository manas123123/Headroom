use std::path::PathBuf;

use crate::domain::ProviderId;

use super::{AuthMethodKind, DetectedAccount, user_home_dir};

pub fn codex_home_dir() -> Option<PathBuf> {
    std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| user_home_dir().map(|h| h.join(".codex")))
}

pub fn codex_auth_path() -> Option<PathBuf> {
    codex_home_dir().map(|d| d.join("auth.json"))
}

pub fn codex_config_path() -> Option<PathBuf> {
    codex_home_dir().map(|d| d.join("config.toml"))
}

pub fn claude_credentials_path() -> Option<PathBuf> {
    user_home_dir().map(|h| h.join(".claude").join(".credentials.json"))
}

pub fn gemini_oauth_creds_path() -> Option<PathBuf> {
    user_home_dir().map(|h| h.join(".gemini").join("oauth_creds.json"))
}

pub fn probe_codex() -> Option<DetectedAccount> {
    let path = codex_auth_path()?;
    path.is_file().then(|| DetectedAccount {
        provider_id: ProviderId(0),
        method: AuthMethodKind::LocalCli,
        label: "Codex CLI (~/.codex/auth.json)".to_string(),
        source_path: Some(path),
    })
}

pub fn probe_claude() -> Option<DetectedAccount> {
    let path = claude_credentials_path()?;
    path.is_file().then(|| DetectedAccount {
        provider_id: ProviderId(4),
        method: AuthMethodKind::LocalCli,
        label: "Claude Code (~/.claude/.credentials.json)".to_string(),
        source_path: Some(path),
    })
}

pub fn probe_gemini_cli() -> Option<DetectedAccount> {
    let path = gemini_oauth_creds_path()?;
    path.is_file().then(|| DetectedAccount {
        provider_id: ProviderId(2),
        method: AuthMethodKind::LocalCli,
        label: "Gemini CLI (~/.gemini/oauth_creds.json)".to_string(),
        source_path: Some(path),
    })
}

/// Checks whether the `agy` CLI is reachable on `PATH` (powers both Antigravity Gemini & Claude).
pub fn probe_antigravity() -> Option<DetectedAccount> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        for name in ["agy.exe", "agy.cmd", "agy"] {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(DetectedAccount {
                    provider_id: ProviderId(1),
                    method: AuthMethodKind::LocalCli,
                    label: "Antigravity CLI (agy)".to_string(),
                    source_path: Some(candidate),
                });
            }
        }
    }
    None
}

/// Fast, strictly read-only scan used by first-run onboarding and auto-setup.
pub fn scan_all() -> Vec<DetectedAccount> {
    let mut found = Vec::new();
    if let Some(a) = probe_codex() {
        found.push(a);
    }
    if let Some(a) = probe_antigravity() {
        found.push(a);
    }
    if let Some(a) = probe_gemini_cli() {
        found.push(a);
    }
    if let Some(a) = probe_claude() {
        found.push(a);
    }
    found
}
