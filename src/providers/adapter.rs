use crate::{
    auth::{AuthMethodKind, DetectedAccount, ResolvedAuth},
    domain::{ConnectionState, ProviderId, ProviderSnapshot},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FetchError {
    SignedOut(String),
    RateLimited(Option<u64>),
    Outage(String),
    Network(String),
    Parse(String),
}

impl FetchError {
    pub fn to_connection_state(&self, has_cached: bool) -> ConnectionState {
        match self {
            Self::SignedOut(_) => ConnectionState::SignedOut,
            Self::Outage(_) => ConnectionState::Outage,
            Self::RateLimited(_) | Self::Network(_) => {
                if has_cached {
                    ConnectionState::Stale
                } else {
                    ConnectionState::Error
                }
            }
            Self::Parse(_) => ConnectionState::Error,
        }
    }
}

pub trait ProviderAdapter: Send + Sync {
    fn provider_id(&self) -> ProviderId;
    fn auth_methods(&self) -> &'static [AuthMethodKind];
    fn detect_local(&self) -> Option<DetectedAccount>;
    fn fetch_quota(&self, auth: &ResolvedAuth) -> Result<ProviderSnapshot, FetchError>;
}

pub fn live_adapter(id: ProviderId) -> Option<&'static dyn ProviderAdapter> {
    match id.0 {
        0 => Some(&super::codex::CODEX_ADAPTER),
        1 => Some(&super::antigravity::ANTIGRAVITY_ADAPTER),
        2 => Some(&super::gemini::GEMINI_ADAPTER),
        4 => Some(&super::claude::CLAUDE_ADAPTER),
        _ => None,
    }
}

pub(super) fn http_status_error(code: u16, body: String) -> FetchError {
    match code {
        401 | 403 => FetchError::SignedOut(format!("HTTP {code}")),
        429 => FetchError::RateLimited(None),
        500..=599 => FetchError::Outage(format!("HTTP {code}")),
        _ => FetchError::Network(format!("HTTP {code}: {body}")),
    }
}
