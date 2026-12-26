#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use travelcraft_core::TravelCraftEngine;

#[test]
fn every_city_cartridge_is_a_map_with_its_own_places() {
    let engine = TravelCraftEngine::new_in_memory().expect("engine");
    let views = engine.city_views().expect("views");
    let ids: Vec<&str> = views.iter().map(|v| v.id.as_str()).collect();
    for id in [
        "at-vienna",
        "jp-tokyo",
        "it-venice",
        "gb-london",
        "fr-paris",
        "jp-kyoto",
    ] {
        assert!(ids.contains(&id), "{id} missing from {ids:?}");
    }
    let vienna = views.iter().find(|v| v.id == "at-vienna").expect("vienna");
    assert_eq!(vienna.country_code, "AT");
    assert!(vienna.places.iter().any(|p| p.id == "at_stephansdom"));
    assert!(vienna.places.iter().any(|p| p.id == "at_schoenbrunn"));
    assert!(vienna.places.iter().all(|p| p.id != "at_hallstatt"));
    for view in &views {
        for place in &view.places {
            assert!(
                view.contains(place.lat, place.lon),
                "{} {} outside",
                view.id,
                place.id
            );
        }
    }
    let at_point = engine.city_view_at(48.2085, 16.3738).expect("vienna point");
    assert_eq!(at_point.id, "at-vienna");
    assert!(engine.city_view_at(0.0, 0.0).is_none());
}

#[test]
fn seed_puts_city_stops_on_the_board_once() {
    let engine = TravelCraftEngine::new_in_memory().expect("engine");
    let inserted = engine.kanban_seed_cities().expect("seed");
    assert!(inserted >= 2);
    let cards = engine.kanban_list().expect("list");
    assert_eq!(cards.len(), inserted);
    let stephans = cards
        .iter()
        .find(|c| c.title.contains("Stephansdom"))
        .expect("stephansdom card");
    assert_eq!(stephans.city, "at-vienna");
    assert_eq!(stephans.column_id, "this_trip");
    assert!(stephans.lat.is_some());
    let nihon = cards
        .iter()
        .find(|c| c.title.contains("Nihonbashi"))
        .expect("nihonbashi card");
    assert_eq!(nihon.city, "jp-tokyo");
    assert!(cards.iter().all(|c| !c.title.contains("Hallstatt")));
    assert_eq!(engine.kanban_seed_cities().expect("second seed"), 0);
}

#[test]
fn kanban_accepts_any_city_cartridge() {
    let engine = TravelCraftEngine::new_in_memory().expect("engine");
    let card = engine
        .kanban_add("Torcello", "it-venice", "")
        .expect("venice");
    assert_eq!(card.city, "it-venice");
    let err = engine
        .kanban_add("Night bus", "osaka", "")
        .expect_err("osaka");
    assert_eq!(err.kind(), "invalid");
}

#[test]
fn v0_board_is_migrated_and_backed_up() {
    let path = temp_db_path();
    cleanup(&path);
    {
        let conn = rusqlite::Connection::open(&path).expect("raw");
        conn.execute_batch(
            "CREATE TABLE kanban_cards (card_id TEXT PRIMARY KEY, column_id TEXT NOT NULL,
             title TEXT NOT NULL, city TEXT NOT NULL, note TEXT NOT NULL, lat REAL, lon REAL,
             sort_key INTEGER NOT NULL);
             INSERT INTO kanban_cards VALUES ('a', 'booked', 'Opera', 'vienna', 'Standing room', NULL, NULL, 10);
             INSERT INTO kanban_cards VALUES ('b', 'done', 'Ueno', 'tokyo', '', NULL, NULL, 20);",
        )
        .expect("old board");
    }
    let engine = TravelCraftEngine::open(&path).expect("open");
    let cards = engine.kanban_list().expect("list");
    let opera = cards.iter().find(|c| c.card_id == "a").expect("a");
    assert_eq!(
        (opera.city.as_str(), opera.column_id.as_str()),
        ("at-vienna", "booked")
    );
    assert_eq!(opera.note, "Standing room");
    let ueno = cards.iter().find(|c| c.card_id == "b").expect("b");
    assert_eq!(ueno.city, "jp-tokyo");
    let backup = path.with_file_name(format!(
        "{}.bak-v0",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default()
    ));
    assert!(backup.exists(), "no backup at {}", backup.display());
    drop(engine);
    // A second open changes nothing and makes no new backup.
    std::fs::remove_file(&backup).expect("remove backup");
    let engine = TravelCraftEngine::open(&path).expect("reopen");
    assert_eq!(engine.kanban_list().expect("list").len(), cards.len());
    assert!(!backup.exists());
    drop(engine);
    cleanup(&path);
}
#[test]
fn add_move_and_delete_round_trip() {
    let engine = TravelCraftEngine::new_in_memory().expect("engine");
    let err = engine
        .kanban_add("  ", "at-vienna", "")
        .expect_err("blank title");
    assert_eq!(err.kind(), "invalid");
    let err = engine
        .kanban_add("Night bus", "osaka", "")
        .expect_err("bad city");
    assert_eq!(err.kind(), "invalid");
    let card = engine
        .kanban_add("Ueno morning", "jp-tokyo", "Before the museums open")
        .expect("add");
    assert_eq!(card.column_id, "backlog");
    assert_eq!(card.city, "jp-tokyo");
    engine.kanban_move(&card.card_id, "booked").expect("move");
    let listed = engine.kanban_list().expect("list");
    let found = listed
        .iter()
        .find(|c| c.card_id == card.card_id)
        .expect("card");
    assert_eq!(found.column_id, "booked");
    let missing = engine
        .kanban_move("no-such-card", "done")
        .expect_err("missing");
    assert_eq!(missing.kind(), "not_found");
    let bad_col = engine
        .kanban_move(&card.card_id, "later")
        .expect_err("bad column");
    assert_eq!(bad_col.kind(), "invalid");
    engine.kanban_delete(&card.card_id).expect("delete");
    assert!(engine
        .kanban_list()
        .expect("list")
        .iter()
        .all(|c| c.card_id != card.card_id));
}

#[test]
fn moved_card_survives_reopen() {
    let path = temp_db_path();
    cleanup(&path);
    let card_id = {
        let engine = TravelCraftEngine::open(&path).expect("open");
        engine.kanban_seed_cities().expect("seed");
        let cards = engine.kanban_list().expect("list");
        let card = cards
            .iter()
            .find(|c| c.title.contains("Stephansdom"))
            .expect("card");
        engine.kanban_move(&card.card_id, "done").expect("move");
        card.card_id.clone()
    };
    let engine = TravelCraftEngine::open(&path).expect("reopen");
    let cards = engine.kanban_list().expect("list");
    let card = cards.iter().find(|c| c.card_id == card_id).expect("kept");
    assert_eq!(card.column_id, "done");
    assert_eq!(engine.kanban_seed_cities().expect("no reseed"), 0);
    drop(engine);
    cleanup(&path);
}

fn temp_db_path() -> PathBuf {
    let ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    std::env::temp_dir().join(format!(
        "travelcraft-kanban-{}-{ms}-{n}.db",
        std::process::id()
    ))
}

fn cleanup(path: &std::path::Path) {
    let text = path.to_string_lossy().to_string();
    let _ = std::fs::remove_file(path);
    let _ = std::fs::remove_file(format!("{text}-wal"));
    let _ = std::fs::remove_file(format!("{text}-shm"));
}
