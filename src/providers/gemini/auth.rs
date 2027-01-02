use serde::Deserialize;

use crate::auth::{AuthError, cli_probe};

#[derive(Deserialize)]
struct GeminiOAuthCreds {
    #[serde(default)]
    access_token: Option<String>,
}

/// Strictly read-only load of `~/.gemini/oauth_creds.json`.
pub fn read_local_access_token() -> Result<String, AuthError> {
    let path = cli_probe::gemini_oauth_creds_path().ok_or(AuthError::NotFound)?;
    let raw = std::fs::read_to_string(path).map_err(|e| AuthError::Io(e.to_string()))?;
    parse_creds_json(&raw)
}

pub(super) fn parse_creds_json(raw: &str) -> Result<String, AuthError> {
    let parsed: GeminiOAuthCreds =
        serde_json::from_str(raw).map_err(|e| AuthError::InvalidFormat(e.to_string()))?;
    parsed
        .access_token
        .filter(|s| !s.is_empty())
        .ok_or(AuthError::NotFound)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_gemini_oauth_creds_json() {
        let json = r#"{"access_token":"ya29.abc","expiry_date":1800000000000}"#;
        assert_eq!(parse_creds_json(json).unwrap(), "ya29.abc");
    }
}
