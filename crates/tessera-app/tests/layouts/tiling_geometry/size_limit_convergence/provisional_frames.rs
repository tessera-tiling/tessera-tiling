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

/// The built-in frames of windows 2 and 4 on A, half as wide as the windows can be.
const TOO_NARROW: [(u64, i32); 2] = [(2, 500), (4, 750)];

/// Three windows on A, two of them with a minimum width that A cannot hold, and room on B.
fn too_wide_for_a() -> Fixture {
    let mut inventory = snapshot();
    inventory
        .windows
        .push(window(4, SCREEN_A, rect(500, 0, 500, 800)));
    let fx = fixture_with("layouts: [column, row]\n", Some(inventory));
    *fx.shared.apply_frames.lock().unwrap() = true;
    for (id, _) in TOO_NARROW {
        let window = WindowId::new(id);
        fx.shared.min_widths.lock().unwrap().insert(window, 500);
    }
    fx
}

/// The desk after `spiral` was picked for A, before its script answered.
fn computing() -> (Fixture, LayoutAnswers) {
    let mut fx = too_wide_for_a();
    let answers = LayoutAnswers::default();
    let layouts = FakeCustomLayouts::with_scripts(&[("spiral", "x")]).answered_by(&answers);
    fx.session.install_custom_layouts(Box::new(layouts));
    fx.handle(Input::Start).unwrap();
    fx.handle(Input::Command(Command::SelectArrangement(
        tessera_core::ArrangementMode::IndependentPerOutput,
    )))
    .unwrap();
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
        main_window: None,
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
    let mut fx = too_wide_for_a();
    declare(&fx, &[(2, 500), (4, 500)]);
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
fn a_native_refusal_does_not_probe_while_a_custom_layout_is_computing() {
    let mut fx = too_wide_for_a();
    let answers = LayoutAnswers::default();
    let layouts = FakeCustomLayouts::with_scripts(&[("spiral", "x")]).answered_by(&answers);
    fx.session.install_custom_layouts(Box::new(layouts));
    fx.handle(Input::Start).unwrap();
    fx.handle(Input::Command(Command::ReevaluateWindows))
        .unwrap();
    let initial = fx.shared.take();
    assert!(
        initial
            .iter()
            .any(|entry| entry.starts_with("geometry:2:") || entry.starts_with("geometry:4:")),
        "{initial:?}"
    );
    fx.handle(Input::Command(Command::SelectArrangement(
        tessera_core::ArrangementMode::IndependentPerOutput,
    )))
    .unwrap();
    fx.handle(Input::Tray(TrayAction::SelectCustomLayout("spiral".into())))
        .unwrap();
    assert!(fx.session.pending_custom_layouts() > 0);
    fx.shared.take();
    fx.handle(Input::Tick).unwrap();
    let sent = fx.shared.take();
    assert!(
        sent.iter()
            .all(|entry| !entry.starts_with("geometry:2:") && !entry.starts_with("geometry:4:")),
        "{sent:?}"
    );
}

/// Without Pro no script will answer: the built-in layout is in force, and its frames count.
#[test]
fn a_suspended_custom_layout_follows_the_normal_rule() {
    let (mut fx, _answers) = computing();
    fx.session.with_feature_access(free());
    assert!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .is_none(),
        "the setup"
    );
    assert!(
        fx.session
            .stored_custom_key(fx.session.state().command_output())
            .is_some(),
        "the setup"
    );
    declare(&fx, &[(2, 500), (4, 500)]);
    settle(&mut fx);
    assert_ne!(on_a(&fx), [1, 2, 4]);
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
    let b = output_id(&fx.session, "B");
    assert!(fx.session.custom_layout_of(Some(b)).is_none());
    settle(&mut fx);
    assert_eq!(on_a(&fx), [1, 2, 4]);
    // The same frames the windows refused as built-in ones.
    let frames = TOO_NARROW.map(|(id, x)| (id, rect(x, 0, 250, 800)));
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
    for (id, x) in TOO_NARROW {
        fx.push_event(BackendEvent::GeometryReconciled(GeometryOutcome::new(
            WindowId::new(id),
            rect(x, 0, 250, 800),
            rect(x, 0, 500, 800),
            GeometryStatus::Rejected,
        )));
        settle(&mut fx);
    }
    assert_eq!(on_a(&fx), [1, 2, 4], "{:?}", fx.take_feedback());
}
