// SPDX-License-Identifier: GPL-3.0-or-later
//! An `open-fullscreen` rule takes the real fullscreen path when the backend
//! reports the capability, and records the typed refusal (never a silent
//! maximize) when the capability is absent.

use crate::commands_and_focus::common;
use common::driver_decorators::FailingFactory;
use common::*;

use std::sync::Arc;

use tessera_app::wiring::{observation_stage_message_id, preferences_model};
use tessera_backend::facets::{RequestStatus, WindowFullscreen, WindowStateOutcome};
use tessera_backend::operation::SystemClock;
use tessera_backend::{
    BackendError, BackendEvent, BackendFactory, OperationResult, Probe, SessionDriver, WindowId,
};

/// Whitelist: only the listed windows tile. `Gimp` opens fullscreen, `Other`
/// tiles normally so the fullscreen frame is distinguishable from a tile.
const CONFIG: &str = "layouts:\n  - tall\n  - wide\nfloating-is-blacklist: false\nfloating:\n  - id: Gimp\n    open-fullscreen: true\n  - id: Other\n";

/// Gives `window` the class `class`, so the whitelist rules name it.
fn set_class(fx: &Fixture, window: WindowId, class: &str) {
    fx.shared.metadata.lock().unwrap().insert(
        window,
        tessera_backend::facets::WindowMetadata {
            title: "Window".into(),
            instance: class.to_ascii_lowercase(),
            class: class.into(),
            ..Default::default()
        },
    );
}

/// The window-metadata failure details of `session`: the shared fake lists no
/// metadata, so unrelated windows report here too and the tests filter them.
fn metadata_failure_details(session: &tessera_app::wiring::App) -> Vec<String> {
    let summary = preferences_model(session)
        .debug
        .diagnostic_summary
        .expect("the session reports a diagnostic summary");
    let stage = observation_stage_message_id(tessera_backend::ObservationStage::WindowMetadata);
    summary
        .observation_failures
        .iter()
        .filter(|failure| failure.message_id == stage)
        .filter_map(|failure| {
            failure
                .args
                .iter()
                .find_map(|(name, value)| (*name == "detail").then(|| value.as_str().to_owned()))
        })
        .collect()
}

/// Settles the session with window 2 tiled, then opens a `Gimp` window: rules
/// apply to windows that appear after the first observation.
fn open_matching_window(fx: &mut Fixture) {
    set_class(fx, WindowId::new(2), "Other");
    let _ = fx.tick();
    let mut inventory = fx.shared.inventory.lock().unwrap().clone().unwrap();
    inventory
        .windows
        .push(window(100, SCREEN_A, rect(250, 0, 750, 800)));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    set_class(fx, WindowId::new(100), "Gimp");
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(100)));
    let _ = fx.tick();
}

#[test]
fn open_fullscreen_rule_zooms_through_the_fullscreen_path_when_capable() {
    let (fx, _fullscreen) = rule_placed_fullscreen();

    assert_eq!(
        fx.session.state().zoomed_window,
        Some(WindowId::new(100)),
        "the matching window takes the Fullscreen path"
    );
    let placements = fx
        .session
        .state()
        .placements_for_output(tessera_core::model::OutputId::new(0))
        .expect("output has placements");
    assert_eq!(
        placements.len(),
        1,
        "the zoomed window covers the output alone: {placements:?}"
    );
    assert!(
        metadata_failure_details(&fx.session)
            .iter()
            .all(|detail| !detail.contains("window_fullscreen")),
        "no fullscreen refusal is recorded when capable"
    );
}

#[test]
fn open_fullscreen_rule_refuses_without_the_capability_and_keeps_tiling() {
    let shared = Arc::new(Shared::default());
    let factory: &'static FailingFactory = Box::leak(Box::new(
        FailingFactory::new(Arc::clone(&shared)).without_fullscreen(),
    ));
    let mut fx = load_fixture_in(
        tempfile::tempdir().unwrap(),
        CONFIG,
        Some(snapshot()),
        shared,
        factory,
        "en",
    );
    open_matching_window(&mut fx);

    assert_eq!(
        fx.session.state().zoomed_window,
        None,
        "without the capability nothing zooms: no silent maximize"
    );
    let details = metadata_failure_details(&fx.session);
    assert!(
        details
            .iter()
            .any(|detail| detail.contains("window_fullscreen")
                && detail.contains("capability-unavailable")),
        "the typed refusal names the missing capability: {details:?}"
    );
    let placements = fx
        .session
        .state()
        .placements_for_output(tessera_core::model::OutputId::new(0))
        .expect("output has placements");
    let tiled = placements
        .iter()
        .find(|placement| placement.window == WindowId::new(100))
        .expect("the window keeps a tile");
    assert!(
        tiled.frame.width() < 1000,
        "the window keeps its tall tile instead of maximizing: {placements:?}"
    );
}

/// The zoom the rule takes on a Real backend passes through the fullscreen
/// facet: entering places the OS mode, a retile while fullscreen sends no
/// frame, and unzooming restores the decorated tile.
struct RecordingFullscreen {
    delayed_exit: std::sync::Mutex<Option<WindowId>>,
    calls: std::sync::Mutex<Vec<(WindowId, bool)>>,
    entered: std::sync::Mutex<std::collections::HashSet<WindowId>>,
}

impl WindowFullscreen for RecordingFullscreen {
    fn set_fullscreen(
        &self,
        window: WindowId,
        fullscreen: bool,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError> {
        self.calls.lock().unwrap().push((window, fullscreen));
        if fullscreen {
            self.entered.lock().unwrap().insert(window);
        } else {
            self.entered.lock().unwrap().remove(&window);
        }
        Ok(OperationResult::applied(
            WindowStateOutcome {
                window,
                status: RequestStatus::Executed,
            },
            &SystemClock,
        ))
    }
}

struct RealFullscreenFactory {
    shared: Arc<Shared>,
    fullscreen: Arc<RecordingFullscreen>,
}

impl BackendFactory for RealFullscreenFactory {
    fn id(&self) -> tessera_backend::BackendSlug {
        tessera_backend::BackendSlug::new("xfwm4")
    }

    fn probe(&self) -> Probe {
        Factory(Arc::clone(&self.shared)).probe()
    }

    fn open(&self, _probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        let entered = Arc::clone(&self.fullscreen);
        Ok(Box::new(
            common::Decorated::new(Box::new(Driver(Arc::clone(&self.shared))))
                .with_window_fullscreen(Arc::clone(&self.fullscreen) as Arc<dyn WindowFullscreen>)
                .on_snapshot(move |inner| {
                    let mut snapshot = inner.snapshot()?;
                    let late = entered.delayed_exit.lock().unwrap().take();
                    let entered = entered.entered.lock().unwrap();
                    for info in &mut snapshot.windows {
                        if entered.contains(&info.window) || late == Some(info.window) {
                            info.state.fullscreen = tessera_core::observed::Observed::Known(true);
                            info.state.maximized = tessera_core::observed::Observed::Known(false);
                        }
                    }
                    Ok(snapshot)
                }),
        ))
    }
}

#[test]
fn rule_zoom_places_and_leaves_real_fullscreen_through_the_facet() {
    let shared = Arc::new(Shared::default());
    let fullscreen = Arc::new(RecordingFullscreen {
        delayed_exit: Default::default(),
        calls: std::sync::Mutex::new(Vec::new()),
        entered: std::sync::Mutex::new(std::collections::HashSet::new()),
    });
    let factory: &'static RealFullscreenFactory = Box::leak(Box::new(RealFullscreenFactory {
        shared: Arc::clone(&shared),
        fullscreen: Arc::clone(&fullscreen),
    }));
    let mut fx = load_fixture_in(
        tempfile::tempdir().unwrap(),
        CONFIG,
        Some(snapshot()),
        shared,
        factory,
        "en",
    );
    open_matching_window(&mut fx);

    assert_eq!(
        *fullscreen.calls.lock().unwrap(),
        vec![(WindowId::new(100), true)],
        "the rule zoom enters the OS mode through the facet"
    );

    // A new window retiles while 100 is fullscreen: no frame is re-sent, the
    // mode holds, and the other windows tile around the owned output.
    let mut inventory = fx.shared.inventory.lock().unwrap().clone().unwrap();
    inventory
        .windows
        .push(window(101, SCREEN_A, rect(750, 0, 1250, 800)));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    set_class(&fx, WindowId::new(101), "Other");
    let _ = fx.tick();
    assert_eq!(
        *fullscreen.calls.lock().unwrap(),
        vec![(WindowId::new(100), true)],
        "a retile while fullscreen sends no frame and keeps the mode"
    );

    // Toggling the zoomed window unzooms 100: it leaves the mode and tiles again.
    fx.handle(Input::Action("toggle-zoom-focused".into()))
        .unwrap();
    let _ = fx.tick();
    assert_eq!(
        *fullscreen.calls.lock().unwrap(),
        vec![(WindowId::new(100), true), (WindowId::new(100), false),],
        "unzooming leaves the OS mode through the facet"
    );
    let placements = fx
        .session
        .state()
        .placements_for_output(tessera_core::model::OutputId::new(0))
        .expect("output has placements");
    assert!(
        placements
            .iter()
            .any(|placement| placement.window == WindowId::new(100)),
        "after leaving, the window is back in the plan: {placements:?}"
    );
}

/// Whether window `id` holds a slot in the output's plan.
fn is_planned(fx: &Fixture, id: u64) -> bool {
    fx.session
        .state()
        .placements_for_output(tessera_core::model::OutputId::new(0))
        .is_ok_and(|placements| placements.iter().any(|p| p.window == WindowId::new(id)))
}

/// The OS reports `window` in (or out of) fullscreen, as the green button on macOS or F11 does.
fn report_os_fullscreen(fx: &Fixture, fullscreen: &RecordingFullscreen, id: u64, on: bool) {
    let window = WindowId::new(id);
    if on {
        fullscreen.entered.lock().unwrap().insert(window);
    } else {
        fullscreen.entered.lock().unwrap().remove(&window);
    }
    let mut events = fx.shared.events.lock().unwrap();
    events.push(BackendEvent::WindowStateChanged {
        window,
        state: tessera_backend::facets::WindowState {
            fullscreen: tessera_core::observed::Observed::Known(on),
            ..tessera_backend_test_support::ordinary()
        },
    });
    // macOS moves a native-fullscreen window to its own Space: a Space change follows.
    events.push(BackendEvent::WorkspaceChanged(
        tessera_core::WorkspaceId::SINGLE,
    ));
}

#[test]
fn a_fullscreen_the_user_entered_is_left_alone_and_tiles_again_when_it_ends() {
    let shared = Arc::new(Shared::default());
    let fullscreen = Arc::new(RecordingFullscreen {
        delayed_exit: Default::default(),
        calls: std::sync::Mutex::new(Vec::new()),
        entered: std::sync::Mutex::new(std::collections::HashSet::new()),
    });
    let factory: &'static RealFullscreenFactory = Box::leak(Box::new(RealFullscreenFactory {
        shared: Arc::clone(&shared),
        fullscreen: Arc::clone(&fullscreen),
    }));
    let mut fx = load_fixture_in(
        tempfile::tempdir().unwrap(),
        CONFIG,
        Some(snapshot()),
        shared,
        factory,
        "en",
    );
    set_class(&fx, WindowId::new(2), "Other");
    let _ = fx.tick();
    assert!(is_planned(&fx, 2), "window 2 tiles before the user acts");

    report_os_fullscreen(&fx, &fullscreen, 2, true);
    let _ = fx.tick();
    let _ = fx.tick();
    assert_eq!(
        *fullscreen.calls.lock().unwrap(),
        vec![],
        "a fullscreen Tessera did not place is never exited"
    );
    assert!(
        fullscreen
            .entered
            .lock()
            .unwrap()
            .contains(&WindowId::new(2)),
        "the window keeps the OS fullscreen the user gave it"
    );
    assert!(!is_planned(&fx, 2), "the fullscreen window holds no tile");

    report_os_fullscreen(&fx, &fullscreen, 2, false);
    let _ = fx.tick();
    assert!(
        is_planned(&fx, 2),
        "leaving fullscreen tiles the window again"
    );
    assert_eq!(*fullscreen.calls.lock().unwrap(), vec![]);
}

/// A session over [`RealFullscreenFactory`] with `Gimp` window 100 zoomed into
/// the OS fullscreen by the rule.
fn rule_placed_fullscreen() -> (Fixture, Arc<RecordingFullscreen>) {
    let shared = Arc::new(Shared::default());
    let fullscreen = Arc::new(RecordingFullscreen {
        delayed_exit: Default::default(),
        calls: std::sync::Mutex::new(Vec::new()),
        entered: std::sync::Mutex::new(std::collections::HashSet::new()),
    });
    let factory: &'static RealFullscreenFactory = Box::leak(Box::new(RealFullscreenFactory {
        shared: Arc::clone(&shared),
        fullscreen: Arc::clone(&fullscreen),
    }));
    let mut fx = load_fixture_in(
        tempfile::tempdir().unwrap(),
        CONFIG,
        Some(snapshot()),
        shared,
        factory,
        "en",
    );
    open_matching_window(&mut fx);
    assert_eq!(
        *fullscreen.calls.lock().unwrap(),
        vec![(WindowId::new(100), true)],
        "precondition: the rule placed the OS fullscreen"
    );
    (fx, fullscreen)
}

#[test]
fn a_fullscreen_tessera_placed_is_exited_once_even_if_the_os_still_reports_it() {
    let (mut fx, fullscreen) = rule_placed_fullscreen();

    fx.handle(Input::Action("toggle-zoom-focused".into()))
        .unwrap();
    let _ = fx.tick();
    // The OS is late: it still reports window 100 fullscreen after the exit.
    report_os_fullscreen(&fx, &fullscreen, 100, true);
    for _ in 0..3 {
        let _ = fx.tick();
        fx.handle(Input::Action("cycle-layout".into())).unwrap();
    }

    assert_eq!(
        *fullscreen.calls.lock().unwrap(),
        vec![(WindowId::new(100), true), (WindowId::new(100), false)],
        "the fullscreen Tessera placed is exited once, then it is the user's"
    );
}

#[test]
fn a_new_window_reusing_the_id_of_a_placed_fullscreen_is_never_exited() {
    let (mut fx, fullscreen) = rule_placed_fullscreen();

    // Window 100 closes while in the fullscreen Tessera placed.
    fullscreen
        .entered
        .lock()
        .unwrap()
        .remove(&WindowId::new(100));
    let mut inventory = fx.shared.inventory.lock().unwrap().clone().unwrap();
    inventory
        .windows
        .retain(|info| info.window != WindowId::new(100));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowDisappeared(WindowId::new(100)));
    let _ = fx.tick();
    assert!(
        fx.session.state().window(WindowId::new(100)).is_none(),
        "precondition: the session forgot the closed window"
    );
    assert_eq!(fx.session.state().zoomed_window, None);

    // A new window gets the same id, tiles, and the user makes it fullscreen.
    let mut inventory = fx.shared.inventory.lock().unwrap().clone().unwrap();
    inventory
        .windows
        .push(window(100, SCREEN_A, rect(250, 0, 750, 800)));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    set_class(&fx, WindowId::new(100), "Other");
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(100)));
    let _ = fx.tick();
    report_os_fullscreen(&fx, &fullscreen, 100, true);
    for _ in 0..3 {
        let _ = fx.tick();
        fx.handle(Input::Action("cycle-layout".into())).unwrap();
    }

    assert_eq!(
        *fullscreen.calls.lock().unwrap(),
        vec![(WindowId::new(100), true)],
        "the record left with the closed window: the user's fullscreen stays"
    );
    assert!(
        fullscreen
            .entered
            .lock()
            .unwrap()
            .contains(&WindowId::new(100))
    );
}

/// A window the user (or the window itself) put in fullscreen is not
/// Tessera's to take out of it: a retile on its output sends no leave.
#[test]
fn a_foreign_fullscreen_window_is_never_taken_out_of_the_mode_by_a_retile() {
    let shared = Arc::new(Shared::default());
    let fullscreen = Arc::new(RecordingFullscreen {
        delayed_exit: Default::default(),
        calls: std::sync::Mutex::new(Vec::new()),
        entered: std::sync::Mutex::new(std::collections::HashSet::new()),
    });
    let factory: &'static RealFullscreenFactory = Box::leak(Box::new(RealFullscreenFactory {
        shared: Arc::clone(&shared),
        fullscreen: Arc::clone(&fullscreen),
    }));
    let mut fx = load_fixture_in(
        tempfile::tempdir().unwrap(),
        CONFIG,
        Some(snapshot()),
        shared,
        factory,
        "en",
    );
    set_class(&fx, WindowId::new(2), "Other");
    let _ = fx.tick();

    // The window enters fullscreen on its own, then another window forces a retile.
    fullscreen.entered.lock().unwrap().insert(WindowId::new(2));
    let mut inventory = fx.shared.inventory.lock().unwrap().clone().unwrap();
    inventory
        .windows
        .push(window(101, SCREEN_A, rect(750, 0, 1250, 800)));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    set_class(&fx, WindowId::new(101), "Other");
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::WindowAppeared(WindowId::new(101)));
    let _ = fx.tick();
    let _ = fx.tick();

    assert_eq!(
        *fullscreen.calls.lock().unwrap(),
        vec![],
        "the daemon sent no fullscreen request for a window it did not place"
    );
}

#[test]
fn put_windows_back_waits_at_quit_for_the_last_fullscreen_snapshot() {
    let (mut fx, fullscreen) = rule_placed_fullscreen();
    let id = WindowId::new(100);
    *fx.shared.apply_frames.lock().unwrap() = true;
    *fullscreen.delayed_exit.lock().unwrap() = Some(id);
    fx.shared
        .inventory
        .lock()
        .unwrap()
        .as_mut()
        .unwrap()
        .windows
        .iter_mut()
        .find(|w| w.window == id)
        .unwrap()
        .frame = rect(1, 1, 600, 450);
    fx.handle(Input::Shutdown).unwrap();
    assert_eq!(fullscreen.calls.lock().unwrap().last(), Some(&(id, false)));
    assert_eq!(
        fx.shared
            .inventory
            .lock()
            .unwrap()
            .as_ref()
            .unwrap()
            .window(id)
            .unwrap()
            .frame,
        rect(250, 0, 750, 800)
    );
}
