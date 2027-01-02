use rusqlite::{OptionalExtension, Result, params};

use super::DbHandle;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountRecord {
    pub provider_id: usize,
    pub auth_method: String,
    pub label: Option<String>,
    pub last_ok_at: Option<i64>,
    pub last_error: Option<String>,
}

pub fn upsert_account(db: &DbHandle, rec: &AccountRecord) -> Result<()> {
    db.conn().execute(
        "INSERT INTO provider_accounts (provider_id, auth_method, label, last_ok_at, last_error)
         VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(provider_id) DO UPDATE SET
           auth_method = excluded.auth_method,
           label       = excluded.label,
           last_ok_at  = excluded.last_ok_at,
           last_error  = excluded.last_error",
        params![
            rec.provider_id as i64,
            rec.auth_method,
            rec.label,
            rec.last_ok_at,
            rec.last_error
        ],
    )?;
    Ok(())
}

pub fn get_account(db: &DbHandle, provider_id: usize) -> Result<Option<AccountRecord>> {
    db.conn()
        .query_row(
            "SELECT provider_id, auth_method, label, last_ok_at, last_error
             FROM provider_accounts WHERE provider_id = ?1",
            params![provider_id as i64],
            |row| {
                Ok(AccountRecord {
                    provider_id: row.get::<_, i64>(0)? as usize,
                    auth_method: row.get(1)?,
                    label: row.get(2)?,
                    last_ok_at: row.get(3)?,
                    last_error: row.get(4)?,
                })
            },
        )
        .optional()
}

pub fn list_accounts(db: &DbHandle) -> Result<Vec<AccountRecord>> {
    let mut stmt = db.conn().prepare(
        "SELECT provider_id, auth_method, label, last_ok_at, last_error
         FROM provider_accounts ORDER BY provider_id ASC",
    )?;
    let rows = stmt.query_map([], |row| {
        Ok(AccountRecord {
            provider_id: row.get::<_, i64>(0)? as usize,
            auth_method: row.get(1)?,
            label: row.get(2)?,
            last_ok_at: row.get(3)?,
            last_error: row.get(4)?,
        })
    })?;
    rows.collect()
}

pub fn delete_account(db: &DbHandle, provider_id: usize) -> Result<()> {
    db.conn().execute(
        "DELETE FROM provider_accounts WHERE provider_id = ?1",
        params![provider_id as i64],
    )?;
    Ok(())
}
