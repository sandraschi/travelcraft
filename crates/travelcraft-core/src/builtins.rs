//! Built-in cartridges are installed and upgraded without touching what the person changed.
//!
//! `cartridge_origins` remembers the payload of each built-in as it was last installed. A
//! stored cartridge equal to that payload is untouched and may be upgraded. A different one was
//! edited and is kept. A missing one with an origin row was deleted and stays deleted.

use crate::{db_err, TravelCraftEngine, TravelCraftError};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use travelcraft_baedeker::builtins::builtin_cartridges;
use travelcraft_baedeker::cartridge::{Cartridge, CartridgeSummary};

/// What [`TravelCraftEngine::ensure_builtin_cartridges`] did, by cartridge id.
#[derive(Debug, Clone, Default, Serialize)]
pub struct BuiltinReport {
    pub installed: Vec<String>,
    pub updated: Vec<String>,
    pub kept_user_edit: Vec<String>,
    pub kept_deleted: Vec<String>,
    /// Not installed because its country cartridge is missing.
    pub skipped_no_parent: Vec<String>,
}

impl TravelCraftEngine {
    pub(crate) fn create_origins_table(
        conn: &rusqlite::Connection,
    ) -> Result<(), TravelCraftError> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS cartridge_origins (
                cartridge_id TEXT PRIMARY KEY,
                shipped_payload TEXT NOT NULL
            );",
        )
        .map_err(db_err)
    }

    fn stored_payload(&self, id: &str) -> Result<Option<String>, TravelCraftError> {
        self.lock()
            .query_row(
                "SELECT payload FROM cartridges WHERE cartridge_id = ?1",
                params![id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)
    }

    fn origin_payload(&self, id: &str) -> Result<Option<String>, TravelCraftError> {
        self.lock()
            .query_row(
                "SELECT shipped_payload FROM cartridge_origins WHERE cartridge_id = ?1",
                params![id],
                |r| r.get(0),
            )
            .optional()
            .map_err(db_err)
    }

    /// Records `cartridge` as the shipped state of its built-in.
    pub fn builtin_mark_shipped(&self, cartridge: &Cartridge) -> Result<(), TravelCraftError> {
        let payload = cartridge.to_json_string()?;
        self.lock()
            .execute(
                "INSERT INTO cartridge_origins (cartridge_id, shipped_payload) VALUES (?1, ?2)
                 ON CONFLICT(cartridge_id) DO UPDATE SET shipped_payload = excluded.shipped_payload",
                params![&cartridge.id, payload],
            )
            .map_err(db_err)?;
        Ok(())
    }

    fn install_builtin(&self, cartridge: &Cartridge) -> Result<CartridgeSummary, TravelCraftError> {
        let summary = self.cartridge_upsert(cartridge)?;
        self.builtin_mark_shipped(cartridge)?;
        Ok(summary)
    }

    /// Installs missing built-ins and upgrades untouched ones. Runs every time an engine opens.
    pub fn ensure_builtin_cartridges(&self) -> Result<BuiltinReport, TravelCraftError> {
        let mut report = BuiltinReport::default();
        for shipped in builtin_cartridges() {
            let id = shipped.id.clone();
            let shipped_payload = shipped.to_json_string()?;
            let stored = self.stored_payload(&id)?;
            let origin = self.origin_payload(&id)?;
            match (stored, origin) {
                (None, Some(_)) => report.kept_deleted.push(id),
                (None, None) => {
                    let parent_missing = match &shipped.parent_id {
                        Some(parent) => self.stored_payload(parent)?.is_none(),
                        None => false,
                    };
                    if parent_missing {
                        report.skipped_no_parent.push(id);
                    } else {
                        self.install_builtin(&shipped)?;
                        report.installed.push(id);
                    }
                }
                (Some(stored), Some(origin)) => {
                    if stored != origin {
                        report.kept_user_edit.push(id);
                    } else if stored != shipped_payload {
                        self.install_builtin(&shipped)?;
                        report.updated.push(id);
                    }
                }
                // A database from before origins were recorded: equal means untouched.
                (Some(stored), None) => {
                    self.builtin_mark_shipped(&shipped)?;
                    if stored != shipped_payload {
                        report.kept_user_edit.push(id);
                    }
                }
            }
        }
        Ok(report)
    }

    /// Puts a built-in back as shipped, replacing the person's version of it.
    pub fn cartridge_restore_builtin(
        &self,
        id: &str,
    ) -> Result<CartridgeSummary, TravelCraftError> {
        let shipped = builtin_cartridges()
            .into_iter()
            .find(|c| c.id == id)
            .ok_or_else(|| TravelCraftError::NotFound(format!("built-in cartridge '{id}'")))?;
        self.install_builtin(&shipped)
    }

    /// Summaries of the given built-ins as they are stored now. Deleted ones are left out.
    pub(crate) fn builtin_summaries(
        &self,
        ids: &[&str],
    ) -> Result<Vec<CartridgeSummary>, TravelCraftError> {
        self.ensure_builtin_cartridges()?;
        let all = self.cartridge_list(&Default::default())?;
        Ok(ids
            .iter()
            .filter_map(|id| all.iter().find(|s| s.id == *id).cloned())
            .collect())
    }
}
