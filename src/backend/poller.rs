use std::{
    collections::HashMap,
    sync::mpsc::{Receiver, RecvTimeoutError},
    time::Duration,
};

use async_channel::Sender;

use crate::{
    auth::{ResolvedAuth, now_epoch_secs},
    domain::{ProviderId, ProviderSnapshot},
    providers::adapter::live_adapter,
    storage::{
        DbHandle,
        history_repo::{SnapshotRow, clear_history, insert_snapshot, prune_older_than},
        settings_repo::save_settings,
    },
};

use super::events::{BackendCommand, BackendEvent};

const MIN_BACKOFF_SECS: u64 = 30;
const MAX_BACKOFF_SECS: u64 = 300;
const WAKE_JUMP_SLACK_SECS: i64 = 30;

pub struct PollerConfig {
    pub enabled_order: Vec<ProviderId>,
    pub refresh_sec: u32,
    pub retention_days: u32,
    pub record_history: bool,
}

#[derive(Default)]
struct ProviderTrack {
    last_rem: [Option<u8>; 2],
    last_reset_at: [Option<i64>; 2],
    last_conn: Option<crate::domain::ConnectionState>,
    error_streak: u32,
    next_poll_at: i64,
}

pub fn backoff_secs(error_streak: u32) -> u64 {
    if error_streak == 0 {
        return 0;
    }
    let shift = (error_streak - 1).min(5);
    MIN_BACKOFF_SECS.saturating_mul(1u64 << shift).min(MAX_BACKOFF_SECS)
}

pub fn detect_resets(prev: [Option<u8>; 2], next: &ProviderSnapshot) -> Vec<usize> {
    let mut resets = Vec::new();
    for (idx, w) in next.windows.iter().enumerate() {
        if let (Some(old_rem), Some(new_rem)) = (prev[idx], w.remaining)
            && old_rem < 95
            && new_rem >= 100
        {
            resets.push(idx);
        }
    }
    resets
}

fn snapshot_changed(prev: &ProviderTrack, next: &ProviderSnapshot) -> bool {
    let next_rem = [next.windows[0].remaining, next.windows[1].remaining];
    let next_rst = [next.windows[0].reset_at, next.windows[1].reset_at];
    prev.last_rem != next_rem
        || prev.last_reset_at != next_rst
        || prev.last_conn != Some(next.connection)
}

pub(super) fn run_poller(
    mut cfg: PollerConfig,
    cmd_rx: Receiver<BackendCommand>,
    event_tx: Sender<BackendEvent>,
) {
    let db = DbHandle::open_default().ok();
    let mut tracks: HashMap<ProviderId, ProviderTrack> = HashMap::new();
    let mut last_wall = now_epoch_secs();

    // Immediate catch-up poll on startup.
    poll_enabled(&cfg, db.as_ref(), &mut tracks, &event_tx, true);

    loop {
        let interval = Duration::from_secs(u64::from(cfg.refresh_sec.max(15)));
        match cmd_rx.recv_timeout(interval) {
            Ok(BackendCommand::Shutdown) | Err(RecvTimeoutError::Disconnected) => break,
            Ok(BackendCommand::RefreshAll) => {
                poll_enabled(&cfg, db.as_ref(), &mut tracks, &event_tx, true);
            }
            Ok(BackendCommand::RefreshOne(id)) => {
                poll_one(id, &cfg, db.as_ref(), &mut tracks, &event_tx);
            }
            Ok(BackendCommand::UpdateConfig {
                enabled_order,
                refresh_sec,
                retention_days,
                record_history,
            }) => {
                cfg.enabled_order = enabled_order;
                cfg.refresh_sec = refresh_sec;
                cfg.retention_days = retention_days;
                cfg.record_history = record_history;
                if let Some(db) = db.as_ref()
                    && retention_days > 0
                {
                    let cutoff = now_epoch_secs() - i64::from(retention_days) * 86_400;
                    let _ = prune_older_than(db, cutoff);
                }
            }
            Ok(BackendCommand::SaveSettings(settings)) => {
                if let Some(db) = db.as_ref() {
                    let _ = save_settings(db, &settings);
                }
            }
            Ok(BackendCommand::ClearHistory) => {
                if let Some(db) = db.as_ref() {
                    let _ = clear_history(db);
                }
                tracks.clear();
                let _ = event_tx.try_send(BackendEvent::HistoryCleared);
            }
            Err(RecvTimeoutError::Timeout) => {
                let now = now_epoch_secs();
                let woke_from_sleep =
                    now - last_wall > i64::from(cfg.refresh_sec.max(15)) + WAKE_JUMP_SLACK_SECS;
                poll_enabled(&cfg, db.as_ref(), &mut tracks, &event_tx, woke_from_sleep);
                last_wall = now;
            }
        }
    }
}

fn poll_enabled(
    cfg: &PollerConfig,
    db: Option<&DbHandle>,
    tracks: &mut HashMap<ProviderId, ProviderTrack>,
    event_tx: &Sender<BackendEvent>,
    force: bool,
) {
    let now = now_epoch_secs();
    for &id in &cfg.enabled_order {
        if !force
            && let Some(t) = tracks.get(&id)
            && now < t.next_poll_at
        {
            continue;
        }
        poll_one(id, cfg, db, tracks, event_tx);
    }
}

fn poll_one(
    id: ProviderId,
    cfg: &PollerConfig,
    db: Option<&DbHandle>,
    tracks: &mut HashMap<ProviderId, ProviderTrack>,
    event_tx: &Sender<BackendEvent>,
) {
    let Some(adapter) = live_adapter(id) else {
        return;
    };
    if adapter.detect_local().is_none() {
        return;
    }
    let now = now_epoch_secs();
    let track = tracks.entry(id).or_default();
    match adapter.fetch_quota(&ResolvedAuth::LocalCli) {
        Ok(snap) => {
            track.error_streak = 0;
            track.next_poll_at = now + i64::from(cfg.refresh_sec.max(15));
            for win_idx in detect_resets(track.last_rem, &snap) {
                let _ = event_tx.try_send(BackendEvent::ResetDetected {
                    provider_id: id,
                    window_idx: win_idx,
                });
            }
            let changed = snapshot_changed(track, &snap);
            track.last_rem = [snap.windows[0].remaining, snap.windows[1].remaining];
            track.last_reset_at = [snap.windows[0].reset_at, snap.windows[1].reset_at];
            track.last_conn = Some(snap.connection);
            if cfg.record_history
                && let Some(db) = db
            {
                for (w_idx, w) in snap.windows.iter().enumerate() {
                    if w.remaining.is_some() {
                        let _ = insert_snapshot(
                            db,
                            &SnapshotRow {
                                provider_id: id.0,
                                window_idx: w_idx,
                                captured_at: snap.captured_at,
                                remaining: w.remaining,
                                reset_at: w.reset_at,
                                credits: snap.credits,
                                status: "ready".to_string(),
                            },
                        );
                    }
                }
            }
            if changed {
                let _ = event_tx.try_send(BackendEvent::Snapshot(snap));
            }
        }
        Err(err) => {
            track.error_streak = track.error_streak.saturating_add(1);
            track.next_poll_at = now + backoff_secs(track.error_streak) as i64;
            let has_cached = track.last_rem[0].is_some() || track.last_rem[1].is_some();
            let next_conn = err.to_connection_state(has_cached);
            if track.last_conn != Some(next_conn) {
                track.last_conn = Some(next_conn);
                let _ = event_tx.try_send(BackendEvent::Snapshot(ProviderSnapshot {
                    provider_id: id,
                    captured_at: now,
                    connection: next_conn,
                    windows: [
                        crate::domain::QuotaWindow {
                            remaining: track.last_rem[0],
                            reset: None,
                            clock: None,
                            reset_at: track.last_reset_at[0],
                            elapsed: 0,
                            unused: false,
                        },
                        crate::domain::QuotaWindow {
                            remaining: track.last_rem[1],
                            reset: None,
                            clock: None,
                            reset_at: track.last_reset_at[1],
                            elapsed: 0,
                            unused: false,
                        },
                    ],
                    credits: None,
                    resets_avail: None,
                }));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{ConnectionState, QuotaWindow};

    fn mk_snap(rem0: Option<u8>, rem1: Option<u8>) -> ProviderSnapshot {
        let mk_w = |r| QuotaWindow {
            remaining: r,
            reset: None,
            clock: None,
            reset_at: None,
            elapsed: 0,
            unused: false,
        };
        ProviderSnapshot {
            provider_id: ProviderId(0),
            captured_at: 1000,
            connection: ConnectionState::Ready,
            windows: [mk_w(rem0), mk_w(rem1)],
            credits: None,
            resets_avail: None,
        }
    }

    #[test]
    fn backoff_scales_exponentially_and_caps() {
        assert_eq!(backoff_secs(0), 0);
        assert_eq!(backoff_secs(1), 30);
        assert_eq!(backoff_secs(2), 60);
        assert_eq!(backoff_secs(3), 120);
        assert_eq!(backoff_secs(10), 300);
    }

    #[test]
    fn detects_100_percent_window_reset() {
        assert_eq!(detect_resets([Some(42), Some(80)], &mk_snap(Some(100), Some(79))), vec![0]);
        assert!(detect_resets([Some(98), Some(80)], &mk_snap(Some(100), Some(80))).is_empty());
    }

    #[test]
    fn deduplicates_unchanged_snapshots() {
        let mut tr = ProviderTrack::default();
        let snap = mk_snap(Some(68), Some(42));
        assert!(snapshot_changed(&tr, &snap));
        tr.last_rem = [Some(68), Some(42)];
        tr.last_conn = Some(ConnectionState::Ready);
        assert!(!snapshot_changed(&tr, &snap));
    }
}
