#![allow(dead_code)]

pub mod events;
pub mod poller;

use std::{
    sync::mpsc::{self, Sender},
    thread::{self, JoinHandle},
};

use async_channel::Receiver;

use crate::{domain::ProviderId, storage::settings_repo::PersistedSettings};

pub use events::{BackendCommand, BackendEvent};
pub use poller::PollerConfig;

pub struct BackendHandle {
    cmd_tx: Sender<BackendCommand>,
    pub event_rx: Receiver<BackendEvent>,
    worker: Option<JoinHandle<()>>,
}

impl BackendHandle {
    pub fn spawn(cfg: PollerConfig) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let (event_tx, event_rx) = async_channel::bounded(64);
        let worker = thread::Builder::new()
            .name("headroom-poller".to_string())
            .spawn(move || poller::run_poller(cfg, cmd_rx, event_tx))
            .ok();
        Self {
            cmd_tx,
            event_rx,
            worker,
        }
    }

    pub fn refresh_all(&self) {
        let _ = self.cmd_tx.send(BackendCommand::RefreshAll);
    }

    pub fn refresh_one(&self, id: ProviderId) {
        let _ = self.cmd_tx.send(BackendCommand::RefreshOne(id));
    }

    pub fn update_config(
        &self,
        enabled_order: Vec<ProviderId>,
        refresh_sec: u32,
        retention_days: u32,
        record_history: bool,
    ) {
        let _ = self.cmd_tx.send(BackendCommand::UpdateConfig {
            enabled_order,
            refresh_sec,
            retention_days,
            record_history,
        });
    }

    pub fn save_settings(&self, settings: PersistedSettings) {
        let _ = self.cmd_tx.send(BackendCommand::SaveSettings(settings));
    }

    pub fn clear_history(&self) {
        let _ = self.cmd_tx.send(BackendCommand::ClearHistory);
    }

    pub fn shutdown(&mut self) {
        let _ = self.cmd_tx.send(BackendCommand::Shutdown);
        if let Some(handle) = self.worker.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for BackendHandle {
    fn drop(&mut self) {
        let _ = self.cmd_tx.send(BackendCommand::Shutdown);
    }
}
