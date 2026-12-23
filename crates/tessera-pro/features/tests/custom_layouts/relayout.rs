// SPDX-License-Identifier: Elastic-2.0
//! A relayout a tick without inventory owes, made visible by a custom layout.

use std::sync::Arc;

use tessera_app::wiring::Input;
use tessera_app_test_support::harness::*;
use tessera_backend::{BackendEvent, WindowId};
use tessera_protocol::request::{LayoutChange, LayoutOperation};

use super::install_sidecar;
use super::per_monitor::{self, WINDOW_ON_B, act, arranged, focus};

/// Answers every custom-layout evaluation at once, each window in a 100 px
/// square, and counts nothing: the session's own count of evaluations in
/// flight is what the tests read.
struct InstantEvaluator;

impl tessera_pro::custom_layout::LayoutEvaluator for InstantEvaluator {
    fn evaluate(
        &self,
        request: tessera_protocol::request::LayoutRequest,
        _deadline: std::time::Duration,
    ) -> Result<tessera_protocol::response::LayoutResponse, tessera_worker::CustomLayoutError> {
        let assignments = request
            .windows
            .iter()
            .map(|window| {
                (
                    window.id.clone(),
                    tessera_protocol::response::JsFrame {
                        x: 0.0,
                        y: 0.0,
                        width: 100.0,
                        height: 100.0,
                        is_main: None,
                        unconstrained_dimension: None,
                    },
                )
            })
            .collect();
        Ok(tessera_protocol::response::LayoutResponse {
            protocol_version: tessera_protocol::PROTOCOL_VERSION,
            assignments: Some(assignments),
            state: None,
            commands: Vec::new(),
            extends: None,
            error: None,
        })
    }
}

/// A custom layout makes a re-tile visible: each one starts an evaluation
/// (`pending_custom_layouts`), even when it would plan the same frames.
#[test]
fn a_tick_without_inventory_retiles_nothing_and_the_next_observed_tick_retiles_once() {
    let mut fx = fixture(CONFIG);
    install_sidecar(&mut fx.session, Arc::new(InstantEvaluator), None);
    fx.session
        .adopt_custom_layout(tessera_app::ActiveCustomLayout::new("square", "x"))
        .unwrap();
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);
    settle(&mut fx.session);

    // A window appears, but the inventory read fails: the state cannot hold
    // the window yet, so a re-tile now would only repeat the last one.
    *fx.shared.faults.fail_snapshot.lock().unwrap() = true;
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(4)));
    fx.session.handle(Input::Tick).result.unwrap();
    assert_eq!(fx.session.pending_custom_layouts(), 0);

    // The next tick with an inventory pays the relayout it owes.
    *fx.shared.faults.fail_snapshot.lock().unwrap() = false;
    *fx.shared.inventory.lock().unwrap() = Some(inventory_with_window_four());
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(fx.session.pending_custom_layouts() > 0);
    settle(&mut fx.session);

    // Once.
    fx.session.handle(Input::Tick).result.unwrap();
    assert_eq!(fx.session.pending_custom_layouts(), 0);
}

#[test]
fn layout_inputs_carry_the_output_coordinate_space() {
    let (fx, a, _) = scaled_fixture();

    let inputs_a =
        tessera_pro::custom_layout::layout_inputs(fx.session.state(), a).expect("layout inputs A");
    assert_eq!(inputs_a.windows.len(), 2);
    for w in &inputs_a.windows {
        let cs = w.coordinate_space.expect("coordinate_space populated");
        assert_eq!(cs.scale.numerator, 5);
        assert_eq!(cs.scale.denominator, 4);
    }
}

/// Two monitors with the script `x` on A and the focus on B, everything arranged. What the
/// script was asked so far is forgotten.
fn x_on_the_monitor_without_the_focus() -> (Fixture, per_monitor::Seen) {
    let (mut fx, seen, release) = per_monitor::session();
    drop(release);
    act(&mut fx, "select-custom-x");
    settle(&mut fx.session);
    focus(&mut fx, WINDOW_ON_B);
    settle(&mut fx.session);
    fx.take_feedback();
    fx.shared.take();
    seen.lock().unwrap().clear();
    (fx, seen)
}

/// Writes `source` into `x.js` and reloads, as `tessera layout watch` does.
fn edit(fx: &mut Fixture, source: &str) -> Vec<String> {
    let script = fx.config.parent().unwrap().join("layouts/x.js");
    std::fs::write(script, source).unwrap();
    fx.handle(Input::Reload).unwrap();
    let settled = settle(&mut fx.session);
    fx.take_feedback().into_iter().chain(settled).collect()
}

#[test]
fn an_edited_script_arranges_the_monitor_without_the_focus_once() {
    let (mut fx, seen) = x_on_the_monitor_without_the_focus();

    edit(&mut fx, "x2");

    assert_eq!(
        arranged(&seen),
        [("x2".to_owned(), vec!["1".to_owned(), "2".to_owned()])]
    );
}

#[test]
fn a_reload_without_an_edit_keeps_the_script_and_moves_no_window() {
    let (mut fx, seen) = x_on_the_monitor_without_the_focus();
    focus(&mut fx, 1);
    settle(&mut fx.session);
    fx.shared.take();
    seen.lock().unwrap().clear();

    edit(&mut fx, "x");

    let restarted = LayoutOperation::Change {
        change: LayoutChange::LayoutChange,
    };
    assert!(
        seen.lock()
            .unwrap()
            .iter()
            .all(|request| request.operation != restarted),
        "an unchanged script starts over"
    );
    assert_eq!(requested_frames(&fx.shared.take()), []);
}

#[test]
fn a_script_that_throws_after_an_edit_moves_no_window_and_says_so_once() {
    let (mut fx, seen) = x_on_the_monitor_without_the_focus();

    let notices = edit(&mut fx, "broken");

    assert!(
        seen.lock()
            .unwrap()
            .iter()
            .any(|request| request.source == "broken"),
        "the edit never ran"
    );
    let told = notices
        .iter()
        .filter(|notice| notice.contains("thrown by the edit"))
        .count();
    assert_eq!(told, 1, "{notices:?}");
    assert_eq!(requested_frames(&fx.shared.take()), []);
}
