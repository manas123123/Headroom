pub mod auth;
pub mod client;

use crate::{
    auth::{AuthMethodKind, DetectedAccount, ResolvedAuth, cli_probe},
    domain::{ProviderId, ProviderSnapshot},
    providers::adapter::{FetchError, ProviderAdapter},
};

pub struct ClaudeAdapter;
pub static CLAUDE_ADAPTER: ClaudeAdapter = ClaudeAdapter;

impl ProviderAdapter for ClaudeAdapter {
    fn provider_id(&self) -> ProviderId {
        ProviderId(4)
    }

    fn auth_methods(&self) -> &'static [AuthMethodKind] {
        &[
            AuthMethodKind::LocalCli,
            AuthMethodKind::OAuthPkce,
            AuthMethodKind::ApiKey,
        ]
    }

    fn detect_local(&self) -> Option<DetectedAccount> {
        cli_probe::probe_claude()
    }

    fn fetch_quota(&self, auth: &ResolvedAuth) -> Result<ProviderSnapshot, FetchError> {
        let token = match auth {
            ResolvedAuth::BearerToken(t) | ResolvedAuth::ApiKey(t) => t.clone(),
            ResolvedAuth::LocalCli => {
                // Strictly read-only: NEVER rotate Claude Code's single-use refresh token!
                auth::read_local_access_token().map_err(|e| FetchError::SignedOut(format!("{e:?}")))?
            }
        };
        client::fetch_usage(&token)
    }
}
