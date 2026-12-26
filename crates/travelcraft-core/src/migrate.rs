//! Database upgrades, tracked in `PRAGMA user_version`.
//! 0 -> 1: trip board cities become cartridge ids (vienna -> at-vienna,
//! tokyo -> jp-tokyo). A file database with old cards is copied to
//! `<file>.bak-v0` first.

use rusqlite::params;

use crate::cities::legacy_city_id;
use crate::{db_err, TravelCraftEngine, TravelCraftError};

pub const SCHEMA_VERSION: i64 = 1;

impl TravelCraftEngine {
    pub(crate) fn migrate(&self) -> Result<(), TravelCraftError> {
        let conn = self.lock();
        let version: i64 = conn
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(db_err)?;
        if version >= 1 {
            return Ok(());
        }
        let mut old: Vec<(String, String)> = Vec::new();
        {
            let mut stmt = conn
                .prepare("SELECT card_id, city FROM kanban_cards")
                .map_err(db_err)?;
            let rows = stmt
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
                .map_err(db_err)?;
            for row in rows {
                let (card_id, city) = row.map_err(db_err)?;
                if let Some(new_id) = legacy_city_id(&city) {
                    old.push((card_id, new_id.to_string()));
                }
            }
        }
        if !old.is_empty() {
            if let Some(path) = self.db_path() {
                let backup = format!("{}.bak-v0", path.to_string_lossy());
                if !std::path::Path::new(&backup).exists() {
                    conn.execute("VACUUM INTO ?1", params![backup])
                        .map_err(db_err)?;
                }
            }
        }
        let tx = conn.unchecked_transaction().map_err(db_err)?;
        for (card_id, new_id) in &old {
            tx.execute(
                "UPDATE kanban_cards SET city = ?1 WHERE card_id = ?2",
                params![new_id, card_id],
            )
            .map_err(db_err)?;
        }
        tx.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION};"))
            .map_err(db_err)?;
        tx.commit().map_err(db_err)?;
        Ok(())
    }
}
