//! Pre-baked static offline translations for built-in country editions (`AT`, `JP`),
//! all 17 chrono-waypoints, knowledge-tree branches, and all 10 built-in cartridges
//! (`it`, `it-venice`, `at`, `at-salzburg`, `gb`, `gb-london`, `fr`, `fr-paris`,
//! `jp`, `jp-kyoto`) across `de`, `fr`, `es`, `ja`, `ko`, and `zh`.
//!
//! English (`en`) is the canonical source in Rust structs and is returned untouched.
//! All 6 non-English JSON bundles are embedded at compile time (`include_str!`) and
//! parsed lazily once per locale via `OnceLock`, keeping TravelCraft 100% offline.

use std::collections::HashMap;
use std::sync::OnceLock;

use serde::Deserialize;

use crate::cartridge::ResolvedCartridge;
use crate::{ChronoWaypoint, CountryEdition, KnowledgeTree};

const DE_JSON: &str = include_str!("../data/packs_i18n/de.json");
const FR_JSON: &str = include_str!("../data/packs_i18n/fr.json");
const ES_JSON: &str = include_str!("../data/packs_i18n/es.json");
const JA_JSON: &str = include_str!("../data/packs_i18n/ja.json");
const KO_JSON: &str = include_str!("../data/packs_i18n/ko.json");
const ZH_JSON: &str = include_str!("../data/packs_i18n/zh.json");

#[derive(Debug, Deserialize)]
struct EditionOverlay {
    title: String,
    subtitle: String,
    route_title: String,
    practical: String,
}

#[derive(Debug, Deserialize)]
struct WaypointOverlay {
    name: String,
    region: String,
    historic_narrative: String,
    acoustic_profile: String,
    architectural_era: String,
    olfactory_notes: String,
    light_condition: String,
    visitor_info: String,
}

#[derive(Debug, Deserialize)]
struct CartridgeOverlay {
    title: String,
    subtitle: String,
    description: String,
    tipping_and_cover: String,
    transit_basics: String,
    general_notes: String,
}

#[derive(Debug, Default, Deserialize)]
struct PackLocaleBundle {
    #[serde(default)]
    editions: HashMap<String, EditionOverlay>,
    #[serde(default)]
    trees: HashMap<String, String>,
    #[serde(default)]
    branches: HashMap<String, String>,
    #[serde(default)]
    waypoints: HashMap<String, WaypointOverlay>,
    #[serde(default)]
    cartridges: HashMap<String, CartridgeOverlay>,
}

fn parse_bundle(raw: &str) -> PackLocaleBundle {
    serde_json::from_str(raw).unwrap_or_default()
}

fn bundle_for(locale_code: &str) -> Option<&'static PackLocaleBundle> {
    static DE: OnceLock<PackLocaleBundle> = OnceLock::new();
    static FR: OnceLock<PackLocaleBundle> = OnceLock::new();
    static ES: OnceLock<PackLocaleBundle> = OnceLock::new();
    static JA: OnceLock<PackLocaleBundle> = OnceLock::new();
    static KO: OnceLock<PackLocaleBundle> = OnceLock::new();
    static ZH: OnceLock<PackLocaleBundle> = OnceLock::new();

    match locale_code.to_ascii_lowercase().as_str() {
        "de" => Some(DE.get_or_init(|| parse_bundle(DE_JSON))),
        "fr" => Some(FR.get_or_init(|| parse_bundle(FR_JSON))),
        "es" => Some(ES.get_or_init(|| parse_bundle(ES_JSON))),
        "ja" => Some(JA.get_or_init(|| parse_bundle(JA_JSON))),
        "ko" => Some(KO.get_or_init(|| parse_bundle(KO_JSON))),
        "zh" => Some(ZH.get_or_init(|| parse_bundle(ZH_JSON))),
        _ => None,
    }
}

/// Apply pre-baked static translations to a single `ChronoWaypoint` in place.
pub fn localize_waypoint(wp: &mut ChronoWaypoint, locale_code: &str) {
    let Some(bundle) = bundle_for(locale_code) else {
        return;
    };
    if let Some(ov) = bundle.waypoints.get(&wp.id) {
        wp.name = ov.name.clone();
        wp.region = ov.region.clone();
        wp.historic_narrative = ov.historic_narrative.clone();
        wp.sensory_profile.acoustic_profile = ov.acoustic_profile.clone();
        wp.sensory_profile.architectural_era = ov.architectural_era.clone();
        wp.sensory_profile.olfactory_notes = ov.olfactory_notes.clone();
        wp.sensory_profile.light_condition = ov.light_condition.clone();
        wp.visitor_info = ov.visitor_info.clone();
    }
}

/// Apply pre-baked static translations to a `CountryEdition` (title, subtitle,
/// route title, and all waypoints) in place.
pub fn localize_edition(edition: &mut CountryEdition, locale_code: &str) {
    let Some(bundle) = bundle_for(locale_code) else {
        return;
    };
    if let Some(ov) = bundle.editions.get(&edition.country_code) {
        edition.title = ov.title.clone();
        edition.subtitle = ov.subtitle.clone();
        if let Some(first_route) = edition.curated_routes.first_mut() {
            first_route.title = ov.route_title.clone();
        }
    }
    for route in &mut edition.curated_routes {
        for wp in &mut route.waypoints {
            localize_waypoint(wp, locale_code);
        }
    }
}

/// Return the localized practical survival note for a country edition (`AT`/`JP`),
/// if available for `locale_code`.
pub fn localized_practical(country_code: &str, locale_code: &str) -> Option<&'static str> {
    let bundle = bundle_for(locale_code)?;
    bundle
        .editions
        .get(country_code)
        .map(|ov| ov.practical.as_str())
}

/// Apply pre-baked static translations to a `KnowledgeTree` (tree title and branch titles).
pub fn localize_knowledge_tree(tree: &mut KnowledgeTree, locale_code: &str) {
    let Some(bundle) = bundle_for(locale_code) else {
        return;
    };
    if let Some(title) = bundle.trees.get(&tree.country_code) {
        tree.title = title.clone();
    }
    for branch in &mut tree.branches {
        if let Some(title) = bundle.branches.get(&branch.id) {
            branch.title = title.clone();
        }
    }
}

/// Translate a built-in cartridge's title for roster lists.
pub fn localize_cartridge_title(id: &str, fallback_title: &str, locale_code: &str) -> String {
    bundle_for(locale_code)
        .and_then(|b| b.cartridges.get(id))
        .map(|ov| ov.title.clone())
        .unwrap_or_else(|| fallback_title.to_string())
}

/// Apply pre-baked static translations to a `ResolvedCartridge` (header, survival
/// highlights, and embedded chrono-waypoints) in place.
pub fn localize_cartridge(resolved: &mut ResolvedCartridge, locale_code: &str) {
    let Some(bundle) = bundle_for(locale_code) else {
        return;
    };
    if let Some(ov) = bundle.cartridges.get(&resolved.cartridge.id) {
        resolved.cartridge.title = ov.title.clone();
        resolved.cartridge.subtitle = ov.subtitle.clone();
        resolved.cartridge.description = ov.description.clone();
        resolved.effective_survival_kit.tipping_and_cover = ov.tipping_and_cover.clone();
        resolved.effective_survival_kit.transit_basics = ov.transit_basics.clone();
        resolved.effective_survival_kit.general_notes = ov.general_notes.clone();
    }
    if let Some(ref pid) = resolved.parent_id {
        if let Some(parent_ov) = bundle.cartridges.get(pid) {
            resolved.parent_title = Some(parent_ov.title.clone());
        }
    }
    for wp in &mut resolved.cartridge.waypoints {
        localize_waypoint(wp, locale_code);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::BaedekerCatalog;

    const NON_EN_LOCALES: &[&str] = &["de", "fr", "es", "ja", "ko", "zh"];
    const BUILTIN_CARTRIDGES: &[&str] = &[
        "it",
        "it-venice",
        "at",
        "at-salzburg",
        "gb",
        "gb-london",
        "fr",
        "fr-paris",
        "jp",
        "jp-kyoto",
    ];

    #[test]
    fn all_6_locale_bundles_parse_and_cover_editions_waypoints_and_cartridges() {
        let all_wps = BaedekerCatalog::all_waypoints();
        assert_eq!(all_wps.len(), 17);

        for &loc in NON_EN_LOCALES {
            let bundle_opt = bundle_for(loc);
            assert!(bundle_opt.is_some(), "missing bundle for {loc}");
            let Some(bundle) = bundle_opt else {
                continue;
            };
            assert!(
                bundle.editions.contains_key("AT") && bundle.editions.contains_key("JP"),
                "{loc}: missing AT or JP edition"
            );
            assert!(
                localized_practical("AT", loc).is_some()
                    && localized_practical("JP", loc).is_some(),
                "{loc}: missing practical"
            );

            for (_, wp) in &all_wps {
                let ov = bundle.waypoints.get(&wp.id);
                assert!(ov.is_some(), "{loc}: missing waypoint {}", wp.id);
                if let Some(ov) = ov {
                    assert!(!ov.name.trim().is_empty());
                    assert!(!ov.historic_narrative.trim().is_empty());
                    assert!(!ov.visitor_info.trim().is_empty());
                }
            }

            for &cid in BUILTIN_CARTRIDGES {
                let ov = bundle.cartridges.get(cid);
                assert!(ov.is_some(), "{loc}: missing cartridge {cid}");
                if let Some(ov) = ov {
                    assert!(!ov.title.trim().is_empty());
                    assert!(!ov.subtitle.trim().is_empty());
                    assert!(!ov.transit_basics.trim().is_empty());
                }
            }

            let mut at = BaedekerCatalog::get_austria_craft();
            let en_title = at.title.clone();
            localize_edition(&mut at, loc);
            assert_ne!(at.title, en_title, "{loc}: AT edition title not translated");

            let mut tree = BaedekerCatalog::get_austria_knowledge_tree();
            localize_knowledge_tree(&mut tree, loc);
            assert_ne!(tree.title, "Austria Sovereign Knowledge Base");
        }
    }
}
