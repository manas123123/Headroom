use rusqlite::{OptionalExtension, Result, params};

use super::DbHandle;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotRow {
    pub provider_id: usize,
    pub window_idx: usize,
    pub captured_at: i64,
    pub remaining: Option<u8>,
    pub reset_at: Option<i64>,
    pub credits: Option<u32>,
    pub status: String,
}

pub fn insert_snapshot(db: &DbHandle, row: &SnapshotRow) -> Result<()> {
    db.conn().execute(
        "INSERT INTO quota_snapshots
            (provider_id, window_idx, captured_at, remaining, reset_at, credits, status)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            row.provider_id as i64,
            row.window_idx as i64,
            row.captured_at,
            row.remaining.map(i64::from),
            row.reset_at,
            row.credits.map(i64::from),
            row.status
        ],
    )?;
    Ok(())
}

pub fn latest_for_provider(
    db: &DbHandle,
    provider_id: usize,
    window_idx: usize,
) -> Result<Option<SnapshotRow>> {
    db.conn()
        .query_row(
            "SELECT provider_id, window_idx, captured_at, remaining, reset_at, credits, status
             FROM quota_snapshots
             WHERE provider_id = ?1 AND window_idx = ?2
             ORDER BY captured_at DESC, id DESC
             LIMIT 1",
            params![provider_id as i64, window_idx as i64],
            map_snapshot_row,
        )
        .optional()
}

pub fn snapshots_since(
    db: &DbHandle,
    provider_id: usize,
    window_idx: usize,
    since_epoch: i64,
) -> Result<Vec<SnapshotRow>> {
    let mut stmt = db.conn().prepare(
        "SELECT provider_id, window_idx, captured_at, remaining, reset_at, credits, status
         FROM quota_snapshots
         WHERE provider_id = ?1 AND window_idx = ?2 AND captured_at >= ?3
         ORDER BY captured_at ASC, id ASC",
    )?;
    let rows = stmt.query_map(
        params![provider_id as i64, window_idx as i64, since_epoch],
        map_snapshot_row,
    )?;
    rows.collect()
}

pub fn prune_older_than(db: &DbHandle, cutoff_epoch: i64) -> Result<usize> {
    db.conn().execute(
        "DELETE FROM quota_snapshots WHERE captured_at < ?1",
        params![cutoff_epoch],
    )
}

pub fn clear_history(db: &DbHandle) -> Result<usize> {
    db.conn().execute("DELETE FROM quota_snapshots", [])
}

/// Returns `day_epoch_index -> max_used_pct` (`100 - remaining`) for the given providers.
/// Days with no recorded snapshots are omitted (never fabricated).
pub fn daily_max_used(
    db: &DbHandle,
    provider_ids: &[usize],
    since_epoch: i64,
) -> Result<std::collections::HashMap<i64, u32>> {
    use std::collections::HashMap;
    let mut map: HashMap<i64, u32> = HashMap::new();
    if provider_ids.is_empty() {
        return Ok(map);
    }
    let mut stmt = db.conn().prepare(
        "SELECT captured_at, remaining
         FROM quota_snapshots
         WHERE provider_id = ?1 AND remaining IS NOT NULL AND captured_at >= ?2",
    )?;
    for &pid in provider_ids {
        let rows = stmt.query_map(params![pid as i64, since_epoch], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?))
        })?;
        for r in rows {
            let (ts, rem) = r?;
            let day = ts.div_euclid(86_400);
            let used = 100u32.saturating_sub(rem.clamp(0, 100) as u32);
            map.entry(day)
                .and_modify(|cur| *cur = (*cur).max(used))
                .or_insert(used);
        }
    }
    Ok(map)
}

fn map_snapshot_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<SnapshotRow> {
    Ok(SnapshotRow {
        provider_id: row.get::<_, i64>(0)? as usize,
        window_idx: row.get::<_, i64>(1)? as usize,
        captured_at: row.get(2)?,
        remaining: row.get::<_, Option<i64>>(3)?.map(|v| v as u8),
        reset_at: row.get(4)?,
        credits: row.get::<_, Option<i64>>(5)?.map(|v| v as u32),
        status: row.get(6)?,
    })
}
