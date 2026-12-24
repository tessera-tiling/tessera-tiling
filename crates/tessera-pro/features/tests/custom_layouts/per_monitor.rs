// SPDX-License-Identifier: Elastic-2.0
//! Two monitors, a layout for each: a script arranges only its own monitor and
//! keeps its own state, wherever the focus is.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::json;
use tessera_app::Extensions;
use tessera_app::wiring::{App, Input, StartupEnv, SystemClock};
use tessera_app_test_support::extension::FakeLicense;
use tessera_app_test_support::harness::*;
use tessera_backend::{BackendEvent, BackendRegistry, WindowId};
use tessera_core::layout::LayoutId;
use tessera_core::{ArrangementMode, Command};
use tessera_pro::custom_layout::LayoutEvaluator;
use tessera_protocol::PROTOCOL_VERSION;
use tessera_protocol::request::{LayoutChange, LayoutOperation, LayoutRequest};
use tessera_protocol::response::{JsFrame, LayoutErrorCode, LayoutResponse};
use tessera_worker::CustomLayoutError;

use super::dispatch::hold_commands;
use super::install_sidecar;

const WINDOW_ON_A: u64 = 1;
pub(super) const WINDOW_ON_B: u64 = 3;

pub(super) type Seen = Arc<Mutex<Vec<LayoutRequest>>>;

/// Gives each window a 100 px square, and answers with a state that lists the
/// commands and changes the script heard. The source `broken` throws.
struct Recorder(Seen);

impl LayoutEvaluator for Recorder {
    fn evaluate(
        &self,
        request: LayoutRequest,
        _deadline: Duration,
    ) -> Result<LayoutResponse, CustomLayoutError> {
        self.0.lock().unwrap().push(request.clone());
        if request.source == "broken" {
            return Ok(LayoutResponse::failure(
                PROTOCOL_VERSION,
                LayoutErrorCode::JsException,
                "thrown by the edit",
            ));
        }
        let mut heard = heard(&request);
        match &request.operation {
            LayoutOperation::Command { command, .. } => {
                heard.push(format!("{}:{command}", request.source));
            }
            LayoutOperation::Change { change } => {
                heard.push(format!("{}:{change:?}", request.source));
            }
            _ => {}
        }
        Ok(LayoutResponse {
            protocol_version: PROTOCOL_VERSION,
            assignments: Some(
                request
                    .windows
                    .iter()
                    .map(|window| {
                        (
                            window.id.clone(),
                            JsFrame {
                                x: request.screen_frame.x,
                                y: 0.0,
                                width: 100.0,
                                height: 100.0,
                                is_main: None,
                                unconstrained_dimension: None,
                            },
                        )
                    })
                    .collect(),
            ),
            state: Some(json!(heard)),
            commands: vec!["command1".into()],
            extends: None,
            error: None,
        })
    }
}

/// What the state of `request` says its script heard so far.
fn heard(request: &LayoutRequest) -> Vec<String> {
    request
        .state
        .clone()
        .map(|state| serde_json::from_value(state).unwrap())
        .unwrap_or_default()
}

/// A session with a layout for each monitor and the scripts `x.js` and `y.js`,
/// whose sources are their names. The sender holds each command until it drops.
pub(super) fn session() -> (Fixture, Seen, std::sync::mpsc::Sender<()>) {
    let dir = tempfile::tempdir().unwrap();
    let layouts = dir.path().join("layouts");
    std::fs::create_dir(&layouts).unwrap();
    for name in ["x", "y"] {
        std::fs::write(layouts.join(format!("{name}.js")), name).unwrap();
    }
    let mut fx = fixture_in(
        dir,
        "layouts: [column, row]\nfloat-small-windows: false\n",
        None,
    );
    fx.session = licensed(&fx);
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(Input::Command(Command::SelectArrangement(
        ArrangementMode::IndependentPerOutput,
    )))
    .unwrap();
    let seen = Seen::default();
    let (release, sidecar) = hold_commands(Recorder(Arc::clone(&seen)));
    install_sidecar(&mut fx.session, sidecar, None);
    (fx, seen, release)
}

/// A session over the files of `fx` whose license is still there after a reload.
fn licensed(fx: &Fixture) -> App {
    let factory: &'static Factory = Box::leak(Box::new(Factory(Arc::clone(&fx.shared))));
    App::load_with_registry_and_env(
        fx.config.clone(),
        "en",
        &BackendRegistry::new().register(factory),
        Box::new(SystemClock),
        StartupEnv {
            extensions: Extensions::none().with_license(FakeLicense(pro())),
            ..StartupEnv::hermetic()
        },
    )
    .unwrap()
    .0
}

/// Moves the focus to `window`, as the desktop reports it.
pub(super) fn focus(fx: &mut Fixture, window: u64) {
    let window = Some(WindowId::new(window));
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .get_or_insert_with(snapshot)
        .active_window = window;
    fx.push_event(BackendEvent::ActiveWindowChanged(window));
    fx.session.handle(Input::Tick).result.unwrap();
}

pub(super) fn act(fx: &mut Fixture, action: &str) {
    fx.handle(Input::Action(action.into())).unwrap();
}

/// The windows each finished geometry request placed, with the script it ran.
pub(super) fn arranged(seen: &Seen) -> Vec<(String, Vec<String>)> {
    seen.lock()
        .unwrap()
        .iter()
        .filter(|request| request.operation == LayoutOperation::Evaluate)
        .map(|request| {
            (
                request.source.clone(),
                request.windows.iter().map(|w| w.id.clone()).collect(),
            )
        })
        .collect()
}

#[test]
fn each_monitor_is_arranged_by_its_own_script() {
    let (mut fx, seen, release) = session();
    drop(release);
    act(&mut fx, "select-custom-x");
    focus(&mut fx, WINDOW_ON_B);
    act(&mut fx, "select-custom-y");
    settle(&mut fx.session);
    seen.lock().unwrap().clear();

    fx.push_event(BackendEvent::OutputsChanged);
    settle(&mut fx.session);

    let arranged = arranged(&seen);
    assert!(
        arranged.iter().any(|(script, _)| script == "x")
            && arranged.iter().any(|(script, _)| script == "y"),
        "both scripts run: {arranged:?}"
    );
    for (script, windows) in arranged {
        let own: &[&str] = if script == "x" { &["1", "2"] } else { &["3"] };
        assert!(
            windows.iter().all(|window| own.contains(&window.as_str())),
            "{script} arranged {windows:?}"
        );
    }
}

#[test]
fn a_state_returns_to_its_script_when_the_focus_moved_to_another_one() {
    let (mut fx, seen, release) = session();
    act(&mut fx, "select-custom-x");
    focus(&mut fx, WINDOW_ON_B);
    act(&mut fx, "select-custom-y");
    settle(&mut fx.session);
    focus(&mut fx, WINDOW_ON_A);
    settle(&mut fx.session);

    // The focus leaves for the monitor of `y` before `x` answers its command.
    act(&mut fx, "command1");
    focus(&mut fx, WINDOW_ON_B);
    drop(release);
    settle(&mut fx.session);
    act(&mut fx, "command2");
    settle(&mut fx.session);
    focus(&mut fx, WINDOW_ON_A);
    act(&mut fx, "command3");
    settle(&mut fx.session);

    for request in seen.lock().unwrap().iter() {
        assert!(
            heard(request)
                .iter()
                .all(|entry| entry.starts_with(&request.source)),
            "{} got the state of the other script: {:?}",
            request.source,
            request.state
        );
    }
    let seen = seen.lock().unwrap();
    let last = seen
        .iter()
        .rfind(|request| matches!(request.operation, LayoutOperation::Command { .. }))
        .unwrap();
    assert_eq!(last.source, "x");
    assert!(
        heard(last).contains(&"x:command1".to_owned()),
        "x lost the state its command wrote: {:?}",
        last.state
    );
}

#[test]
fn a_script_hears_of_a_window_that_opens_while_a_built_in_monitor_has_the_focus() {
    let (mut fx, seen, release) = session();
    drop(release);
    act(&mut fx, "select-custom-x");
    settle(&mut fx.session);
    focus(&mut fx, WINDOW_ON_B);
    settle(&mut fx.session);
    seen.lock().unwrap().clear();

    let mut inventory = inventory_with_window_four();
    inventory.active_window = Some(WindowId::new(WINDOW_ON_B));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.push_event(BackendEvent::WindowAppeared(WindowId::new(4)));
    settle(&mut fx.session);

    let seen = seen.lock().unwrap();
    assert!(
        seen.iter().any(|request| request.operation
            == LayoutOperation::Change {
                change: LayoutChange::Add {
                    window_id: Some("4".into())
                }
            }),
        "x never heard of window 4: {:?}",
        seen.iter().map(|r| &r.operation).collect::<Vec<_>>()
    );
}

#[test]
fn a_built_in_pick_on_one_monitor_keeps_the_evaluation_of_the_other() {
    let (mut fx, seen, release) = session();
    act(&mut fx, "select-custom-x");
    settle(&mut fx.session);
    let b = output_id(&fx.session, "B");

    act(&mut fx, "command1");
    fx.handle(Input::Command(Command::OnOutput {
        output: b,
        command: Box::new(Command::SelectLayout(LayoutId::Row)),
    }))
    .unwrap();
    drop(release);
    settle(&mut fx.session);
    act(&mut fx, "command2");
    settle(&mut fx.session);

    let seen = seen.lock().unwrap();
    let last = seen
        .iter()
        .rfind(|request| matches!(request.operation, LayoutOperation::Command { .. }))
        .unwrap();
    assert!(
        heard(last).contains(&"x:command1".to_owned()),
        "the pick on B dropped the command of A: {:?}",
        last.state
    );
}

/// A script is told of a change once, whichever monitor asks first. The other monitors it
/// arranges are placed from the state it has after the change.
#[test]
fn every_monitor_of_a_script_is_placed_after_the_script_heard_the_changes() {
    let (mut fx, seen, release) = session();
    drop(release);
    act(&mut fx, "select-custom-x");
    settle(&mut fx.session);
    focus(&mut fx, WINDOW_ON_B);
    act(&mut fx, "select-custom-x");
    settle(&mut fx.session);
    seen.lock().unwrap().clear();

    let mut inventory = inventory_with_window_four();
    inventory.active_window = Some(WindowId::new(WINDOW_ON_B));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.push_event(BackendEvent::WindowAppeared(WindowId::new(4)));
    settle(&mut fx.session);

    let seen = seen.lock().unwrap();
    let order: Vec<_> = seen
        .iter()
        .map(|r| (r.screen_frame.x, &r.operation, heard(r).len()))
        .collect();
    let added = LayoutOperation::Change {
        change: LayoutChange::Add {
            window_id: Some("4".into()),
        },
    };
    let told = seen.iter().position(|r| r.operation == added).unwrap();
    let last_change = seen
        .iter()
        .rposition(|r| matches!(r.operation, LayoutOperation::Change { .. }))
        .unwrap();
    for (index, request) in seen.iter().enumerate() {
        if request.operation == LayoutOperation::Evaluate {
            assert!(
                heard(request).iter().any(|entry| entry.contains("Add")) && index > told,
                "a monitor is placed from the state before window 4: {order:#?}"
            );
        }
    }
    let placed: std::collections::BTreeSet<_> = seen[last_change..]
        .iter()
        .filter(|r| r.operation == LayoutOperation::Evaluate)
        .map(|r| r.screen_frame.x as i64)
        .collect();
    assert_eq!(placed.len(), 2, "both monitors are placed: {order:#?}");
}

/// Selects the script `on_a` for monitor A, or none, and `x` for B, which keeps the focus.
fn x_on_b(on_a: Option<&str>) -> (Fixture, Seen, std::sync::mpsc::Sender<()>) {
    let (mut fx, seen, release) = session();
    if let Some(action) = on_a {
        act(&mut fx, action);
        settle(&mut fx.session);
    }
    focus(&mut fx, WINDOW_ON_B);
    act(&mut fx, "select-custom-x");
    settle(&mut fx.session);
    seen.lock().unwrap().clear();
    fx.shared.take();
    (fx, seen, release)
}

/// The state belongs to the script: a command given on B places A from it too. Commands that
/// come while one runs are all in the state that A shows at the end.
#[test]
fn a_command_places_every_monitor_of_its_script() {
    for commands in [&["command1"][..], &["command1"; 3]] {
        let (mut fx, seen, release) = x_on_b(Some("select-custom-x"));
        for command in commands {
            act(&mut fx, command);
        }
        drop(release);
        settle(&mut fx.session);

        assert_eq!(fx.session.pending_custom_layouts(), 0);
        let seen = seen.lock().unwrap();
        let of_a: Vec<_> = seen
            .iter()
            .filter(|r| r.screen_frame.x == 0.0 && r.operation == LayoutOperation::Evaluate)
            .map(|r| {
                let mut commands = heard(r);
                commands.retain(|entry| entry.starts_with("x:command"));
                commands
            })
            .collect();
        let all: Vec<_> = commands.iter().map(|c| format!("x:{c}")).collect();
        assert_eq!(of_a.last(), Some(&all), "A shows the old state: {of_a:?}");
        assert_eq!(of_a.len(), 1, "A waits for the last command: {of_a:?}");
    }
}

#[rstest::rstest]
#[case::a_built_in_layout(None)]
#[case::another_script(Some("select-custom-y"))]
fn a_command_leaves_a_monitor_with_another_layout_alone(#[case] on_a: Option<&str>) {
    let (mut fx, seen, release) = x_on_b(on_a);
    drop(release);
    act(&mut fx, "command1");
    settle(&mut fx.session);

    let seen = seen.lock().unwrap();
    assert!(seen.iter().any(|r| r.source == "x"), "the command ran");
    // The load check of a script describes it on a made-up screen at 0, and may answer late.
    let arranges_a =
        |r: &LayoutRequest| r.screen_frame.x == 0.0 && r.operation != LayoutOperation::Describe;
    assert!(!seen.iter().any(arranges_a), "{seen:?}");
    let frames = requested_frames(&fx.shared.take());
    assert!(
        frames.iter().all(|(window, ..)| *window == WINDOW_ON_B),
        "a window of A moved: {frames:?}"
    );
}

/// Runs `script`, and loses the next `failures` geometry answers for the monitor of window 4.
struct LosesAnswers {
    script: Recorder,
    failures: AtomicUsize,
}

impl LayoutEvaluator for LosesAnswers {
    fn evaluate(
        &self,
        request: LayoutRequest,
        deadline: Duration,
    ) -> Result<LayoutResponse, CustomLayoutError> {
        let places_window_four = request.operation == LayoutOperation::Evaluate
            && request.windows.iter().any(|window| window.id == "4");
        let answer = self.script.evaluate(request, deadline);
        let lost = places_window_four
            && self
                .failures
                .try_update(Ordering::SeqCst, Ordering::SeqCst, |left| {
                    left.checked_sub(1)
                })
                .is_ok();
        if lost {
            return Err(CustomLayoutError::DeadlineExceeded { deadline });
        }
        answer
    }
}

/// Monitor B waits for the evaluation of monitor A that tells the script of window 4. When that
/// one fails, B still gets its frames, and from the state after the change.
#[rstest::rstest]
#[case::the_second_try_heals_it(1)]
#[case::both_tries_fail(2)]
fn a_monitor_that_waits_for_a_failed_evaluation_is_placed_from_the_new_state(
    #[case] failures: usize,
) {
    let (mut fx, seen, release) = session();
    drop(release);
    let script = Arc::new(LosesAnswers {
        script: Recorder(Arc::clone(&seen)),
        failures: AtomicUsize::new(0),
    });
    install_sidecar(&mut fx.session, Arc::clone(&script) as _, None);
    act(&mut fx, "select-custom-x");
    settle(&mut fx.session);
    focus(&mut fx, WINDOW_ON_B);
    act(&mut fx, "select-custom-x");
    settle(&mut fx.session);
    seen.lock().unwrap().clear();
    fx.shared.take();

    script.failures.store(failures, Ordering::SeqCst);
    let mut inventory = inventory_with_window_four();
    inventory.active_window = Some(WindowId::new(WINDOW_ON_B));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.push_event(BackendEvent::WindowAppeared(WindowId::new(4)));
    let told = settle(&mut fx.session);

    assert_eq!(script.failures.load(Ordering::SeqCst), 0, "A failed");
    assert_eq!(fx.session.pending_custom_layouts(), 0);
    assert_eq!(told.len(), failures - 1, "{told:?}");
    {
        let seen = seen.lock().unwrap();
        let placed: Vec<_> = seen
            .iter()
            .filter(|request| request.operation == LayoutOperation::Evaluate)
            .map(|request| {
                let new_state = heard(request).iter().any(|entry| entry.contains("Add"));
                let on_b = request.windows.iter().any(|window| window.id == "3");
                (on_b, new_state)
            })
            .collect();
        assert!(
            placed.iter().all(|(_, new_state)| *new_state),
            "a monitor is placed from the state before window 4 (on B, new state): {placed:?}"
        );
        assert!(
            placed.iter().any(|(on_b, _)| *on_b),
            "B waits for ever: {placed:?}"
        );
    }

    // Two failures in a row are told, and the next event tries again.
    if failures == 2 {
        fx.push_event(BackendEvent::OutputsChanged);
        settle(&mut fx.session);
    }
    let frames = requested_frames(&fx.shared.take());
    assert!(
        frames.contains(&(4, 0, 0, 100, 100)),
        "window 4 has no frame: {frames:?}"
    );
}
