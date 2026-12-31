// SPDX-License-Identifier: Elastic-2.0
//! Where a custom layout of the reader's folder is offered.

use std::sync::{Arc, Mutex};

use tessera_app::wiring::{preferences_model, tray_model};
use tessera_app_test_support::harness::*;
use tessera_control::{ReadRequest, Response, read_response};

use super::dispatch::FakeEvaluator;
use super::install_sidecar;

/// The tray, the page Layouts and the answer an agent gets name the same layouts.
#[test]
fn a_custom_layout_is_offered_in_the_tray_on_the_page_and_to_an_agent() {
    let dir = tempfile::tempdir().unwrap();
    let layouts = dir.path().join("layouts");
    std::fs::create_dir(&layouts).unwrap();
    std::fs::write(layouts.join("rows.js"), "function layout() {}").unwrap();
    let mut fx = fixture_in(dir, CONFIG, None);
    install_sidecar(
        &mut fx.session,
        Arc::new(FakeEvaluator {
            seen: Arc::new(Mutex::new(Vec::new())),
            problem: None,
        }),
        None,
    );

    assert_eq!(tray_model(&fx.session).custom_layouts, ["rows"]);
    let page: Vec<String> = preferences_model(&fx.session)
        .layouts
        .custom_layouts
        .into_iter()
        .map(|row| row.id)
        .collect();
    assert_eq!(page, ["rows"]);
    let Response::Json(answer) = read_response(&fx.session, &ReadRequest::ReadCapabilities) else {
        panic!("the capabilities are JSON");
    };
    assert_eq!(answer["custom_layouts"], serde_json::json!(["rows"]));
}
