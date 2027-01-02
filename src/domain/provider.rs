#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ProviderId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProviderCategory {
    Ide,
    Cli,
    Web,
    Api,
}

impl ProviderCategory {
    #[allow(dead_code)]
    pub const ALL: [Self; 4] = [Self::Ide, Self::Cli, Self::Web, Self::Api];

    pub fn label(self) -> &'static str {
        match self {
            Self::Ide => "IDE",
            Self::Cli => "CLI",
            Self::Web => "Web",
            Self::Api => "API",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectionState {
    Ready,
    SignedOut,
    Checking,
    Error,
    Stale,
    Outage,
}

impl ConnectionState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Ready => "Connected",
            Self::SignedOut => "Signed out",
            Self::Checking => "Checking…",
            Self::Error => "Check failed",
            Self::Stale => "Stale · 12m",
            Self::Outage => "Outage",
        }
    }

    pub fn can_read(self) -> bool {
        matches!(self, Self::Ready | Self::Stale | Self::Outage)
    }

    pub fn action_label(self) -> Option<&'static str> {
        match self {
            Self::SignedOut => Some("Sign in"),
            Self::Error | Self::Stale => Some("Retry"),
            Self::Outage => Some("Status"),
            Self::Ready | Self::Checking => None,
        }
    }
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct ProviderMeta {
    pub id: ProviderId,
    pub name: &'static str,
    pub short: &'static str,
    pub abbr: &'static str,
    pub category: ProviderCategory,
    pub brand_hex: u32,
    pub series_hex: u32,
    pub desc: &'static str,
    pub dashboard_url: &'static str,
    pub status_url: &'static str,
    pub guide_slug: &'static str,
    pub sources: &'static [&'static str],
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scenario {
    CodexOnly,
    Both,
    Extra,
    None,
    Zero,
    Full,
    Unused,
    Unavailable,
    SignedOut,
    Checking,
    Stale,
    Error,
    RetryFailure,
    Outage,
    NoCredits,
    ZeroCredits,
    New,
}

#[allow(dead_code)]
impl Scenario {
    pub const ALL: [Self; 17] = [
        Self::CodexOnly,
        Self::Both,
        Self::Extra,
        Self::None,
        Self::Zero,
        Self::Full,
        Self::Unused,
        Self::Unavailable,
        Self::SignedOut,
        Self::Checking,
        Self::Stale,
        Self::Error,
        Self::RetryFailure,
        Self::Outage,
        Self::NoCredits,
        Self::ZeroCredits,
        Self::New,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::CodexOnly => "Codex only",
            Self::Both => "Codex + Antigravity",
            Self::Extra => "4 providers (+N overflow)",
            Self::None => "None enabled",
            Self::Zero => "0% left",
            Self::Full => "100% left (active)",
            Self::Unused => "Unused 5h",
            Self::Unavailable => "Quota unavailable",
            Self::SignedOut => "Signed out",
            Self::Checking => "Checking…",
            Self::Stale => "Stale cached",
            Self::Error => "Error (retry ok)",
            Self::RetryFailure => "Error (retry fail)",
            Self::Outage => "Provider outage",
            Self::NoCredits => "Credits omitted",
            Self::ZeroCredits => "Zero credits",
            Self::New => "No history",
        }
    }
}
