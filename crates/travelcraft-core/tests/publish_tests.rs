#![allow(clippy::unwrap_used, clippy::expect_used)]

use serde_json::Value;
use std::cell::RefCell;
use travelcraft_core::fleet::HttpReply;
use travelcraft_core::publish::HubTransport;
use travelcraft_core::{TravelCraftEngine, TravelCraftError};

struct FakeHub {
    status: u16,
    body: &'static str,
    posts: RefCell<Vec<(String, Value)>>,
}

impl FakeHub {
    fn new(status: u16, body: &'static str) -> Self {
        Self {
            status,
            body,
            posts: RefCell::new(Vec::new()),
        }
    }
}

impl HubTransport for FakeHub {
    fn post_json(&self, url: &str, body: &Value) -> Result<HttpReply, TravelCraftError> {
        self.posts
            .borrow_mut()
            .push((url.to_string(), body.clone()));
        Ok(HttpReply {
            status: self.status,
            body: self.body.to_string(),
        })
    }
}

#[test]
fn unknown_sight_is_an_error() {
    let engine = TravelCraftEngine::new_in_memory().expect("engine");
    for about in ["zzz-nowhere", "", "  "] {
        let err = engine.find_sight(about).expect_err("no such sight");
        assert_eq!(err.kind(), TravelCraftError::NoSight.kind(), "{about:?}");
    }
}

#[test]
fn sights_are_found_by_hint_id_and_name() {
    let engine = TravelCraftEngine::new_in_memory().expect("engine");
    assert_eq!(
        engine.find_sight("stephansdom").expect("hint").id,
        "at_stephansdom"
    );
    assert_eq!(engine.find_sight("jp_nara").expect("id").id, "jp_nara");
    assert_eq!(
        engine.find_sight("Nihonbashi").expect("name").id,
        "jp_nihonbashi"
    );
}

#[test]
fn publish_posts_the_requested_sight() {
    let engine = TravelCraftEngine::new_in_memory().expect("engine");
    let hub = FakeHub::new(200, r#"{"url_path":"/r/42"}"#);
    let sight = engine.find_sight("stephansdom").expect("sight");
    let receipt = engine
        .publish_sight_with(&hub, "http://hub.test/", &sight)
        .expect("published");
    assert_eq!(receipt.url_path.as_deref(), Some("/r/42"));
    let posts = hub.posts.borrow();
    assert_eq!(posts.len(), 1);
    assert_eq!(posts[0].0, "http://hub.test/api/reports/publish");
    assert!(posts[0].1["title"]
        .as_str()
        .unwrap()
        .contains("Stephansdom"));
    assert!(posts[0].1["html"].as_str().unwrap().contains("Stephansdom"));
}

#[test]
fn hub_500_is_an_error() {
    let engine = TravelCraftEngine::new_in_memory().expect("engine");
    let hub = FakeHub::new(500, "boom");
    let sight = engine.find_sight("stephansdom").expect("sight");
    let err = engine
        .publish_sight_with(&hub, "http://hub.test", &sight)
        .expect_err("500");
    assert!(err.to_string().contains("500"), "{err}");
}

#[test]
fn a_200_that_is_not_a_hub_is_an_error() {
    let engine = TravelCraftEngine::new_in_memory().expect("engine");
    let hub = FakeHub::new(200, "<html>some other server</html>");
    let sight = engine.find_sight("stephansdom").expect("sight");
    let err = engine
        .publish_sight_with(&hub, "http://hub.test", &sight)
        .expect_err("not a hub");
    assert_eq!(err.kind(), "protocol");
}

#[test]
fn hub_url_must_be_http() {
    let engine = TravelCraftEngine::new_in_memory().expect("engine");
    let hub = FakeHub::new(200, "{}");
    let sight = engine.find_sight("stephansdom").expect("sight");
    let err = engine
        .publish_sight_with(&hub, "hub.test", &sight)
        .expect_err("no scheme");
    assert_eq!(err.kind(), "invalid");
    assert!(hub.posts.borrow().is_empty());
}
