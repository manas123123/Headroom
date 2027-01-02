use rusqlite::{OptionalExtension, Result, params};
use serde::{Deserialize, Serialize};

use super::DbHandle;

const SETTINGS_KEY: &str = "app_settings_v1";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PersistedSettings {
    pub onboarding_completed: bool,
    pub theme_id: String,
    pub skin_id: String,
    pub refresh_sec: u32,
    pub retention_days: u32,
    pub alert_enabled: bool,
    pub alert_reset: bool,
    pub alert_reset_scope: String,
    pub enabled_order: Vec<usize>,
}

pub fn save_settings(db: &DbHandle, settings: &PersistedSettings) -> Result<()> {
    let json = serde_json::to_string(settings)
        .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
    db.conn().execute(
        "INSERT INTO settings (key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![SETTINGS_KEY, json],
    )?;
    Ok(())
}

pub fn load_settings(db: &DbHandle) -> Result<Option<PersistedSettings>> {
    let raw: Option<String> = db
        .conn()
        .query_row(
            "SELECT value FROM settings WHERE key = ?1",
            params![SETTINGS_KEY],
            |row| row.get(0),
        )
        .optional()?;
    match raw {
        Some(json) => {
            let parsed = serde_json::from_str::<PersistedSettings>(&json)
                .map_err(|e| rusqlite::Error::FromSqlConversionFailure(0, rusqlite::types::Type::Text, Box::new(e)))?;
            Ok(Some(parsed))
        }
        None => Ok(None),
    }
}
