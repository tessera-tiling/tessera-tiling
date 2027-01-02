// SPDX-License-Identifier: Elastic-2.0
//! Custom layouts driven through the session's commands, tray and licence.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::json;
use tessera_app::ActiveCustomLayout;
use tessera_app::wiring::Input;
use tessera_backend::{BackendEvent, ShortcutAction, WindowId};
use tessera_core::{ArrangementMode, Command, WorkspaceId};
use tessera_pro::custom_layout::LayoutEvaluator;
use tessera_protocol::PROTOCOL_VERSION;
use tessera_protocol::request::{LayoutChange, LayoutOperation, LayoutRequest};
use tessera_protocol::response::{JsFrame, LayoutErrorCode, LayoutProblem, LayoutResponse};
use tessera_worker::CustomLayoutError;

use super::install_sidecar;
use tessera_app_test_support::harness::*;

/// Records every request and answers like a layout that exposes `command1`.
pub(super) struct FakeEvaluator {
    pub(super) seen: Arc<Mutex<Vec<LayoutOperation>>>,
    pub(super) problem: Option<LayoutProblem>,
}

#[test]
fn custom_layout_diagnostics_follow_the_frames_sent_to_the_backend() {
    use tessera_core::conciliation::DivergenceKind;
    let mut fx = fixture("float-small-windows: false\n");
    // Each window leaves the frame of the layout again, so its divergence stays reported.
    fx.every_window_goes_back();
    install_sidecar(
        &mut fx.session,
        Arc::new(FakeEvaluator {
            seen: Arc::new(Mutex::new(Vec::new())),
            problem: None,
        }),
        None,
    );
    fx.session
        .adopt_custom_layout(ActiveCustomLayout::new("spiral", "x"))
        .unwrap();
    fx.session
        .handle(Input::Action("command1".into()))
        .result
        .unwrap();
    settle(&mut fx.session);
    let mut inventory = snapshot();
    for window in &mut inventory.windows {
        if window.output != Some(SCREEN_A) {
            continue;
        }
        window.frame = rect(if window.window.raw() == 2 { 10 } else { 0 }, 0, 100, 100);
        window.client = window.frame;
    }
    *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(
        fx.shared
            .take()
            .iter()
            .any(|request| request == "geometry:1:0,0,300x450")
    );
    // The independent limit probe must land before a later displacement can diverge.
    inventory.windows[0].frame = rect(0, 0, 300, 450);
    inventory.windows[0].client = inventory.windows[0].frame;
    *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
    fx.session.handle(Input::Tick).result.unwrap();
    inventory.windows[0].frame = rect(0, 0, 100, 100);
    inventory.windows[0].client = inventory.windows[0].frame;
    *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(
        fx.session.divergences().is_empty(),
        "{:?}",
        fx.session.divergences()
    );

    inventory.windows[0].frame = rect(50, 0, 100, 100);
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.session.handle(Input::Tick).result.unwrap();
    assert!(fx.session.divergences().iter().any(|d| d.window == WindowId::new(1) && matches!(d.kind, DivergenceKind::FrameMismatch { requested, .. } if requested == rect(0, 0, 100, 100))), "{:?}", fx.session.divergences());
}

impl LayoutEvaluator for FakeEvaluator {
    fn evaluate(
        &self,
        request: LayoutRequest,
        _deadline: Duration,
    ) -> Result<LayoutResponse, CustomLayoutError> {
        self.seen.lock().unwrap().push(request.operation.clone());
        let assignments = request
            .windows
            .iter()
            .enumerate()
            .map(|(index, window)| {
                (
                    window.id.clone(),
                    JsFrame {
                        x: 10.0 * index as f64,
                        y: 0.0,
                        width: 100.0,
                        height: 100.0,
                        is_main: None,
                        unconstrained_dimension: None,
                    },
                )
            })
            .collect();
        Ok(LayoutResponse {
            protocol_version: PROTOCOL_VERSION,
            assignments: Some(assignments),
            state: Some(json!({ "rotated": true })),
            commands: vec!["command1".into()],
            extends: None,
            error: self.problem.clone(),
        })
    }
}

#[test]
fn discovered_custom_layout_is_listed_selected_and_evaluated() {
    // `layouts/` sits beside the configuration file.
    let dir = tempfile::tempdir().unwrap();
    let layouts = dir.path().join("layouts");
    std::fs::create_dir(&layouts).unwrap();
    std::fs::write(layouts.join("spiral.js"), "function layout() {}").unwrap();
    std::fs::write(layouts.join("notes.txt"), "ignored").unwrap();

    let mut fx = fixture_in(dir, CONFIG, None);
    let seen = Arc::new(Mutex::new(Vec::new()));
    install_sidecar(
        &mut fx.session,
        Arc::new(FakeEvaluator {
            seen: Arc::clone(&seen),
            problem: None,
        }),
        None,
    );
    assert_eq!(fx.session.available_custom_layouts(), vec!["spiral"]);
    fx.session
        .handle(Input::Action("select-custom-spiral".into()))
        .result
        .unwrap();
    assert_eq!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .map(|layout| layout.key.as_str()),
        Some("spiral")
    );

    fx.session
        .handle(Input::Action("command1".into()))
        .result
        .unwrap();
    settle(&mut fx.session);
    let expected = LayoutOperation::Command {
        command: "command1".into(),
        focused_window: Some("1".into()),
    };
    assert!(
        seen.lock().unwrap().contains(&expected),
        "the selected layout receives command1"
    );
    let log = fx.shared.take();
    assert!(log.iter().any(|entry| entry == "geometry:1:0,0,100x100"));
}

#[test]
fn custom_layout_commands_without_an_active_custom_layout_are_ignored() {
    let mut fx = fixture(CONFIG);
    fx.session
        .handle(Input::Action("command1".into()))
        .result
        .unwrap();
    assert!(fx.shared.take().is_empty());
    assert!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .is_none()
    );
}

#[test]
fn custom_layout_commands_reach_the_active_custom_layout() {
    let mut fx = fixture(CONFIG);
    let seen = Arc::new(Mutex::new(Vec::new()));
    install_sidecar(
        &mut fx.session,
        Arc::new(FakeEvaluator {
            seen: Arc::clone(&seen),
            problem: None,
        }),
        None,
    );
    fx.session
        .adopt_custom_layout(ActiveCustomLayout::new("spiral", "function layout() {}"))
        .unwrap();

    fx.session
        .handle(Input::Action("command1".into()))
        .result
        .unwrap();
    settle(&mut fx.session);

    assert_eq!(
        seen.lock().unwrap().first(),
        Some(&LayoutOperation::Command {
            command: "command1".into(),
            focused_window: Some("1".into()),
        })
    );
    assert_eq!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .and_then(|layout| layout.state.clone()),
        Some(json!({ "rotated": true }))
    );
    let log = fx.shared.take();
    assert!(log.iter().any(|entry| entry == "geometry:1:0,0,100x100"));
    assert!(log.iter().any(|entry| entry == "geometry:2:10,0,100x100"));

    // Selecting a native layout hands the arrangement back to the tiler.
    fx.session
        .handle(Input::Action("cycle-layout".into()))
        .result
        .unwrap();
    assert!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .is_none()
    );
}

#[test]
fn main_pane_commands_reach_the_active_custom_layout() {
    let mut fx = fixture(CONFIG);
    let seen = Arc::new(Mutex::new(Vec::new()));
    install_sidecar(
        &mut fx.session,
        Arc::new(FakeEvaluator {
            seen: Arc::clone(&seen),
            problem: None,
        }),
        None,
    );
    fx.session
        .adopt_custom_layout(ActiveCustomLayout::new("spiral", "function layout() {}"))
        .unwrap();
    fx.shared.take();

    fx.session
        .handle(Input::Action("expand-main".into()))
        .result
        .unwrap();
    settle(&mut fx.session);

    let operations = seen.lock().unwrap().clone();
    assert!(
        operations.iter().any(|operation| matches!(
            operation,
            LayoutOperation::Command { command, focused_window }
                if command == "expandMain" && focused_window.as_deref() == Some("1")
        )),
        "the resize reached the layout owner: {operations:?}"
    );
    assert_eq!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .and_then(|layout| layout.state.clone()),
        Some(json!({ "rotated": true })),
        "the state returned by the layout command is kept"
    );
    let log = fx.shared.take();
    assert!(
        log.iter().any(|entry| entry == "geometry:1:0,0,100x100"),
        "the geometry returned after the command is applied: {log:?}"
    );
}

#[test]
fn main_pane_commands_keep_native_resizing_without_a_custom_layout() {
    let mut fx = fixture(CONFIG);
    let seen = Arc::new(Mutex::new(Vec::new()));
    install_sidecar(
        &mut fx.session,
        Arc::new(FakeEvaluator {
            seen: Arc::clone(&seen),
            problem: None,
        }),
        None,
    );

    fx.session
        .handle(Input::Action("expand-main".into()))
        .result
        .unwrap();

    assert!(
        seen.lock().unwrap().is_empty(),
        "native layouts never reach the layout worker"
    );
    assert!(
        (fx.session.state().effective(None).options.main_pane_ratio - 0.55).abs() < 1e-9,
        "the native ratio still grows by the resize step"
    );
}

#[test]
fn layout_changes_reach_the_evaluator_before_the_next_geometry_evaluation() {
    // One output holds every window, so a single evaluation talks to the
    // evaluator and the request order is deterministic.
    let mut inventory = snapshot();
    inventory.windows[2] = window(3, SCREEN_A, rect(0, 0, 1000, 800));
    inventory.outputs.retain(|output| output.output == SCREEN_A);
    let mut fx = fixture_with(CONFIG, Some(inventory));
    let seen = Arc::new(Mutex::new(Vec::new()));
    install_sidecar(
        &mut fx.session,
        Arc::new(FakeEvaluator {
            seen: Arc::clone(&seen),
            problem: None,
        }),
        None,
    );
    fx.session
        .adopt_custom_layout(ActiveCustomLayout::new("spiral", "function layout() {}"))
        .unwrap();
    fx.shared.take();

    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(2)));
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDisappeared(WindowId::new(3)));
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WorkspaceChanged(WorkspaceId::new(0)));
    settle(&mut fx.session);

    let seen = seen.lock().unwrap().clone();
    let change = |change| LayoutOperation::Change { change };
    let expected = [
        change(LayoutChange::LayoutChange),
        change(LayoutChange::Add {
            window_id: Some("2".into()),
        }),
        change(LayoutChange::Remove {
            window_id: Some("3".into()),
        }),
        change(LayoutChange::SpaceChange),
    ];
    assert_eq!(seen[..expected.len()], expected);
    // The geometry is only asked for after the layout heard about the changes.
    assert_eq!(seen[expected.len()], LayoutOperation::Describe);
    assert!(seen.contains(&LayoutOperation::Evaluate));
    assert_eq!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .and_then(|layout| layout.state.clone()),
        Some(json!({ "rotated": true }))
    );
    assert!(
        fx.shared
            .take()
            .iter()
            .any(|entry| entry == "geometry:1:0,0,100x100")
    );
}

#[test]
fn layout_changes_are_not_queued_without_an_active_custom_layout() {
    let mut fx = fixture(CONFIG);
    let seen = Arc::new(Mutex::new(Vec::new()));
    install_sidecar(
        &mut fx.session,
        Arc::new(FakeEvaluator {
            seen: Arc::clone(&seen),
            problem: None,
        }),
        None,
    );
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(2)));
    fx.session.handle(Input::Tick).result.unwrap();

    // A custom layout activated later does not replay stale native events.
    fx.session
        .adopt_custom_layout(ActiveCustomLayout::new("spiral", "x"))
        .unwrap();
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(2)));
    settle(&mut fx.session);
    let changes = seen
        .lock()
        .unwrap()
        .iter()
        .filter(|op| matches!(op, LayoutOperation::Change { .. }))
        .count();
    assert_eq!(changes, 2, "activation + the one appearance after it");
}

#[test]
fn discovered_js_layouts_are_listed_selected_and_evaluated_in_production_path() {
    let dir = tempfile::tempdir().unwrap();
    let layouts = dir.path().join("layouts");
    std::fs::create_dir_all(layouts.join("nested.js")).unwrap();
    std::fs::write(layouts.join("spiral.js"), "function layout() {}").unwrap();
    std::fs::write(layouts.join("notes.txt"), "not a layout").unwrap();
    let mut fx = fixture_in(dir, CONFIG, None);
    let seen = Arc::new(Mutex::new(Vec::new()));
    install_sidecar(
        &mut fx.session,
        Arc::new(FakeEvaluator {
            seen: Arc::clone(&seen),
            problem: None,
        }),
        None,
    );
    // Discovery ran when the engine arrived: only top-level `.js` files are offered.
    assert_eq!(fx.session.available_custom_layouts(), vec!["spiral"]);
    assert!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .is_none()
    );
    assert!(fx.session.drain_feedback().is_empty());
    fx.shared.take();

    fx.session
        .handle(Input::Action("select-custom-spiral".into()))
        .result
        .unwrap();
    settle(&mut fx.session);

    let active = fx
        .session
        .custom_layout_of(fx.session.state().command_output())
        .expect("custom layout is active");
    assert_eq!(active.key, "spiral");
    assert_eq!(active.source, "function layout() {}");
    let log = fx.shared.take();
    assert!(log.iter().any(|entry| entry == "geometry:1:0,0,100x100"));
    assert!(log.iter().any(|entry| entry == "geometry:2:10,0,100x100"));

    // `command1` now operates on the selected custom layout.
    seen.lock().unwrap().clear();
    fx.session
        .handle(Input::Action("command1".into()))
        .result
        .unwrap();
    settle(&mut fx.session);
    assert!(matches!(
        seen.lock().unwrap().first(),
        Some(LayoutOperation::Command { command, .. }) if command == "command1"
    ));

    // A key that was not discovered is refused and changes nothing.
    assert!(
        fx.session
            .handle(Input::Action("select-custom-missing".into()))
            .result
            .is_err()
    );
    assert_eq!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .map(|layout| layout.key.as_str()),
        Some("spiral")
    );
}

#[test]
fn select_custom_action_activates_discovered_layout_through_production_dispatch() {
    let dir = tempfile::tempdir().unwrap();
    let layouts = dir.path().join("layouts");
    std::fs::create_dir_all(&layouts).unwrap();
    std::fs::write(layouts.join("spiral.js"), "function layout() {}").unwrap();
    let mut fx = fixture_in(dir, CONFIG, None);
    let seen = Arc::new(Mutex::new(Vec::new()));
    install_sidecar(
        &mut fx.session,
        Arc::new(FakeEvaluator {
            seen: Arc::clone(&seen),
            problem: None,
        }),
        None,
    );
    assert_eq!(fx.session.available_custom_layouts(), vec!["spiral"]);
    assert!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .is_none()
    );
    fx.shared.take();

    // The user picks the layout by its action id, the same path D-Bus and
    // keyboard shortcuts take.
    fx.session
        .handle(Input::Action(format!(
            "{}spiral",
            tessera_core::actions::CUSTOM_LAYOUT_ACTION_PREFIX
        )))
        .result
        .expect("discovered custom layout is selectable by action id");
    settle(&mut fx.session);

    let active = fx
        .session
        .custom_layout_of(fx.session.state().command_output())
        .expect("custom layout is active");
    assert_eq!(active.key, "spiral");
    let log = fx.shared.take();
    assert!(log.iter().any(|entry| entry == "geometry:1:0,0,100x100"));
    assert!(log.iter().any(|entry| entry == "geometry:2:10,0,100x100"));

    // A key that was not discovered is a typed refusal and changes nothing.
    assert!(
        fx.session
            .handle(Input::Action(format!(
                "{}missing",
                tessera_core::actions::CUSTOM_LAYOUT_ACTION_PREFIX
            )))
            .result
            .is_err()
    );
    assert_eq!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .map(|layout| layout.key.as_str()),
        Some("spiral")
    );

    // A native layout command reclaims the arrangement from the custom one.
    fx.session
        .handle(Input::Action("select-tall-layout".into()))
        .result
        .unwrap();
    assert!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .is_none()
    );
}

#[test]
fn a_missing_layouts_directory_is_normal_and_not_reported() {
    let mut fx = fixture(CONFIG);
    assert!(fx.session.available_custom_layouts().is_empty());
    assert!(fx.session.drain_feedback().is_empty());
}

#[test]
fn custom_layout_failures_surface_as_localized_feedback_without_native_fallback() {
    let mut fx = fixture(CONFIG);
    install_sidecar(
        &mut fx.session,
        Arc::new(FakeEvaluator {
            seen: Arc::default(),
            problem: Some(LayoutProblem::new(LayoutErrorCode::JsException, "boom")),
        }),
        None,
    );
    fx.session
        .adopt_custom_layout(ActiveCustomLayout::new("spiral", "x"))
        .unwrap();

    fx.handle(Input::Action("command1".into())).unwrap();
    let settled = settle(&mut fx.session);
    fx.feedback.extend(settled);

    assert!(fx.shared.take().is_empty(), "no geometry on failure");
    let feedback = fx.take_feedback();
    assert_eq!(feedback.len(), 1, "{feedback:?}");
    assert!(feedback[0].contains("boom"), "{feedback:?}");
}

/// Longest a held command waits for its release before it answers on its own:
/// a liveness backstop for a command path that blocks on the sidecar, never a
/// bound a healthy run measures (every test releases the gate first).
pub(super) const GATE_BACKSTOP: Duration = Duration::from_secs(30);

/// Holds the answer to every `Command` of `inner` until the test releases it,
/// like a sidecar that is slow on its own terms: the test decides when it
/// answers, so nothing sleeps and no wall-clock duration is compared.
struct CommandGate<E> {
    inner: E,
    release: Mutex<std::sync::mpsc::Receiver<()>>,
}

impl<E: LayoutEvaluator> LayoutEvaluator for CommandGate<E> {
    fn evaluate(
        &self,
        request: LayoutRequest,
        deadline: Duration,
    ) -> Result<LayoutResponse, CustomLayoutError> {
        if matches!(request.operation, LayoutOperation::Command { .. }) {
            let _ = self.release.lock().unwrap().recv_timeout(GATE_BACKSTOP);
        }
        self.inner.evaluate(request, deadline)
    }
}

/// `inner` behind a [`CommandGate`]. Dropping the returned sender releases the
/// held command (and every later one).
pub(super) fn hold_commands(
    inner: impl LayoutEvaluator,
) -> (std::sync::mpsc::Sender<()>, Arc<dyn LayoutEvaluator>) {
    let (release_tx, release_rx) = std::sync::mpsc::channel();
    let gate = CommandGate {
        inner,
        release: Mutex::new(release_rx),
    };
    (release_tx, Arc::new(gate))
}

#[test]
fn a_slow_custom_layout_does_not_block_the_command_path() {
    let (release, sidecar) = hold_commands(FakeEvaluator {
        seen: Arc::default(),
        problem: None,
    });
    let mut fx = fixture(CONFIG);
    install_sidecar(&mut fx.session, sidecar, None);
    fx.session
        .adopt_custom_layout(ActiveCustomLayout::new("spiral", "x"))
        .unwrap();
    fx.shared.take();

    // The sidecar holds its answer until released, so the command path can
    // only return with the job pending and no geometry applied.
    fx.session
        .handle(Input::Action("command1".into()))
        .result
        .unwrap();

    assert!(
        fx.shared.take().is_empty(),
        "geometry must wait for the sidecar"
    );
    assert_eq!(fx.session.pending_custom_layouts(), 1);
    drop(release);

    // The answer is applied by the tick once the sidecar finished.
    settle(&mut fx.session);
    let log = fx.shared.take();
    assert!(log.iter().any(|entry| entry == "geometry:1:0,0,100x100"));
    assert!(log.iter().any(|entry| entry == "geometry:2:10,0,100x100"));
    assert_eq!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .and_then(|layout| layout.state.clone()),
        Some(json!({ "rotated": true }))
    );
}

#[test]
fn a_custom_layout_replaced_while_the_sidecar_answers_is_not_applied() {
    let (release, sidecar) = hold_commands(FakeEvaluator {
        seen: Arc::default(),
        problem: None,
    });
    // The wake fires once the evaluation thread has published its answer.
    let (finished, finished_rx) = std::sync::mpsc::channel();
    let mut fx = fixture(CONFIG);
    install_sidecar(
        &mut fx.session,
        sidecar,
        Some(Arc::new(move || {
            let _ = finished.send(());
        })),
    );
    fx.session
        .adopt_custom_layout(ActiveCustomLayout::new("spiral", "x"))
        .unwrap();
    fx.session
        .handle(Input::Action("command1".into()))
        .result
        .unwrap();
    assert_eq!(fx.session.pending_custom_layouts(), 1);

    // A native layout takes the arrangement back before the answer arrives.
    fx.session
        .handle(Input::Action("cycle-layout".into()))
        .result
        .unwrap();
    fx.shared.take();

    // Release the sidecar and wait until its thread has published the answer.
    drop(release);
    finished_rx
        .recv_timeout(GATE_BACKSTOP)
        .expect("the sidecar answered");
    settle(&mut fx.session);

    assert!(
        !fx.shared
            .take()
            .iter()
            .any(|entry| entry == "geometry:2:10,0,100x100"),
        "a stale custom placement reached the backend"
    );
}

#[test]
fn a_failed_worker_surfaces_as_localized_feedback_through_the_async_path() {
    let mut fx = fixture(CONFIG);
    install_sidecar(
        &mut fx.session,
        Arc::new(tessera_pro::custom_layout::UnavailableEvaluator(
            "no sidecar".into(),
        )),
        None,
    );
    fx.session
        .adopt_custom_layout(ActiveCustomLayout::new("spiral", "x"))
        .unwrap();
    fx.shared.take();

    fx.handle(Input::Action("command1".into())).unwrap();
    let settled = settle(&mut fx.session);
    fx.feedback.extend(settled);

    assert!(fx.shared.take().is_empty(), "no native fallback on failure");
    let feedback = fx.take_feedback();
    assert_eq!(feedback.len(), 1, "{feedback:?}");
    assert!(feedback[0].contains("no sidecar"), "{feedback:?}");
}

/// A layout whose state is the list of hooks it heard, in order.
struct StateLogEvaluator {
    inner: FakeEvaluator,
}

impl LayoutEvaluator for StateLogEvaluator {
    fn evaluate(
        &self,
        request: LayoutRequest,
        deadline: Duration,
    ) -> Result<LayoutResponse, CustomLayoutError> {
        let heard = match &request.operation {
            LayoutOperation::Command { command, .. } => Some(command.clone()),
            LayoutOperation::Change { change } => Some(format!("{change:?}")),
            _ => None,
        };
        let mut state = match &request.state {
            Some(serde_json::Value::Array(entries)) => entries.clone(),
            _ => Vec::new(),
        };
        let mut response = self.inner.evaluate(request, deadline)?;
        if let Some(heard) = heard {
            state.push(json!(heard));
        }
        response.state = Some(serde_json::Value::Array(state));
        Ok(response)
    }
}

#[test]
fn changes_queued_while_no_output_has_windows_stay_bounded() {
    let mut inventory = snapshot();
    let windows = std::mem::take(&mut inventory.windows);
    let mut fx = fixture_with(CONFIG, Some(inventory.clone()));
    let seen = Arc::new(Mutex::new(Vec::new()));
    install_sidecar(
        &mut fx.session,
        Arc::new(FakeEvaluator {
            seen: Arc::clone(&seen),
            problem: None,
        }),
        None,
    );
    fx.session
        .adopt_custom_layout(ActiveCustomLayout::new("spiral", "x"))
        .unwrap();

    // Nothing drains the queue while every output is empty.
    for _ in 0..500 {
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::WorkspaceChanged(WorkspaceId::new(0)));
        fx.session.handle(Input::Tick).result.unwrap();
    }
    assert!(seen.lock().unwrap().is_empty());

    // A window appears: the layout hears a bounded backlog, led by a resync.
    inventory.windows = windows;
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(1)));
    settle(&mut fx.session);

    let changes: Vec<LayoutChange> = seen
        .lock()
        .unwrap()
        .iter()
        .filter_map(|operation| match operation {
            LayoutOperation::Change { change } => Some(change.clone()),
            _ => None,
        })
        .collect();
    assert!(changes.len() <= 64, "{} changes delivered", changes.len());
    assert_eq!(changes.first(), Some(&LayoutChange::LayoutChange));
    assert_eq!(
        changes.last(),
        Some(&LayoutChange::Add {
            window_id: Some("1".into())
        })
    );
}

#[test]
fn a_second_retile_reuses_the_extension_the_first_describe_reported() {
    let mut inventory = snapshot();
    inventory.windows[2].output = Some(SCREEN_A);
    // The fake applies the frames it answers (a window left at a stale frame
    // of the same origin would be given up on and taught as a floor), and
    // the 100 px frames it applies stay tiled.
    let mut fx = fixture_with(
        "layouts:\n  - tall\n  - wide\nfloat-small-windows: false\n",
        Some(inventory),
    );
    let seen = Arc::new(Mutex::new(Vec::new()));
    install_sidecar(
        &mut fx.session,
        Arc::new(FakeEvaluator {
            seen: Arc::clone(&seen),
            problem: None,
        }),
        None,
    );
    fx.session
        .adopt_custom_layout(ActiveCustomLayout::new("spiral", "x"))
        .unwrap();
    let describes = || {
        seen.lock()
            .unwrap()
            .iter()
            .filter(|operation| **operation == LayoutOperation::Describe)
            .count()
    };

    fx.session
        .handle(Input::Action("command1".into()))
        .result
        .unwrap();
    settle(&mut fx.session);
    assert_eq!(describes(), 1);

    // `extends` depends only on the source: the next retile asks for the
    // geometry alone.
    fx.session
        .handle(Input::Action("command1".into()))
        .result
        .unwrap();
    settle(&mut fx.session);
    assert_eq!(describes(), 1, "{:?}", seen.lock().unwrap());
    assert_eq!(
        seen.lock()
            .unwrap()
            .iter()
            .filter(|operation| **operation == LayoutOperation::Evaluate)
            .count(),
        2
    );

    // A new source is described again.
    fx.session
        .adopt_custom_layout(ActiveCustomLayout::new("spiral", "y"))
        .unwrap();
    fx.session
        .handle(Input::Action("command1".into()))
        .result
        .unwrap();
    settle(&mut fx.session);
    assert_eq!(describes(), 2);
}

#[test]
fn a_second_output_never_overwrites_the_state_a_slow_first_job_produces() {
    let (release, sidecar) = hold_commands(StateLogEvaluator {
        inner: FakeEvaluator {
            seen: Arc::default(),
            problem: None,
        },
    });
    let mut fx = fixture(CONFIG);
    install_sidecar(&mut fx.session, sidecar, None);
    fx.session
        .adopt_custom_layout(ActiveCustomLayout::new("spiral", "x"))
        .unwrap();
    settle(&mut fx.session);

    // The sidecar holds the command on output A (window 1 is focused) while
    // the tick sees a window appear on output B; only then is it released.
    fx.session
        .handle(Input::Action("command1".into()))
        .result
        .unwrap();
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(3)));
    fx.session.handle(Input::Tick).result.unwrap();
    drop(release);
    settle(&mut fx.session);

    let state = fx
        .session
        .custom_layout_of(fx.session.state().command_output())
        .and_then(|layout| layout.state.clone())
        .expect("the layout keeps a state");
    let heard: Vec<String> = serde_json::from_value(state).unwrap();
    assert!(
        heard.iter().any(|entry| entry == "command1"),
        "the command was lost: {heard:?}"
    );
    assert!(
        heard.iter().any(|entry| entry.starts_with("Add")),
        "the window addition was lost: {heard:?}"
    );
}

#[test]
fn a_job_finishing_after_its_output_was_unplugged_does_not_fail_the_tick() {
    let mut fx = fixture(CONFIG);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (release, sidecar) = hold_commands(FakeEvaluator {
        seen: Arc::clone(&seen),
        problem: None,
    });
    install_sidecar(&mut fx.session, sidecar, None);
    fx.session
        .adopt_custom_layout(ActiveCustomLayout::new("spiral", "x"))
        .unwrap();
    settle(&mut fx.session);

    // A slow command runs on output A (window 1 is focused); a window change
    // on B defers B's retile behind it.
    fx.session
        .handle(Input::Action("command1".into()))
        .result
        .unwrap();
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(3)));
    fx.session.handle(Input::Tick).result.unwrap();
    assert_eq!(fx.session.pending_custom_layouts(), 1);

    // A is unplugged while its job is still in flight: its windows move to B.
    let mut after = snapshot();
    after.outputs.retain(|output| output.output != SCREEN_A);
    for info in &mut after.windows {
        info.output = Some(SCREEN_B);
    }
    *fx.shared.inventory.lock().unwrap() = Some(after);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);
    fx.shared.take();

    // The answer for the vanished output is dropped without failing a tick,
    // and the work queued behind it still reaches the surviving output (the
    // fake's frames lie outside B's screen, so only the evaluation is checked).
    let evaluations = || {
        seen.lock()
            .unwrap()
            .iter()
            .filter(|operation| **operation == LayoutOperation::Evaluate)
            .count()
    };
    let before = evaluations();
    // The unplug is seen while the sidecar still holds A's command.
    fx.session.handle(Input::Tick).result.unwrap();
    drop(release);
    settle(&mut fx.session);
    assert_eq!(fx.session.pending_custom_layouts(), 0);
    assert!(evaluations() > before, "{:?}", seen.lock().unwrap());
}

#[test]
fn tray_offers_and_activates_discovered_custom_layouts() {
    let dir = tempfile::tempdir().unwrap();
    let layouts = dir.path().join("layouts");
    std::fs::create_dir_all(&layouts).unwrap();
    std::fs::write(layouts.join("spiral.js"), "function layout() {}").unwrap();
    let mut fx = fixture_in(dir, CONFIG, None);
    install_sidecar(
        &mut fx.session,
        Arc::new(FakeEvaluator {
            seen: Arc::new(Mutex::new(Vec::new())),
            problem: None,
        }),
        None,
    );

    let model = tessera_app::wiring::tray_model(&fx.session);
    assert_eq!(model.custom_layouts, vec!["spiral"]);
    assert_eq!(model.active_custom_layout, None);

    fx.session
        .handle(tessera_app::wiring::Input::Tray(
            tessera_ui::tray::TrayAction::SelectCustomLayout("spiral".into()),
        ))
        .result
        .expect("the tray activates a discovered custom layout");
    settle(&mut fx.session);
    let model = tessera_app::wiring::tray_model(&fx.session);
    assert_eq!(model.active_custom_layout.as_deref(), Some("spiral"));

    assert!(
        fx.session
            .handle(tessera_app::wiring::Input::Tray(
                tessera_ui::tray::TrayAction::SelectCustomLayout("missing".into()),
            ))
            .result
            .is_err()
    );
}

/// Two outputs, one layout each, the focus on a window of output A and the
/// pointer at `pointer`; presses the cycle-layout shortcut once.
fn cycle_with_pointer(
    focus_follows_mouse: bool,
    pointer: Option<tessera_core::geometry::Point>,
) -> (
    tessera_core::layout::LayoutId,
    tessera_core::layout::LayoutId,
) {
    let mut fx = fixture(CONFIG);
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    ))
    .map(drop)
    .unwrap();
    if focus_follows_mouse {
        fx.handle(tessera_app::wiring::Input::Command(
            Command::ToggleFocusFollowsMouse,
        ))
        .map(drop)
        .unwrap();
    }
    *fx.shared.pointer.lock().unwrap() = pointer;
    let a = output_id(&fx.session, "A");
    let b = output_id(&fx.session, "B");
    assert_eq!(fx.session.state().focused_output(), Some(a));

    fx.push_event(BackendEvent::ShortcutTriggered(
        ShortcutAction::CycleLayoutForward,
    ));
    fx.session.handle(Input::Tick).result.unwrap();
    (
        fx.session.state().layouts()[&fx.session.state().layout_slot(Some(a))].layout(),
        fx.session.state().layouts()[&fx.session.state().layout_slot(Some(b))].layout(),
    )
}

#[test]
fn cycle_layout_acts_on_the_output_under_the_pointer_when_focus_follows_the_mouse() {
    use tessera_core::geometry::Point;
    use tessera_core::layout::LayoutId;

    let (a, b) = cycle_with_pointer(true, Some(Point::new(1500, 300)));
    assert_eq!((a, b), (LayoutId::Tall, LayoutId::Wide));
}

#[test]
fn cycle_layout_acts_on_the_focused_output_when_focus_does_not_follow_the_mouse() {
    use tessera_core::geometry::Point;
    use tessera_core::layout::LayoutId;

    let (a, b) = cycle_with_pointer(false, Some(Point::new(1500, 300)));
    assert_eq!((a, b), (LayoutId::Wide, LayoutId::Tall));
}

#[test]
fn cycle_layout_acts_on_the_focused_output_when_the_pointer_is_unknown() {
    use tessera_core::layout::LayoutId;

    let (a, b) = cycle_with_pointer(true, None);
    assert_eq!((a, b), (LayoutId::Wide, LayoutId::Tall));
}

#[test]
fn an_action_id_selects_the_layout_on_the_output_under_the_pointer() {
    use tessera_core::geometry::Point;
    use tessera_core::layout::LayoutId;

    let mut fx = fixture(CONFIG);
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    ))
    .map(drop)
    .unwrap();
    fx.handle(tessera_app::wiring::Input::Command(
        Command::ToggleFocusFollowsMouse,
    ))
    .map(drop)
    .unwrap();
    *fx.shared.pointer.lock().unwrap() = Some(Point::new(1500, 300));
    let a = output_id(&fx.session, "A");
    let b = output_id(&fx.session, "B");
    assert_eq!(fx.session.state().focused_output(), Some(a));

    fx.session
        .handle(Input::Action("select-wide-layout".into()))
        .result
        .unwrap();

    assert_eq!(
        fx.session.state().layouts()[&fx.session.state().layout_slot(Some(a))].layout(),
        LayoutId::Tall
    );
    assert_eq!(
        fx.session.state().layouts()[&fx.session.state().layout_slot(Some(b))].layout(),
        LayoutId::Wide
    );
}

#[test]
fn pointer_output_is_held_by_the_session_after_a_command() {
    use tessera_core::geometry::Point;
    use tessera_core::observed::{Observed, Unobserved};

    let mut fx = fixture(CONFIG);
    let b = output_id(&fx.session, "B");
    *fx.shared.pointer.lock().unwrap() = Some(Point::new(1500, 300));
    fx.handle(tessera_app::wiring::Input::Command(
        Command::ToggleFocusFollowsMouse,
    ))
    .map(drop)
    .unwrap();
    assert_eq!(
        fx.session.state().pointer_output(),
        &Observed::Known(b),
        "the output under the pointer"
    );

    *fx.shared.pointer.lock().unwrap() = None;
    fx.handle(tessera_app::wiring::Input::Command(
        Command::ToggleFocusFollowsMouse,
    ))
    .map(drop)
    .unwrap();
    assert_eq!(
        fx.session.state().pointer_output(),
        &Observed::Unknown(Unobserved::Unread),
        "an unreadable pointer is unknown"
    );
}

#[test]
fn losing_pro_drops_the_custom_layout_job_in_flight() {
    let (release, sidecar) = hold_commands(FakeEvaluator {
        seen: Arc::default(),
        problem: None,
    });
    let (finished, finished_rx) = std::sync::mpsc::channel();
    let mut fx = fixture(CONFIG);
    install_sidecar(
        &mut fx.session,
        sidecar,
        Some(Arc::new(move || {
            let _ = finished.send(());
        })),
    );
    fx.session
        .adopt_custom_layout(ActiveCustomLayout::new("spiral", "x"))
        .unwrap();
    fx.session
        .handle(Input::Action("command1".into()))
        .result
        .unwrap();
    assert_eq!(fx.session.pending_custom_layouts(), 1);

    fx.session.with_feature_access(free());
    assert_eq!(fx.session.pending_custom_layouts(), 0);
    fx.shared.take();

    drop(release);
    finished_rx
        .recv_timeout(GATE_BACKSTOP)
        .expect("the sidecar answered");
    settle(&mut fx.session);
    assert!(
        !fx.shared
            .take()
            .iter()
            .any(|entry| entry == "geometry:2:10,0,100x100"),
        "a job finished after the licence went away reached the backend"
    );
}
