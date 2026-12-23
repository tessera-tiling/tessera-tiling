// SPDX-License-Identifier: Elastic-2.0
//! Integration coverage of the `extends` contract in the application layer.
//!
//! The unit tests in `src/custom_layout.rs` pin the `extends` protocol against a
//! fake evaluator. This suite exercises the whole path instead: a `.js` script
//! on disk, discovered by `refresh_custom_layouts`, activated through
//! the `select-custom-<key>` action, described by the worker, resolved against a native
//! layout, and finally applied as window geometry.
//!
//! The evaluator used here drives the production worker engine
//! (`tessera_worker::engine::LayoutEngine`) — the very code the
//! `tessera-layout-worker` sidecar runs — from a dedicated owner thread, so
//! the layout keeps one QuickJS context for its whole life exactly as it does
//! in production. The sidecar binary belongs to the `tessera-worker` package,
//! so `cargo test -p tessera-app` never builds it and
//! `CARGO_BIN_EXE_tessera-layout-worker` is not available here; only the IPC
//! transport is left out, and the worker crate's own tests cover it.

use super::install_sidecar;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use tessera_app::wiring::{App, Input};
use tessera_pro::custom_layout::LayoutEvaluator;

use tessera_backend::{BackendEvent, SessionInvalidation, Snapshot, WindowInfo};
use tessera_core::SessionEpoch;
use tessera_core::geometry::Rect;
use tessera_i18n::Localizer;
use tessera_protocol::request::{Frame, JsWindow, LayoutOperation, LayoutRequest};
use tessera_protocol::response::{LayoutErrorCode, LayoutResponse};
use tessera_worker::CustomLayoutError;
use tessera_worker::engine::LayoutEngine;

use common::settle;
use common::{SCREEN_A as SCREEN, Shared, rect};
#[allow(unused_imports)]
use tessera_app_test_support::harness as common;

fn window(id: u64, frame: Rect) -> WindowInfo {
    common::window(id, SCREEN, frame)
}

fn snapshot() -> Snapshot {
    common::single_output_snapshot(
        rect(0, 0, 1000, 800),
        vec![
            window(1, rect(0, 0, 500, 800)),
            window(2, rect(500, 0, 500, 800)),
        ],
        1,
    )
}

/// A request handed to the engine owner thread, and the slot its answer
/// goes back to.
struct Exchange {
    request: LayoutRequest,
    answer: Sender<LayoutResponse>,
}

/// The requests the session sent to the worker, in order.
///
/// The engine owner thread records them so the test can inspect what the
/// application asked the worker, independently of the evaluator's lifetime.
#[derive(Default)]
struct Recorded {
    requests: Mutex<Vec<LayoutRequest>>,
}

/// The production worker engine, owned by one thread.
///
/// The engine keeps a single QuickJS context alive, so `layout()` is captured
/// once for the whole life of the layout — the same guarantee the sidecar
/// process gives. The engine is not `Send`, so it lives on the thread that
/// created it and the requests reach it over a channel.
struct EngineEvaluator {
    requests: Sender<Exchange>,
    recorded: Arc<Recorded>,
    owner: Mutex<Option<JoinHandle<()>>>,
}

impl EngineEvaluator {
    fn new(recorded: Arc<Recorded>) -> Self {
        let (requests, inbox): (Sender<Exchange>, Receiver<Exchange>) = channel();
        let owner = thread::spawn(move || {
            let mut engine = LayoutEngine::new();
            while let Ok(exchange) = inbox.recv() {
                let response = engine.evaluate(&exchange.request);
                // A closed receiver means the evaluator is gone; the answer
                // is simply dropped.
                let _ = exchange.answer.send(response);
            }
        });
        Self {
            requests,
            recorded,
            owner: Mutex::new(Some(owner)),
        }
    }
}

impl Drop for EngineEvaluator {
    fn drop(&mut self) {
        // Closing the channel ends the owner thread.
        let requests = std::mem::replace(&mut self.requests, channel().0);
        drop(requests);
        if let Some(owner) = self.owner.lock().unwrap().take() {
            let _ = owner.join();
        }
    }
}

impl LayoutEvaluator for EngineEvaluator {
    fn evaluate(
        &self,
        request: LayoutRequest,
        _deadline: Duration,
    ) -> Result<LayoutResponse, CustomLayoutError> {
        self.recorded.requests.lock().unwrap().push(request.clone());
        let (answer, inbox) = channel();
        self.requests
            .send(Exchange { request, answer })
            .map_err(|_| CustomLayoutError::WorkerFailed("the layout worker is gone".to_owned()))?;
        inbox
            .recv()
            .map_err(|_| CustomLayoutError::WorkerFailed("the layout worker is gone".to_owned()))
    }
}

struct FailedEvaluator;

impl LayoutEvaluator for FailedEvaluator {
    fn evaluate(
        &self,
        _request: LayoutRequest,
        _deadline: Duration,
    ) -> Result<LayoutResponse, CustomLayoutError> {
        Err(CustomLayoutError::WorkerFailed(
            "simulated worker failure".to_owned(),
        ))
    }
}

/// A session over a temporary configuration directory with a `layouts/`
/// directory beside it, exactly where the application looks for custom
/// layouts.
struct Fixture {
    session: App,
    shared: Arc<Shared>,
    recorded: Arc<Recorded>,
    dir: tempfile::TempDir,
}

impl Fixture {
    /// Writes `script` into the custom-layout directory under `name`.
    fn write_layout(&self, name: &str, script: &str) {
        let layouts = self.dir.path().join("layouts");
        std::fs::create_dir_all(&layouts).unwrap();
        std::fs::write(layouts.join(name), script).unwrap();
    }

    /// Geometry requests the session made, in order.
    fn geometry(&self) -> Vec<String> {
        // The shared fake also logs focus and warp calls; only geometry counts here.
        let log = self.shared.log.lock().unwrap();
        log.iter()
            .filter(|entry| entry.starts_with("geometry:"))
            .cloned()
            .collect()
    }

    /// Drops the geometry recorded so far.
    ///
    /// The startup pass tiles with the configured native layout; clearing the
    /// log separates that from what the custom layout does afterwards.
    fn clear_geometry(&self) {
        self.shared.log.lock().unwrap().clear();
    }

    /// Every request the session sent to the worker, in order.
    fn requests(&self) -> Vec<LayoutRequest> {
        self.recorded.requests.lock().unwrap().clone()
    }
}

fn fixture() -> Fixture {
    fixture_over(snapshot())
}

/// A fixture whose backend reports `observed` instead of the default snapshot.
fn fixture_over(observed: Snapshot) -> Fixture {
    let opened = common::fixture_in(
        tempfile::tempdir().unwrap(),
        "layouts:\n  - tall\n",
        Some(observed),
    );
    let (shared, dir) = (opened.shared, opened._dir);
    // The fake window manager applies the frames it answers `Applied`: the
    // conciliator sends a frame again when the next inventory contradicts
    // that answer, and these tests count the frames sent.
    *shared.apply_frames.lock().unwrap() = true;
    let mut session = common::reopen(&opened.config, &shared);

    let recorded = Arc::new(Recorded::default());
    install_sidecar(
        &mut session,
        Arc::new(EngineEvaluator::new(Arc::clone(&recorded))),
        None,
    );

    Fixture {
        session,
        shared,
        recorded,
        dir,
    }
}

/// The text of the feedback the session still holds.
fn drained(session: &mut App) -> Vec<String> {
    session
        .drain_feedback()
        .into_iter()
        .map(|notice| notice.text)
        .collect()
}

/// A custom layout that extends the native `tall` layout.
///
/// It reads the extended frames, checks they are the native `tall` frames the
/// host resolved, and shrinks them by one pixel. The applied geometry is then
/// provably the script's own output, and a host that failed to resolve the
/// extension would fail the script instead of silently producing geometry.
const EXTENDING_SCRIPT: &str = r#"
function layout() {
    return {
        extends: "tall",
        getFrameAssignments: function(windows, screenFrame, state, extendedFrames) {
            if (!extendedFrames || extendedFrames.length !== 2) {
                throw new Error("the host must transport the native frames");
            }
            var assignments = {};
            for (var index = 0; index < extendedFrames.length; index += 1) {
                var frame = extendedFrames[index].frame;
                if (frame.width !== 500 || frame.height !== 800) {
                    throw new Error("the native frames must be the `tall` frames");
                }
                assignments[extendedFrames[index].id] = {
                    x: frame.x,
                    y: frame.y,
                    width: frame.width - 1,
                    height: frame.height - 1
                };
            }
            return assignments;
        }
    };
}
"#;

#[test]
fn an_extending_custom_layout_is_discovered_selected_and_applied() {
    let mut fx = fixture();
    fx.write_layout("shrinking.js", EXTENDING_SCRIPT);

    // Discovery: the script is found by key, without being read yet.
    fx.session.refresh_custom_layouts();
    assert_eq!(fx.session.available_custom_layouts(), vec!["shrinking"]);

    // Activation: the script is read and becomes the arrangement owner.
    // The startup pass tiled with the configured native layout; clearing the
    // log separates that from what the custom layout does from here on.
    fx.clear_geometry();
    fx.session
        .handle(Input::Action("select-custom-shrinking".into()))
        .result
        .unwrap();
    assert_eq!(
        fx.session
            .custom_layout_of(fx.session.state().command_output())
            .map(|layout| layout.key.as_str()),
        Some("shrinking")
    );

    settle(&mut fx.session);

    // The worker was asked to describe the layout before it was evaluated.
    let requests = fx.requests();
    let operations = requests
        .iter()
        .map(|request| request.operation.clone())
        .collect::<Vec<_>>();
    let describe = operations
        .iter()
        .position(|operation| *operation == LayoutOperation::Describe)
        .expect("the layout must be described");
    let evaluate = operations
        .iter()
        .position(|operation| *operation == LayoutOperation::Evaluate)
        .expect("the layout must be evaluated");
    assert!(
        describe < evaluate,
        "the description must precede the evaluation: {operations:?}"
    );

    // The evaluation carried the frames the native `tall` layout produced.
    let evaluate = requests
        .iter()
        .find(|request| request.operation == LayoutOperation::Evaluate)
        .expect("an evaluate request");
    let extended = evaluate
        .extended_frames
        .as_ref()
        .expect("the native frames must be transported");
    assert_eq!(extended.len(), 2, "both windows must be extended");
    // The native `tall` layout splits the 1000x800 output in two columns.
    let native = extended
        .iter()
        .map(|window| (window.id.clone(), window.frame))
        .collect::<Vec<_>>();
    assert_eq!(
        native
            .iter()
            .map(|(id, frame)| (id.as_str(), frame.width, frame.height))
            .collect::<Vec<_>>(),
        [("1", 500.0, 800.0), ("2", 500.0, 800.0)],
        "the extended frames must be the native `tall` frames"
    );

    // The applied geometry is the script's own output: the extended frames
    // shrunk by one pixel on each axis.
    let placed = fx
        .geometry()
        .iter()
        .filter(|entry| entry.starts_with("geometry:"))
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(
        placed.len(),
        2,
        "the custom layout must place every window: {placed:?}"
    );
    for entry in &placed {
        let (id, frame) = entry
            .strip_prefix("geometry:")
            .and_then(|rest| rest.split_once(':'))
            .expect("a geometry entry carries a window and a frame");
        let expected = native
            .iter()
            .find(|(window, _)| window == id)
            .map(|(_, frame)| *frame)
            .expect("the placed window was extended");
        // The frame is spelled `x,y,WIDTHxHEIGHT`.
        let mut parts = frame.split(',');
        let _x = parts.next().expect("an x");
        let _y = parts.next().expect("a y");
        let (width, height) = parts
            .next()
            .and_then(|size| size.split_once('x'))
            .expect("a size");
        let width: u32 = width.parse().expect("a width");
        let height: u32 = height.parse().expect("a height");
        assert_eq!(
            (width, height),
            (expected.width as u32 - 1, expected.height as u32 - 1),
            "the script's own frames must be applied, not the native ones: {entry}"
        );
    }
}

#[test]
fn an_extension_to_an_unknown_layout_fails_with_a_typed_error() {
    tessera_pro::i18n::register();
    let mut fx = fixture();
    fx.write_layout(
        "broken.js",
        r#"
function layout() {
    return {
        extends: "not-a-layout",
        getFrameAssignments: function() { return {}; }
    };
}
"#,
    );

    fx.session.refresh_custom_layouts();
    assert_eq!(fx.session.available_custom_layouts(), vec!["broken"]);
    // The startup pass tiled with the configured native layout; clearing the
    // log separates that from what the refused layout does from here on.
    fx.clear_geometry();
    fx.session
        .handle(Input::Action("select-custom-broken".into()))
        .result
        .unwrap();

    let mut feedback = settle(&mut fx.session);

    // The failure is typed and reported; it never falls back to a native
    // layout and never silently succeeds. The typed category is the
    // `UnsupportedOperation` one the i18n layer renders for an extension the
    // host cannot resolve, and the diagnostic names the offending layout.
    feedback.extend(drained(&mut fx.session));
    assert!(
        feedback
            .iter()
            .any(|message| message.contains("not supported")),
        "the failure must carry the unsupported-operation category: {feedback:?}"
    );
    assert!(
        feedback
            .iter()
            .any(|message| message.contains("not-a-layout")),
        "the failure must name the unknown extension: {feedback:?}"
    );

    // The layout was never evaluated with geometry: the description named an
    // extension the host cannot resolve, so the evaluation was refused.
    let requests = fx.requests();
    assert!(
        !requests
            .iter()
            .any(|request| request.operation == LayoutOperation::Evaluate),
        "no evaluation may run after the extension was refused"
    );
    assert!(
        fx.geometry()
            .iter()
            .all(|entry| !entry.starts_with("geometry:")),
        "a refused layout must not move any window"
    );
}

#[test]
fn extending_layout_worker_error_does_not_fall_back_to_native_geometry() {
    let mut fx = fixture();
    fx.write_layout(
        "broken.js",
        r#"
function layout() {
    return {
        extends: "tall",
        getFrameAssignments: function() { throw new Error("worker evaluation failed"); }
    };
}
"#,
    );
    fx.session.refresh_custom_layouts();
    fx.clear_geometry();
    fx.session
        .handle(Input::Action("select-custom-broken".into()))
        .result
        .unwrap();

    let mut feedback = settle(&mut fx.session);
    feedback.extend(drained(&mut fx.session));

    assert!(
        feedback
            .iter()
            .any(|message| message.contains("worker evaluation failed")),
        "the worker's JavaScript error must be reported: {feedback:?}"
    );
    assert!(
        fx.geometry().is_empty(),
        "a failed extending layout must not apply native or custom frames: {:?}",
        fx.geometry()
    );
}

#[test]
fn failed_extending_layout_worker_does_not_fall_back_to_native_geometry() {
    let mut fx = fixture();
    fx.write_layout(
        "broken.js",
        r#"
function layout() {
    return {
        extends: "tall",
        getFrameAssignments: function() { return {}; }
    };
}
"#,
    );
    fx.session.refresh_custom_layouts();
    install_sidecar(&mut fx.session, Arc::new(FailedEvaluator), None);
    fx.clear_geometry();
    fx.session
        .handle(Input::Action("select-custom-broken".into()))
        .result
        .unwrap();

    let mut feedback = settle(&mut fx.session);
    feedback.extend(drained(&mut fx.session));

    assert!(
        feedback
            .iter()
            .any(|message| message.contains("simulated worker failure")),
        "the worker failure must be reported: {feedback:?}"
    );
    assert!(
        fx.geometry().is_empty(),
        "a failed worker must not apply native or custom frames: {:?}",
        fx.geometry()
    );
}

#[test]
fn a_declared_extension_without_the_native_frames_is_refused_by_the_worker() {
    // The contract is enforced on both sides: the worker refuses to evaluate a
    // layout that declares `extends` unless the host resolved the extension
    // and transported the native frames. This scenario drives the worker
    // directly, so it pins that half of the contract the application relies
    // on.
    let mut engine = LayoutEngine::new();
    let request = LayoutRequest {
        protocol_version: tessera_protocol::PROTOCOL_VERSION,
        operation: LayoutOperation::Evaluate,
        source: "function layout() { return {extends: 'tall'}; }".to_owned(),
        windows: vec![JsWindow::new("1", Frame::new(0.0, 0.0, 500.0, 800.0), true)],
        screen_frame: Frame::new(0.0, 0.0, 1000.0, 800.0),
        state: None,
        extended_frames: None,
        timeout_ms: 500,
    };

    let response = engine.evaluate(&request);
    assert_eq!(
        response.error_code(),
        Some(LayoutErrorCode::UnsupportedOperation),
        "the worker must refuse an evaluation without the native frames"
    );
}

/// Three windows on the 1000x800 output, for the three-column native layouts.
fn three_column_snapshot() -> Snapshot {
    common::single_output_snapshot(
        rect(0, 0, 1000, 800),
        vec![
            window(1, rect(0, 0, 500, 800)),
            window(2, rect(500, 0, 250, 800)),
            window(3, rect(750, 0, 250, 800)),
        ],
        1,
    )
}

/// A custom layout that extends a native layout, declared with `extension`.
///
/// It reads the extended frames, checks they are the native three-column
/// frames the host resolved, and shrinks them by one pixel. The applied
/// geometry is then provably the script's own output, and a host that failed
/// to resolve the extension would fail the script instead of silently
/// producing geometry.
fn three_column_script(extension: &str) -> String {
    format!(
        r#"
function layout() {{
    return {{
        extends: "{extension}",
        getFrameAssignments: function(windows, screenFrame, state, extendedFrames) {{
            if (!extendedFrames || extendedFrames.length !== 3) {{
                throw new Error("the host must transport the native frames");
            }}
            var assignments = {{}};
            for (var index = 0; index < extendedFrames.length; index += 1) {{
                var frame = extendedFrames[index].frame;
                if (frame.height !== 800) {{
                    throw new Error("the native frames must be the three-column frames");
                }}
                assignments[extendedFrames[index].id] = {{
                    x: frame.x,
                    y: frame.y,
                    width: frame.width - 1,
                    height: frame.height - 1
                }};
            }}
            return assignments;
        }}
    }};
}}
"#
    )
}

/// The native `3column-left` frames of the three-window fixture.
///
/// The native layout gives the main column half the width and splits the
/// remaining span between the secondary and tertiary columns.
fn three_column_left_frames() -> Vec<(String, f64, f64, f64, f64)> {
    vec![
        ("1".to_owned(), 0.0, 0.0, 500.0, 800.0),
        ("2".to_owned(), 500.0, 0.0, 250.0, 800.0),
        ("3".to_owned(), 750.0, 0.0, 250.0, 800.0),
    ]
}

/// Asserts that `extension` resolves to the native `3column-left` layout.
///
/// The host must transport the resolved native frames to the script, and the
/// script's own output must be the geometry that reaches the backend.
fn assert_extension_resolves_to_three_column_left(extension: &str) {
    let mut fx = fixture_over(three_column_snapshot());
    fx.write_layout("columns.js", &three_column_script(extension));

    fx.session.refresh_custom_layouts();
    assert_eq!(fx.session.available_custom_layouts(), vec!["columns"]);

    // The startup pass tiled with the configured native layout; clearing the
    // log separates that from what the custom layout does from here on.
    fx.clear_geometry();
    fx.session
        .handle(Input::Action("select-custom-columns".into()))
        .result
        .unwrap();

    let mut feedback = settle(&mut fx.session);

    // The extension resolved: the evaluation carried the native frames.
    let requests = fx.requests();
    feedback.extend(drained(&mut fx.session));
    let evaluate = requests
        .iter()
        .find(|request| request.operation == LayoutOperation::Evaluate)
        .unwrap_or_else(|| panic!("`extends: \"{extension}\"` must be evaluated: {feedback:?}"));
    let extended = evaluate
        .extended_frames
        .as_ref()
        .expect("the native frames must be transported");
    let native = extended
        .iter()
        .map(|window| {
            (
                window.id.clone(),
                window.frame.x,
                window.frame.y,
                window.frame.width,
                window.frame.height,
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(
        native,
        three_column_left_frames(),
        "`extends: \"{extension}\"` must resolve to the native three-column frames"
    );

    // The extension did not fail: no refusal was reported.
    assert!(
        !feedback
            .iter()
            .any(|message| message.contains("not supported")),
        "`extends: \"{extension}\"` must not be refused: {feedback:?}"
    );

    // The applied geometry is the script's own output: the native frames
    // shrunk by one pixel on each axis.
    let placed = fx
        .geometry()
        .iter()
        .filter(|entry| entry.starts_with("geometry:"))
        .cloned()
        .collect::<Vec<_>>();
    assert_eq!(
        placed.len(),
        3,
        "the custom layout must place every window: {placed:?}"
    );
    for entry in &placed {
        let (id, frame) = entry
            .strip_prefix("geometry:")
            .and_then(|rest| rest.split_once(':'))
            .expect("a geometry entry carries a window and a frame");
        let expected = native
            .iter()
            .find(|(window, ..)| window == id)
            .expect("the placed window was extended");
        // The frame is spelled `x,y,WIDTHxHEIGHT`.
        let mut parts = frame.split(',');
        let _x = parts.next().expect("an x");
        let _y = parts.next().expect("a y");
        let (width, height) = parts
            .next()
            .and_then(|size| size.split_once('x'))
            .expect("a size");
        let width: f64 = width.parse().expect("a width");
        let height: f64 = height.parse().expect("a height");
        assert_eq!(
            (width, height),
            (expected.3 - 1.0, expected.4 - 1.0),
            "the script's own frames must be applied, not the native ones: {entry}"
        );
    }
}

#[test]
fn an_extension_named_by_the_canonical_layout_key_resolves_to_that_layout() {
    // The key the user writes in the YAML and sees in the tray is the key the
    // extension must resolve by: `3column-left` is the canonical name of the
    // native three-column layout.
    assert_extension_resolves_to_three_column_left("3column-left");
}

#[test]
fn an_extension_named_by_the_legacy_debug_name_still_resolves_to_that_layout() {
    // The spelled-out variant name keeps working, so a script written before
    // the canonical key was accepted is not broken.
    assert_extension_resolves_to_three_column_left("ThreeColumnLeft");
}

/// Holds every evaluation back until the test drops its guard, so a job
/// finishes at a moment the test picks.
struct GatedEvaluator {
    gate: Arc<Mutex<()>>,
    inner: EngineEvaluator,
}

impl LayoutEvaluator for GatedEvaluator {
    fn evaluate(
        &self,
        request: LayoutRequest,
        deadline: Duration,
    ) -> Result<LayoutResponse, CustomLayoutError> {
        drop(self.gate.lock().unwrap());
        self.inner.evaluate(request, deadline)
    }
}

#[test]
fn a_custom_job_finishing_in_a_suspended_session_drops_its_frames_without_a_notice() {
    let mut fx = fixture();
    fx.write_layout("shrinking.js", EXTENDING_SCRIPT);
    fx.session.refresh_custom_layouts();
    let gate = Arc::new(Mutex::new(()));
    install_sidecar(
        &mut fx.session,
        Arc::new(GatedEvaluator {
            gate: Arc::clone(&gate),
            inner: EngineEvaluator::new(Arc::clone(&fx.recorded)),
        }),
        None,
    );

    let held = gate.lock().unwrap();
    fx.session
        .handle(Input::Action("select-custom-shrinking".into()))
        .result
        .unwrap();
    // A command given while the sidecar answers makes its job owe a retile.
    let asked = fx
        .session
        .handle(Input::Action("reevaluate-windows".into()));
    asked.result.unwrap();
    // The session is suspended while the sidecar is still answering.
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::SessionInvalidated {
            epoch: SessionEpoch::initial(),
            reason: SessionInvalidation::IntegrationLost,
        });
    fx.session.handle(Input::Tick).result.unwrap();
    fx.clear_geometry();
    drop(held);

    // The job finishes; no user command asked for anything.
    let feedback = settle(&mut fx.session);
    assert!(
        feedback.is_empty(),
        "a finished job says nothing while suspended: {feedback:?}"
    );
    assert!(
        fx.geometry().is_empty(),
        "nothing is sent while suspended: {:?}",
        fx.geometry()
    );
}

#[test]
fn a_user_layout_command_deferred_behind_a_job_says_why_it_was_dropped_when_suspended() {
    let mut fx = fixture();
    fx.write_layout("shrinking.js", EXTENDING_SCRIPT);
    fx.session.refresh_custom_layouts();
    let gate = Arc::new(Mutex::new(()));
    install_sidecar(
        &mut fx.session,
        Arc::new(GatedEvaluator {
            gate: Arc::clone(&gate),
            inner: EngineEvaluator::new(Arc::clone(&fx.recorded)),
        }),
        None,
    );

    let held = gate.lock().unwrap();
    fx.session
        .handle(Input::Action("select-custom-shrinking".into()))
        .result
        .unwrap();
    // The user's command waits behind the job the sidecar is still answering.
    fx.session
        .handle(Input::Action("command1".into()))
        .result
        .unwrap();
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::SessionInvalidated {
            epoch: SessionEpoch::initial(),
            reason: SessionInvalidation::IntegrationLost,
        });
    fx.session.handle(Input::Tick).result.unwrap();
    fx.clear_geometry();
    drop(held);

    let feedback = settle(&mut fx.session);
    let reason =
        Localizer::with_locale("en").text(tessera_app::message_ids::EFFECTS_DROPPED_SESSION_RESYNC);
    assert_eq!(
        feedback,
        [reason],
        "the user's deferred command says why nothing moved"
    );
    assert!(
        fx.geometry().is_empty(),
        "nothing is sent while suspended: {:?}",
        fx.geometry()
    );
}

/// The base layout is computed before the script is asked, so its refusal answers no request.
/// The session handles it all the same, and no event of the desktop follows.
#[test]
fn a_base_layout_that_refuses_the_area_is_told_without_another_event() {
    let mut fx = fixture();
    fx.write_layout(
        "base.js",
        r#"
function layout() {
    return {
        extends: "column",
        getFrameAssignments: function(windows, screenFrame, state, extendedFrames) {
            var assignments = {};
            extendedFrames.forEach(function(w) { assignments[w.id] = w.frame; });
            return assignments;
        }
    };
}
"#,
    );
    fx.session.refresh_custom_layouts();
    fx.session
        .handle(Input::Action("select-custom-base".into()))
        .result
        .unwrap();
    assert_eq!(settle(&mut fx.session), Vec::<String>::new());

    // One pixel holds no two columns.
    let mut small = snapshot();
    small.screen = rect(0, 0, 1, 1);
    small.outputs[0].frame = Some(small.screen);
    *fx.shared.inventory.lock().unwrap() = Some(small);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);

    let told = settle(&mut fx.session);
    assert_eq!(
        told.len(),
        1,
        "both tries fail, the user hears once: {told:?}"
    );
}

#[test]
fn a_monitor_without_windows_leaves_no_evaluation_pending() {
    let mut fx = fixture();
    fx.write_layout("extending.js", EXTENDING_SCRIPT);
    fx.session.refresh_custom_layouts();
    fx.session
        .handle(Input::Action("select-custom-extending".into()))
        .result
        .unwrap();
    settle(&mut fx.session);

    let mut empty = snapshot();
    empty.windows.clear();
    empty.active_window = None;
    *fx.shared.inventory.lock().unwrap() = Some(empty);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);

    assert_eq!(settle(&mut fx.session), Vec::<String>::new());
}

const CHECK_SCRIPT: &str = r#"
function layout() {
    return {
        extends: "tall",
        getFrameAssignments: function(windows, screen, state, frames) {
            if (frames.length !== windows.length) throw new Error("missing native frames");
            var assignments = {};
            for (var i = 0; i < frames.length; i++) {
                assignments[frames[i].id] = frames[i].frame;
            }
            return assignments;
        }
    };
}
"#;

#[test]
fn check_accepts_tall_for_every_count_and_reports_a_real_script_error() {
    use tessera_pro::layout_cli::check_layout_file;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("derived.js");
    let evaluator: Arc<dyn LayoutEvaluator> = Arc::new(EngineEvaluator::new(Arc::default()));
    std::fs::write(&path, CHECK_SCRIPT).unwrap();
    let report = check_layout_file(&path, &evaluator);
    assert!(report.ok, "{:?}", report.errors);
    assert_eq!(report.checked_counts, (1..=8).collect::<Vec<_>>());

    let broken = CHECK_SCRIPT.replace(
        "return assignments;",
        "if (windows.length === 3) throw new Error('bad triple'); return assignments;",
    );
    std::fs::write(&path, broken).unwrap();
    let report = check_layout_file(&path, &evaluator);
    assert!(!report.ok);
    assert_eq!(report.errors.len(), 1, "{:?}", report.errors);
    assert!(report.errors[0].contains("window count 3"));
    assert!(report.errors[0].contains("bad triple"));
}

#[test]
fn watch_reloads_an_extending_script_after_an_edit() {
    use tessera_pro::layout_cli::watch_layout_once;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("derived.js");
    let evaluator: Arc<dyn LayoutEvaluator> = Arc::new(EngineEvaluator::new(Arc::default()));
    std::fs::write(
        &path,
        "function layout() { throw new Error('unfinished'); }",
    )
    .unwrap();
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_modified(std::time::SystemTime::UNIX_EPOCH)
        .unwrap();
    let mut modified = None;
    let mut reloads = 0;
    let mut poll = || {
        watch_layout_once(
            &path,
            &evaluator,
            &mut modified,
            &mut || {
                reloads += 1;
                Ok(())
            },
            false,
            &mut Vec::new(),
        )
        .unwrap()
    };
    assert!(poll());
    std::fs::write(&path, CHECK_SCRIPT).unwrap();
    assert!(poll());
    assert!(!poll());
    assert_eq!(reloads, 1);
}
