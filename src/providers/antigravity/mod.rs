pub mod auth;
pub mod client;

use crate::{
    auth::{AuthMethodKind, DetectedAccount, ResolvedAuth, cli_probe},
    domain::{ProviderId, ProviderSnapshot},
    providers::adapter::{FetchError, ProviderAdapter},
};

pub struct AntigravityAdapter;
pub static ANTIGRAVITY_ADAPTER: AntigravityAdapter = AntigravityAdapter;

impl ProviderAdapter for AntigravityAdapter {
    fn provider_id(&self) -> ProviderId {
        ProviderId(1)
    }

    fn auth_methods(&self) -> &'static [AuthMethodKind] {
        &[AuthMethodKind::LocalCli]
    }

    fn detect_local(&self) -> Option<DetectedAccount> {
        cli_probe::probe_antigravity()
    }

    fn fetch_quota(&self, _auth: &ResolvedAuth) -> Result<ProviderSnapshot, FetchError> {
        let pools = client::fetch_usage_pools()?;
        Ok(pools.gemini)
    }
}
