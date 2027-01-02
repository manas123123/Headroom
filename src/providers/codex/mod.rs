pub mod auth;
pub mod client;

use crate::{
    auth::{AuthMethodKind, DetectedAccount, ResolvedAuth, cli_probe},
    domain::{ProviderId, ProviderSnapshot},
    providers::adapter::{FetchError, ProviderAdapter},
};

pub struct CodexAdapter;
pub static CODEX_ADAPTER: CodexAdapter = CodexAdapter;

impl ProviderAdapter for CodexAdapter {
    fn provider_id(&self) -> ProviderId {
        ProviderId(0)
    }

    fn auth_methods(&self) -> &'static [AuthMethodKind] {
        &[
            AuthMethodKind::LocalCli,
            AuthMethodKind::OAuthPkce,
            AuthMethodKind::ApiKey,
        ]
    }

    fn detect_local(&self) -> Option<DetectedAccount> {
        cli_probe::probe_codex()
    }

    fn fetch_quota(&self, auth: &ResolvedAuth) -> Result<ProviderSnapshot, FetchError> {
        let token = match auth {
            ResolvedAuth::BearerToken(t) | ResolvedAuth::ApiKey(t) => t.clone(),
            ResolvedAuth::LocalCli => {
                auth::read_local_access_token().map_err(|e| FetchError::SignedOut(format!("{e:?}")))?
            }
        };
        let base_url = auth::read_base_url();
        client::fetch_usage(&base_url, &token)
    }
}
