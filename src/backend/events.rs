use crate::{
    domain::{ProviderId, ProviderSnapshot},
    storage::settings_repo::PersistedSettings,
};

#[derive(Clone, Debug)]
pub enum BackendCommand {
    RefreshAll,
    RefreshOne(ProviderId),
    UpdateConfig {
        enabled_order: Vec<ProviderId>,
        refresh_sec: u32,
        retention_days: u32,
        record_history: bool,
    },
    SaveSettings(PersistedSettings),
    ClearHistory,
    Shutdown,
}

#[derive(Clone, Debug)]
pub enum BackendEvent {
    Snapshot(ProviderSnapshot),
    ResetDetected {
        provider_id: ProviderId,
        window_idx: usize,
    },
    HistoryCleared,
}
