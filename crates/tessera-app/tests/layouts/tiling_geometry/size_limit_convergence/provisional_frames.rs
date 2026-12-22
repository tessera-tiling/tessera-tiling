// SPDX-License-Identifier: GPL-3.0-or-later
//! Until the script of a custom layout has placed a monitor, the built-in frames there are
//! provisional: a window that refuses one stays on its monitor. The frames the script gives
//! follow the normal rule.

use tessera_app::{EvaluationOutcome, LayoutResult};
use tessera_app_test_support::{FakeCustomLayouts, LayoutAnswers};
use tessera_backend::{BackendEvent, GeometryOutcome, GeometryStatus};
use tessera_core::layout::Placement;
use tessera_ui::tray::TrayAction;

use super::*;

/// The built-in frames of the two stacked windows of A, half as high as the windows stay.
const STACK: [(u64, i32); 2] = [(2, 0), (4, 400)];

/// Three windows as high as monitor A, which never take a frame, and room on monitor B.
fn full_height_stack() -> Fixture {
    let mut inventory = snapshot();
    inventory
        .windows
        .push(window(4, SCREEN_A, rect(500, 0, 500, 800)));
    fixture_with("", Some(inventory))
}

/// The desk after `spiral` was picked for A, before its script answered.
fn computing() -> (Fixture, LayoutAnswers) {
    let mut fx = full_height_stack();
    let answers = LayoutAnswers::default();
    let layouts = FakeCustomLayouts::with_scripts(&[("spiral", "x")]).answered_by(&answers);
    fx.session.install_custom_layouts(Box::new(layouts));
    fx.handle(Input::Start).unwrap();
    fx.handle(Input::Tray(TrayAction::SelectCustomLayout("spiral".into())))
        .unwrap();
    assert!(fx.session.pending_custom_layouts() > 0);
    (fx, answers)
}

fn answer(fx: &Fixture, answers: &LayoutAnswers, result: LayoutResult) {
    let a = output_id(&fx.session, "A");
    answers.lock().unwrap().push((a, result));
}

fn frames_of(windows: &[(u64, Rect)]) -> LayoutResult {
    LayoutResult::Done(EvaluationOutcome {
        placements: windows
            .iter()
            .map(|&(id, frame)| Placement {
                window: WindowId::new(id),
                frame,
            })
            .collect(),
        state: None,
    })
}

fn on_a(fx: &Fixture) -> Vec<u64> {
    let a = output_id(&fx.session, "A");
    let state = fx.session.state();
    let mut windows: Vec<u64> = state
        .windows
        .values()
        .filter(|window| window.output() == a)
        .map(|window| window.id().raw())
        .collect();
    windows.sort_unstable();
    windows
}

#[test]
fn a_built_in_layout_moves_the_window_that_refuses_its_frame() {
    let mut fx = full_height_stack();
    fx.handle(Input::Start).unwrap();
    settle(&mut fx);
    assert_ne!(on_a(&fx), [1, 2, 4]);
}

#[test]
fn a_refused_built_in_frame_moves_no_window_while_the_script_computes() {
    let (mut fx, _answers) = computing();
    settle(&mut fx);
    assert!(fx.session.pending_custom_layouts() > 0);
    assert_eq!(on_a(&fx), [1, 2, 4], "{:?}", fx.take_feedback());
}

#[test]
fn a_script_that_fails_leaves_the_windows_on_their_monitor() {
    let (mut fx, answers) = computing();
    let feedback = "spiral failed".to_owned();
    answer(&fx, &answers, LayoutResult::Failed { feedback });
    settle(&mut fx);
    assert_eq!(on_a(&fx), [1, 2, 4], "{:?}", fx.take_feedback());
}

#[test]
fn the_normal_rule_applies_to_the_frames_of_the_script() {
    let (mut fx, answers) = computing();
    settle(&mut fx);
    assert_eq!(on_a(&fx), [1, 2, 4]);
    // The same frames the windows refused as built-in ones.
    let frames = STACK.map(|(id, y)| (id, rect(500, y, 500, 400)));
    answer(&fx, &answers, frames_of(&frames));
    settle(&mut fx);
    assert_ne!(on_a(&fx), [1, 2, 4], "{:?}", fx.take_feedback());
}

#[test]
fn a_late_refusal_of_a_built_in_frame_moves_no_window_after_the_answer() {
    let (mut fx, answers) = computing();
    let kept = rect(500, 0, 500, 800);
    answer(&fx, &answers, frames_of(&[(2, kept), (4, kept)]));
    fx.handle(Input::Tick).unwrap();
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::GeometryReconciled(GeometryOutcome::new(
            WindowId::new(2),
            rect(500, 0, 500, 400),
            kept,
            GeometryStatus::Rejected,
        )));
    settle(&mut fx);
    assert_eq!(on_a(&fx), [1, 2, 4], "{:?}", fx.take_feedback());
}
