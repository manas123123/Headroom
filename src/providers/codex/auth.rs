use serde::Deserialize;

use crate::auth::{AuthError, cli_probe};

const DEFAULT_BASE_URL: &str = "https://chatgpt.com/backend-api";

#[derive(Deserialize)]
struct CodexAuthFile {
    #[serde(default)]
    tokens: Option<CodexTokens>,
    #[serde(default, alias = "OPENAI_API_KEY")]
    api_key: Option<String>,
}

#[derive(Deserialize)]
struct CodexTokens {
    #[serde(default)]
    access_token: Option<String>,
}

#[derive(Deserialize)]
struct CodexConfig {
    #[serde(default)]
    chatgpt_base_url: Option<String>,
}

/// Strictly read-only load of `$CODEX_HOME/auth.json` (defaults to `~/.codex/auth.json`).
pub fn read_local_access_token() -> Result<String, AuthError> {
    let path = cli_probe::codex_auth_path().ok_or(AuthError::NotFound)?;
    let raw = std::fs::read_to_string(path).map_err(|e| AuthError::Io(e.to_string()))?;
    parse_access_token_json(&raw)
}

pub(super) fn parse_access_token_json(raw: &str) -> Result<String, AuthError> {
    let parsed: CodexAuthFile =
        serde_json::from_str(raw).map_err(|e| AuthError::InvalidFormat(e.to_string()))?;
    parsed
        .tokens
        .and_then(|t| t.access_token)
        .or(parsed.api_key)
        .filter(|s| !s.is_empty())
        .ok_or(AuthError::NotFound)
}

pub fn read_base_url() -> String {
    let Some(path) = cli_probe::codex_config_path() else {
        return DEFAULT_BASE_URL.to_string();
    };
    let Ok(raw) = std::fs::read_to_string(path) else {
        return DEFAULT_BASE_URL.to_string();
    };
    toml::from_str::<CodexConfig>(&raw)
        .ok()
        .and_then(|c| c.chatgpt_base_url)
        .map(|s| s.trim_end_matches('/').to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| DEFAULT_BASE_URL.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_codex_auth_json_tokens() {
        let json = r#"{"tokens":{"access_token":"tok_123"}}"#;
        assert_eq!(parse_access_token_json(json).unwrap(), "tok_123");
    }
}
