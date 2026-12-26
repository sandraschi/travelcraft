#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;
use travelcraft_baedeker::builtins::builtin_cartridges;
use travelcraft_core::TravelCraftEngine;

fn temp_db(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "tc-builtins-{name}-{}-{}",
        std::process::id(),
        chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default()
    ));
    std::fs::create_dir_all(&dir).expect("dir");
    dir.join("travelcraft.db")
}

fn ids(engine: &TravelCraftEngine) -> Vec<String> {
    let mut ids: Vec<String> = engine
        .cartridge_list(&Default::default())
        .expect("list")
        .into_iter()
        .map(|s| s.id)
        .collect();
    ids.sort();
    ids
}

#[test]
fn fresh_db_installs_all() {
    let engine = TravelCraftEngine::new_in_memory().expect("engine");
    let mut shipped: Vec<String> = builtin_cartridges().into_iter().map(|c| c.id).collect();
    shipped.sort();
    assert_eq!(ids(&engine), shipped);
    let again = engine.ensure_builtin_cartridges().expect("again");
    assert!(again.installed.is_empty() && again.updated.is_empty());
}

#[test]
fn deleted_stays_deleted() {
    let path = temp_db("deleted");
    {
        let engine = TravelCraftEngine::open(&path).expect("open");
        engine.cartridge_delete("it-venice", false).expect("delete");
    }
    let engine = TravelCraftEngine::open(&path).expect("reopen");
    assert!(!ids(&engine).contains(&"it-venice".to_string()));
    let report = engine.ensure_builtin_cartridges().expect("ensure");
    assert_eq!(report.kept_deleted, vec!["it-venice".to_string()]);
    engine
        .cartridge_restore_builtin("it-venice")
        .expect("restore");
    assert!(ids(&engine).contains(&"it-venice".to_string()));
}

#[test]
fn edited_is_kept_and_seed_does_not_overwrite() {
    let path = temp_db("edited");
    {
        let engine = TravelCraftEngine::open(&path).expect("open");
        let mut venice = engine.cartridge_get("it-venice").expect("venice");
        venice.subtitle = "My own notes".to_string();
        engine.cartridge_upsert(&venice).expect("edit");
        engine.cartridge_seed_all().expect("seed");
        assert_eq!(
            engine.cartridge_get("it-venice").expect("get").subtitle,
            "My own notes"
        );
    }
    let engine = TravelCraftEngine::open(&path).expect("reopen");
    assert_eq!(
        engine.cartridge_get("it-venice").expect("get").subtitle,
        "My own notes"
    );
    let report = engine.ensure_builtin_cartridges().expect("ensure");
    assert!(report.kept_user_edit.contains(&"it-venice".to_string()));
}

#[test]
fn unedited_is_upgraded() {
    let path = temp_db("upgrade");
    {
        let engine = TravelCraftEngine::open(&path).expect("open");
        // Pretend an older release shipped a different Kyoto and the user never touched it.
        let mut old = engine.cartridge_get("jp-kyoto").expect("kyoto");
        old.subtitle = "Old shipped text".to_string();
        engine.cartridge_upsert(&old).expect("old");
        engine.builtin_mark_shipped(&old).expect("mark");
    }
    let engine = TravelCraftEngine::open(&path).expect("reopen");
    let shipped = builtin_cartridges()
        .into_iter()
        .find(|c| c.id == "jp-kyoto")
        .expect("shipped");
    assert_eq!(
        engine.cartridge_get("jp-kyoto").expect("get").subtitle,
        shipped.subtitle
    );
}

#[test]
fn v030_db_edited_venice_is_kept() {
    let path = temp_db("v030");
    {
        // A v0.3.0 database: cartridges table filled by seed_all, no origins table.
        let conn = rusqlite::Connection::open(&path).expect("raw");
        conn.execute_batch(
            "CREATE TABLE cartridges (cartridge_id TEXT PRIMARY KEY, kind TEXT NOT NULL,
             parent_id TEXT, country_code TEXT NOT NULL, title TEXT NOT NULL,
             version TEXT NOT NULL, updated_at INTEGER NOT NULL, payload TEXT NOT NULL);",
        )
        .expect("schema");
        for mut c in builtin_cartridges() {
            if c.id == "it-venice" {
                c.subtitle = "Edited in 0.3.0".to_string();
            }
            conn.execute(
                "INSERT INTO cartridges VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7)",
                rusqlite::params![
                    c.id,
                    c.kind.as_str(),
                    c.parent_id,
                    c.country_code,
                    c.title,
                    c.version,
                    c.to_json_string().expect("json")
                ],
            )
            .expect("insert");
        }
    }
    let engine = TravelCraftEngine::open(&path).expect("open");
    assert_eq!(
        engine.cartridge_get("it-venice").expect("get").subtitle,
        "Edited in 0.3.0"
    );
    let report = engine.ensure_builtin_cartridges().expect("ensure");
    assert!(report.kept_user_edit.contains(&"it-venice".to_string()));
    assert!(!report.kept_user_edit.contains(&"jp-kyoto".to_string()));
}
