pub mod auth;
pub mod client;

use crate::{
    auth::{AuthMethodKind, DetectedAccount, ResolvedAuth, cli_probe},
    domain::{ProviderId, ProviderSnapshot},
    providers::adapter::{FetchError, ProviderAdapter},
};

pub struct GeminiAdapter;
pub static GEMINI_ADAPTER: GeminiAdapter = GeminiAdapter;

impl ProviderAdapter for GeminiAdapter {
    fn provider_id(&self) -> ProviderId {
        ProviderId(2)
    }

    fn auth_methods(&self) -> &'static [AuthMethodKind] {
        &[AuthMethodKind::LocalCli, AuthMethodKind::OAuthPkce]
    }

    fn detect_local(&self) -> Option<DetectedAccount> {
        cli_probe::probe_gemini_cli()
    }

    fn fetch_quota(&self, auth: &ResolvedAuth) -> Result<ProviderSnapshot, FetchError> {
        let token = match auth {
            ResolvedAuth::BearerToken(t) | ResolvedAuth::ApiKey(t) => t.clone(),
            ResolvedAuth::LocalCli => {
                auth::read_local_access_token().map_err(|e| FetchError::SignedOut(format!("{e:?}")))?
            }
        };
        client::fetch_usage(&token)
    }
}
