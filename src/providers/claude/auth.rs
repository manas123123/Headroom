use serde::Deserialize;

use crate::auth::{AuthError, cli_probe};

#[derive(Deserialize)]
struct ClaudeCredsFile {
    #[serde(default, rename = "claudeAiOauth")]
    claude_ai_oauth: Option<ClaudeOAuth>,
}

#[derive(Deserialize)]
struct ClaudeOAuth {
    #[serde(default, rename = "accessToken")]
    access_token: Option<String>,
}

/// Strictly read-only read of `~/.claude/.credentials.json`.
/// Anthropic refresh tokens are single-use rotating tokens — never refresh them here.
pub fn read_local_access_token() -> Result<String, AuthError> {
    let path = cli_probe::claude_credentials_path().ok_or(AuthError::NotFound)?;
    let raw = std::fs::read_to_string(path).map_err(|e| AuthError::Io(e.to_string()))?;
    parse_credentials_json(&raw)
}

pub(super) fn parse_credentials_json(raw: &str) -> Result<String, AuthError> {
    let parsed: ClaudeCredsFile =
        serde_json::from_str(raw).map_err(|e| AuthError::InvalidFormat(e.to_string()))?;
    parsed
        .claude_ai_oauth
        .and_then(|o| o.access_token)
        .filter(|s| !s.is_empty())
        .ok_or(AuthError::NotFound)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_claude_credentials_read_only() {
        let json = r#"{"claudeAiOauth":{"accessToken":"sk-ant-oat01-xyz","refreshToken":"rt"}}"#;
        assert_eq!(parse_credentials_json(json).unwrap(), "sk-ant-oat01-xyz");
    }
}
