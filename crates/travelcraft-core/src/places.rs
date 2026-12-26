//! One place lookup for every feature: countries and cities are cartridges.
//!
//! `get_country` keeps the old `CountryEdition` shape, so the planner, MCP tools and CLI work for
//! every installed place without each of them knowing about cartridges.

use crate::cartridges::CartridgeFilter;
use crate::{TravelCraftEngine, TravelCraftError};
use std::collections::HashSet;
use travelcraft_baedeker::cartridge::{CartridgeKind, CartridgeSummary, ResolvedCartridge};
use travelcraft_baedeker::{ChronoWaypoint, CountryEdition, CuratedRoute, KnowledgeTree};

/// Other names people use. Titles and ids already match without this list.
const ALIASES: &[(&str, &str)] = &[
    ("wien", "at-vienna"),
    ("oesterreich", "at"),
    ("österreich", "at"),
    ("tokio", "jp-tokyo"),
    ("venedig", "it-venice"),
    ("venezia", "it-venice"),
    ("uk", "gb"),
    ("england", "gb"),
    ("great britain", "gb"),
    ("deutschland", "de"),
    ("germany", "de"),
    ("china", "cn"),
];

fn pick<'a>(
    query: &str,
    found: Vec<&'a CartridgeSummary>,
) -> Result<Option<&'a CartridgeSummary>, TravelCraftError> {
    match found.as_slice() {
        [] => Ok(None),
        [one] => Ok(Some(one)),
        many => Err(TravelCraftError::Invalid(format!(
            "'{query}' matches several places: {}. Use one of these ids.",
            many.iter()
                .map(|s| s.id.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ))),
    }
}

impl TravelCraftEngine {
    /// Finds a place by id, country code, title or a known other name, in that order.
    pub fn resolve_place(&self, query: &str) -> Result<ResolvedCartridge, TravelCraftError> {
        let q = query.trim().to_lowercase();
        if q.is_empty() {
            return Err(TravelCraftError::NotFound("empty place name".to_string()));
        }
        let all = self.cartridge_list(&CartridgeFilter::default())?;
        let by_id = |id: &str| all.iter().filter(|s| s.id == id).collect::<Vec<_>>();
        let steps: [Vec<&CartridgeSummary>; 3] = [
            by_id(&q),
            all.iter()
                .filter(|s| s.kind == CartridgeKind::Country && s.country_code.to_lowercase() == q)
                .collect(),
            all.iter().filter(|s| s.title.to_lowercase() == q).collect(),
        ];
        for found in steps {
            if let Some(hit) = pick(query.trim(), found)? {
                return self.cartridge_resolve(&hit.id);
            }
        }
        if let Some((_, id)) = ALIASES.iter().find(|(name, _)| *name == q) {
            if let Some(hit) = pick(query.trim(), by_id(id))? {
                return self.cartridge_resolve(&hit.id);
            }
        }
        Err(TravelCraftError::NotFound(format!(
            "place '{}'",
            query.trim()
        )))
    }

    /// The place as a country edition. A country also carries the stops of its cities.
    pub fn get_country(&self, query: &str) -> Result<CountryEdition, TravelCraftError> {
        let resolved = self.resolve_place(query)?;
        self.edition_of(&resolved)
    }

    /// Every country cartridge as an edition, by title.
    pub fn list_countries(&self) -> Vec<CountryEdition> {
        let filter = CartridgeFilter {
            kind: Some(CartridgeKind::Country),
            ..CartridgeFilter::default()
        };
        let mut countries = self.cartridge_list(&filter).unwrap_or_default();
        countries.sort_by(|a, b| a.title.cmp(&b.title));
        countries
            .iter()
            .filter_map(|s| self.cartridge_resolve(&s.id).ok())
            .filter_map(|r| self.edition_of(&r).ok())
            .collect()
    }

    /// The knowledge tree of a place, inherited from its country when it has none of its own.
    pub fn get_knowledge_tree(&self, query: &str) -> Result<KnowledgeTree, TravelCraftError> {
        let resolved = self.resolve_place(query)?;
        let c = &resolved.cartridge;
        if resolved.effective_knowledge_branches.is_empty() {
            return Err(TravelCraftError::NotFound(format!(
                "knowledge tree for '{}'",
                c.title
            )));
        }
        let title = c
            .knowledge_tree
            .as_ref()
            .map(|t| t.title.clone())
            .unwrap_or_else(|| format!("{} knowledge tree", c.title));
        Ok(KnowledgeTree {
            country_code: c.country_code.clone(),
            title,
            branches: resolved.effective_knowledge_branches.clone(),
        })
    }

    fn edition_of(&self, resolved: &ResolvedCartridge) -> Result<CountryEdition, TravelCraftError> {
        let c = &resolved.cartridge;
        let mut seen = HashSet::new();
        let mut routes = Vec::new();
        for route in &c.routes {
            let mut route = route.clone();
            route.waypoints.retain(|w| seen.insert(w.id.clone()));
            if !route.waypoints.is_empty() {
                routes.push(route);
            }
        }
        let mut add = |id: String, title: String, stops: &[ChronoWaypoint]| {
            let new: Vec<ChronoWaypoint> = stops
                .iter()
                .filter(|w| seen.insert(w.id.clone()))
                .cloned()
                .collect();
            if !new.is_empty() {
                routes.push(CuratedRoute {
                    route_id: id,
                    title,
                    estimated_days: u32::try_from(new.len().div_ceil(3)).unwrap_or(1),
                    waypoints: new,
                });
            }
        };
        add(
            format!("{}-highlights", c.id),
            format!("{} highlights", c.title),
            &c.waypoints,
        );
        if c.kind == CartridgeKind::Country {
            let filter = CartridgeFilter {
                parent_id: Some(c.id.clone()),
                ..CartridgeFilter::default()
            };
            let mut cities = self.cartridge_list(&filter)?;
            cities.sort_by(|a, b| a.title.cmp(&b.title));
            for city in cities {
                let child = self.cartridge_get(&city.id)?;
                add(
                    format!("{}-highlights", child.id),
                    child.title.clone(),
                    &child.waypoints,
                );
            }
        }
        Ok(CountryEdition {
            country_code: c.country_code.clone(),
            title: c.title.clone(),
            subtitle: c.subtitle.clone(),
            default_currency: resolved.effective_currency.clone(),
            curated_routes: routes,
        })
    }
}
