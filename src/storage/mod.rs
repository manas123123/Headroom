#![allow(dead_code)]

pub mod accounts_repo;
pub mod history_repo;
pub mod settings_repo;

use std::path::{Path, PathBuf};

use rusqlite::{Connection, Result};

const SCHEMA_VERSION: i64 = 1;

pub struct DbHandle {
    conn: Connection,
}

impl DbHandle {
    pub fn default_db_path() -> PathBuf {
        let base = std::env::var_os("APPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("."));
        base.join("Headroom").join("headroom.db")
    }

    pub fn open_default() -> Result<Self> {
        let path = Self::default_db_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        Self::open(&path)
    }

    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        Self::init(conn)
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        Self::init(conn)
    }

    fn init(conn: Connection) -> Result<Self> {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA cache_size = -2000;",
        )?;
        let db = Self { conn };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> Result<()> {
        let current: i64 = self
            .conn
            .pragma_query_value(None, "user_version", |row| row.get(0))?;
        if current < 1 {
            self.conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS settings (
                    key   TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                );
                CREATE TABLE IF NOT EXISTS provider_accounts (
                    provider_id INTEGER PRIMARY KEY,
                    auth_method TEXT NOT NULL,
                    label       TEXT,
                    last_ok_at  INTEGER,
                    last_error  TEXT
                );
                CREATE TABLE IF NOT EXISTS quota_snapshots (
                    id           INTEGER PRIMARY KEY AUTOINCREMENT,
                    provider_id  INTEGER NOT NULL,
                    window_idx   INTEGER NOT NULL,
                    captured_at  INTEGER NOT NULL,
                    remaining    INTEGER,
                    reset_at     INTEGER,
                    credits      INTEGER,
                    status       TEXT NOT NULL
                );
                CREATE INDEX IF NOT EXISTS idx_snapshots_provider_time
                    ON quota_snapshots (provider_id, window_idx, captured_at DESC);",
            )?;
            self.conn
                .pragma_update(None, "user_version", SCHEMA_VERSION)?;
        }
        Ok(())
    }

    pub(crate) fn conn(&self) -> &Connection {
        &self.conn
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use accounts_repo::{AccountRecord, delete_account, get_account, list_accounts, upsert_account};
    use history_repo::{
        SnapshotRow, clear_history, insert_snapshot, latest_for_provider, prune_older_than,
        snapshots_since,
    };
    use settings_repo::{PersistedSettings, load_settings, save_settings};

    #[test]
    fn settings_roundtrip_persists_fields() {
        let db = DbHandle::open_in_memory().unwrap();
        assert!(load_settings(&db).unwrap().is_none());
        let s = PersistedSettings {
            onboarding_completed: true,
            theme_id: "obsidian".to_string(),
            skin_id: "inline".to_string(),
            refresh_sec: 120,
            retention_days: 30,
            alert_enabled: true,
            alert_reset: true,
            alert_reset_scope: "both".to_string(),
            enabled_order: vec![0, 4, 1],
        };
        save_settings(&db, &s).unwrap();
        assert_eq!(load_settings(&db).unwrap(), Some(s));
    }

    #[test]
    fn accounts_crud_stores_non_secret_metadata() {
        let db = DbHandle::open_in_memory().unwrap();
        let rec = AccountRecord {
            provider_id: 4,
            auth_method: "claude_cli".to_string(),
            label: Some("local-cli".to_string()),
            last_ok_at: Some(1_700_000_000),
            last_error: None,
        };
        upsert_account(&db, &rec).unwrap();
        assert_eq!(get_account(&db, 4).unwrap(), Some(rec));
        assert_eq!(list_accounts(&db).unwrap().len(), 1);
        delete_account(&db, 4).unwrap();
        assert!(get_account(&db, 4).unwrap().is_none());
    }

    #[test]
    fn snapshots_insert_query_prune_and_clear() {
        let db = DbHandle::open_in_memory().unwrap();
        insert_snapshot(
            &db,
            &SnapshotRow {
                provider_id: 0,
                window_idx: 0,
                captured_at: 100,
                remaining: Some(80),
                reset_at: Some(500),
                credits: Some(2),
                status: "ready".to_string(),
            },
        )
        .unwrap();
        insert_snapshot(
            &db,
            &SnapshotRow {
                provider_id: 0,
                window_idx: 0,
                captured_at: 200,
                remaining: Some(68),
                reset_at: Some(500),
                credits: Some(2),
                status: "ready".to_string(),
            },
        )
        .unwrap();
        let latest = latest_for_provider(&db, 0, 0).unwrap().unwrap();
        assert_eq!(latest.remaining, Some(68));
        assert_eq!(snapshots_since(&db, 0, 0, 150).unwrap().len(), 1);
        let pruned = prune_older_than(&db, 150).unwrap();
        assert_eq!(pruned, 1);
        assert_eq!(snapshots_since(&db, 0, 0, 0).unwrap().len(), 1);
        clear_history(&db).unwrap();
        assert!(latest_for_provider(&db, 0, 0).unwrap().is_none());
    }
}
