use std::sync::atomic::{AtomicUsize, Ordering};
use travelcraft_core::wander::{
    step_coords, GeocodeHit, WanderFilter, WanderSort, WanderTransport, WikiSummary,
};
use travelcraft_core::{TravelCraftEngine, TravelCraftError};

struct FakeWanderTransport {
    with_google: bool,
    with_kartaview: bool,
    fetch_calls: AtomicUsize,
}

impl FakeWanderTransport {
    fn new(with_google: bool, with_kartaview: bool) -> Self {
        Self {
            with_google,
            with_kartaview,
            fetch_calls: AtomicUsize::new(0),
        }
    }
}

impl WanderTransport for FakeWanderTransport {
    fn geocode(&self, query: &str) -> Result<GeocodeHit, TravelCraftError> {
        if query.to_ascii_lowercase().contains("hollabrunn") {
            return Ok(GeocodeHit {
                display_name: "Pfarrgasse 4, 2020 Hollabrunn, Lower Austria, Austria".into(),
                country: "Austria".into(),
                lat: 48.5622,
                lon: 16.0785,
            });
        }
        Err(TravelCraftError::NotFound(format!("unknown: {query}")))
    }

    fn geocode_google(
        &self,
        query: &str,
        _api_key: &str,
    ) -> Result<Option<GeocodeHit>, TravelCraftError> {
        if query.to_ascii_lowercase().contains("krypta") {
            return Ok(Some(GeocodeHit {
                display_name: "Kaisergruft (Imperial Crypt), Vienna, Austria".into(),
                country: "Austria".into(),
                lat: 48.2057,
                lon: 16.3698,
            }));
        }
        Ok(None)
    }

    fn wiki_summary(
        &self,
        _title_hint: Option<&str>,
        _lat: f64,
        _lon: f64,
    ) -> Result<Option<WikiSummary>, TravelCraftError> {
        Ok(Some(WikiSummary {
            title: "Hollabrunn".into(),
            extract: "Hollabrunn is a town in the Weinviertel region of Lower Austria.".into(),
            wiki_url: Some("https://en.wikipedia.org/wiki/Hollabrunn".into()),
            thumbnail_url: Some("https://upload.wikimedia.org/fake/hollabrunn.jpg".into()),
        }))
    }

    fn google_streetview_meta(
        &self,
        lat: f64,
        lon: f64,
        _api_key: &str,
    ) -> Result<Option<(String, f64, f64)>, TravelCraftError> {
        if self.with_google {
            Ok(Some(("fake-pano-123".into(), lat, lon)))
        } else {
            Ok(None)
        }
    }

    fn google_streetview_image(
        &self,
        _lat: f64,
        _lon: f64,
        _pano_id: Option<&str>,
        _heading: f64,
        _pitch: f64,
        _fov: f64,
        _api_key: &str,
    ) -> Result<Vec<u8>, TravelCraftError> {
        Ok(b"FAKE-GOOGLE-SV-JPEG".to_vec())
    }

    fn kartaview_nearby(
        &self,
        lat: f64,
        lon: f64,
    ) -> Result<Option<(String, f64, f64)>, TravelCraftError> {
        if self.with_kartaview {
            Ok(Some((
                "https://kartaview.org/fake/photo1.jpg".into(),
                lat,
                lon,
            )))
        } else {
            Ok(None)
        }
    }

    fn fetch_bytes(&self, url: &str) -> Result<(Vec<u8>, String), TravelCraftError> {
        self.fetch_calls.fetch_add(1, Ordering::Relaxed);
        Ok((format!("BYTES:{url}").into_bytes(), "image/jpeg".into()))
    }
}

#[test]
fn presets_are_seeded_and_include_versailles_and_machu_picchu() -> Result<(), TravelCraftError> {
    let engine = TravelCraftEngine::new_in_memory()?;
    let presets = engine.wander_list(WanderFilter::Presets, WanderSort::Name)?;
    assert!(presets.len() >= 60);
    assert!(presets.iter().any(|p| p.id == "t500-versailles-mirrors"));
    assert!(presets.iter().any(|p| p.id == "t500-machu-picchu"));
    assert!(presets.iter().any(|p| p.id == "t500-grossglockner"));
    assert!(presets.iter().any(|p| p.id == "t500-mt-fuji-crater"));
    assert!(presets.iter().any(|p| p.id == "t500-angkor-wat"));
    Ok(())
}

#[test]
fn arbitrary_address_jump_starring_and_ranking() -> Result<(), TravelCraftError> {
    let engine = TravelCraftEngine::new_in_memory()?;
    let transport = FakeWanderTransport::new(false, true);

    let place = engine.wander_jump_query_with("Hollabrunn Pfarrgasse 4", &transport)?;
    assert!(place.name.contains("Hollabrunn"));
    assert!((place.lat - 48.5622).abs() < 1e-4);
    assert_eq!(place.visit_count, 1);
    assert!(place.description.contains("Weinviertel"));

    // Star and rate 5/5
    let starred = engine.wander_star(&place.id, true)?;
    assert!(starred.starred);
    let rated = engine.wander_rate(&place.id, 5)?;
    assert_eq!(rated.rating, 5);

    // Invalid rating rejected
    assert!(engine.wander_rate(&place.id, 6).is_err());

    // Appears first in starred / rating sort
    let favs = engine.wander_list(WanderFilter::Starred, WanderSort::Rating)?;
    assert_eq!(favs.len(), 1);
    assert_eq!(favs[0].id, place.id);

    // Notes saved
    let noted = engine.wander_note(&place.id, "Quiet historic street")?;
    assert_eq!(noted.notes, "Quiet historic street");
    Ok(())
}

#[test]
fn hybrid_streetview_uses_google_when_key_set_else_kartaview_else_wikimedia(
) -> Result<(), TravelCraftError> {
    let engine = TravelCraftEngine::new_in_memory()?;
    let place = engine.wander_get("t500-machu-picchu")?;

    // 1. No key -> KartaView (cached on second call)
    let kv_transport = FakeWanderTransport::new(true, true);
    let frame1 = engine.wander_fetch_view_with(&place, 15.0, 0.0, 90.0, &kv_transport)?;
    assert_eq!(frame1.meta.source, "kartaview");
    assert_eq!(kv_transport.fetch_calls.load(Ordering::Relaxed), 1);

    let frame2 = engine.wander_fetch_view_with(&place, 15.0, 0.0, 90.0, &kv_transport)?;
    assert_eq!(frame2.meta.source, "kartaview");
    assert_eq!(kv_transport.fetch_calls.load(Ordering::Relaxed), 1); // served from media_cache

    // 2. No key & no KartaView -> Wikimedia fallback
    let wiki_transport = FakeWanderTransport::new(false, false);
    let frame3 = engine.wander_fetch_view_with(&place, 15.0, 0.0, 90.0, &wiki_transport)?;
    assert_eq!(frame3.meta.source, "wikimedia");

    // 3. Google key configured -> Google Street View
    engine.set_google_maps_api_key("test-key-not-logged")?;
    let frame4 = engine.wander_fetch_view_with(&place, 15.0, 0.0, 90.0, &kv_transport)?;
    assert_eq!(frame4.meta.source, "google-streetview");
    assert_eq!(frame4.meta.pano_id.as_deref(), Some("fake-pano-123"));
    assert_eq!(frame4.bytes, b"FAKE-GOOGLE-SV-JPEG");
    Ok(())
}

#[test]
fn random_destination_and_step_coords_work() -> Result<(), TravelCraftError> {
    let engine = TravelCraftEngine::new_in_memory()?;
    let a = engine.wander_random(Some(3))?;
    assert_eq!(a.visit_count, 1);

    let (lat2, lon2) = step_coords(48.2085, 16.3738, 0.0, 111.32);
    assert!((lat2 - 48.2095).abs() < 1e-4);
    assert!((lon2 - 16.3738).abs() < 1e-5);
    Ok(())
}

#[test]
fn google_geocoding_fallback_runs_only_when_free_geocoder_misses() -> Result<(), TravelCraftError> {
    let engine = TravelCraftEngine::new_in_memory()?;
    let transport = FakeWanderTransport::new(true, false);

    // Without key, unknown place fails
    assert!(engine
        .wander_jump_query_with("Krypta Vienna", &transport)
        .is_err());

    // With Google key set, falls back to Google Geocoding
    engine.set_google_maps_api_key("test-key")?;
    let hit = engine.wander_jump_query_with("Krypta Vienna", &transport)?;
    assert!(hit.name.contains("Imperial Crypt"));
    Ok(())
}
