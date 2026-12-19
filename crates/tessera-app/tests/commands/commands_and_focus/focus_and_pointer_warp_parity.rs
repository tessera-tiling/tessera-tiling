// SPDX-License-Identifier: GPL-3.0-or-later
//! Deterministic parity coverage for directional/cycle focus, live
//! `mouse_follows_focus` pointer warping toggles, and `OperationResult::Partial`
//! handling on focus and pointer warp requests.

#[allow(unused_imports)]
use crate::commands_and_focus::common;
use common::{
    Driver, Factory, Fixture, Input, SCREEN_A, Shared, apply_change, capture_logs, focused, rect,
    single_output_snapshot, snapshot, warped, window,
};

use std::sync::Arc;

use tessera_app::wiring::App;
use tessera_backend::{
    BackendError, BackendFactory, BackendRegistry, DiagnosticCode, FocusOutcome, OperationResult,
    Probe, SessionDriver, Snapshot, WarpOutcome, WindowFocusRequest, WindowId,
};
use tessera_core::commands::{Command, Direction, ScreenTarget};
use tessera_ui::PreferencesChange;

fn three_window_single_output_inventory() -> Snapshot {
    single_output_snapshot(
        rect(0, 0, 1800, 900),
        vec![
            window(1, SCREEN_A, rect(0, 0, 600, 900)),
            window(2, SCREEN_A, rect(600, 0, 600, 900)),
            window(3, SCREEN_A, rect(1200, 0, 600, 900)),
        ],
        1,
    )
}

#[test]
fn directional_and_cycle_focus_dispatch_focus_and_warp_only_when_mouse_follows_focus_is_enabled() {
    // 1. With mouse_follows_focus enabled, cycle/directional/main focus
    //    actions dispatch both `focus:<id>` and `warp:<id>` to the newly focused window.
    let mut enabled = common::fixture_with(
        "layouts: [column]\nmouse-follows-focus: true\n",
        Some(three_window_single_output_inventory()),
    );

    enabled
        .session
        .handle(tessera_app::wiring::Input::Command(Command::Focus(
            Direction::Clockwise,
        )))
        .result
        .map(drop)
        .unwrap();
    let step1 = enabled.shared.take();
    assert_eq!(focused(&step1), vec![2]);
    assert_eq!(warped(&step1), vec![2]);
    let mut inv = three_window_single_output_inventory();
    inv.active_window = Some(WindowId::new(2));
    *enabled.shared.inventory.lock().unwrap() = Some(inv);
    enabled.tick();

    enabled
        .session
        .handle(tessera_app::wiring::Input::Command(Command::Focus(
            Direction::Right,
        )))
        .result
        .map(drop)
        .unwrap();
    let step2 = enabled.shared.take();
    assert_eq!(focused(&step2), vec![3]);
    assert_eq!(warped(&step2), vec![3]);
    let mut inv = three_window_single_output_inventory();
    inv.active_window = Some(WindowId::new(3));
    *enabled.shared.inventory.lock().unwrap() = Some(inv);
    enabled.tick();

    enabled
        .session
        .handle(tessera_app::wiring::Input::Command(Command::Focus(
            Direction::Left,
        )))
        .result
        .map(drop)
        .unwrap();
    let step3 = enabled.shared.take();
    assert_eq!(focused(&step3), vec![2]);
    assert_eq!(warped(&step3), vec![2]);
    let mut inv = three_window_single_output_inventory();
    inv.active_window = Some(WindowId::new(2));
    *enabled.shared.inventory.lock().unwrap() = Some(inv);
    enabled.tick();

    enabled
        .session
        .handle(tessera_app::wiring::Input::Command(Command::FocusMain))
        .result
        .map(drop)
        .unwrap();
    let step4 = enabled.shared.take();
    assert_eq!(focused(&step4), vec![1]);
    assert_eq!(warped(&step4), vec![1]);

    // 2. With mouse_follows_focus disabled, identical focus navigation dispatches
    //    `focus:<id>` without any `warp:<id>`.
    let mut disabled = common::fixture_with(
        "layouts: [column]\nmouse-follows-focus: false\n",
        Some(three_window_single_output_inventory()),
    );

    disabled
        .session
        .handle(tessera_app::wiring::Input::Command(Command::Focus(
            Direction::Clockwise,
        )))
        .result
        .map(drop)
        .unwrap();
    let mut inv = three_window_single_output_inventory();
    inv.active_window = Some(WindowId::new(2));
    *disabled.shared.inventory.lock().unwrap() = Some(inv);
    disabled.session.handle(Input::Tick).result.unwrap();
    disabled
        .session
        .handle(tessera_app::wiring::Input::Command(Command::Focus(
            Direction::Right,
        )))
        .result
        .map(drop)
        .unwrap();
    let mut inv = three_window_single_output_inventory();
    inv.active_window = Some(WindowId::new(3));
    *disabled.shared.inventory.lock().unwrap() = Some(inv);
    disabled.session.handle(Input::Tick).result.unwrap();
    disabled
        .session
        .handle(tessera_app::wiring::Input::Command(Command::Focus(
            Direction::CounterClockwise,
        )))
        .result
        .map(drop)
        .unwrap();
    let mut inv = three_window_single_output_inventory();
    inv.active_window = Some(WindowId::new(2));
    *disabled.shared.inventory.lock().unwrap() = Some(inv);
    disabled.session.handle(Input::Tick).result.unwrap();
    disabled
        .session
        .handle(tessera_app::wiring::Input::Command(Command::FocusMain))
        .result
        .map(drop)
        .unwrap();

    let entries = disabled.shared.take();
    assert_eq!(focused(&entries), vec![2, 3, 2, 1]);
    assert!(
        warped(&entries).is_empty(),
        "pointer must never warp when mouse_follows_focus is disabled: {entries:?}"
    );
}

#[test]
fn toggling_mouse_follows_focus_via_preferences_takes_effect_immediately_without_restart() {
    let mut fx = common::fixture_with(
        "layouts: [column]\nmouse-follows-focus: false\n",
        Some(snapshot()),
    );

    // Initially off: focusing window 2 and screen index 1 focuses without warping.
    fx.handle(tessera_app::wiring::Input::Command(Command::Focus(
        Direction::Clockwise,
    )))
    .map(drop)
    .unwrap();
    let mut inv = snapshot();
    inv.active_window = Some(WindowId::new(2));
    *fx.shared.inventory.lock().unwrap() = Some(inv);
    fx.session.handle(Input::Tick).result.unwrap();
    fx.handle(tessera_app::wiring::Input::Command(Command::FocusScreen(
        ScreenTarget::Index(1),
    )))
    .map(drop)
    .unwrap();
    let initial = fx.shared.take();
    assert_eq!(focused(&initial), vec![2, 3]);
    assert!(warped(&initial).is_empty());
    let mut inv = snapshot();
    inv.active_window = Some(WindowId::new(3));
    *fx.shared.inventory.lock().unwrap() = Some(inv);
    fx.session.handle(Input::Tick).result.unwrap();

    // Enable `mouse_follows_focus` live through PreferencesChange.
    let announcement = apply_change(
        &mut fx.session,
        PreferencesChange::SetMouseFollowsFocus(true),
    )
    .expect("enabling mouse_follows_focus via preferences succeeds");
    assert!(announcement.is_none());

    fx.handle(tessera_app::wiring::Input::Command(Command::FocusScreen(
        ScreenTarget::Index(0),
    )))
    .map(drop)
    .unwrap();
    let mut inv = snapshot();
    inv.active_window = Some(WindowId::new(2));
    *fx.shared.inventory.lock().unwrap() = Some(inv);
    fx.session.handle(Input::Tick).result.unwrap();
    fx.handle(tessera_app::wiring::Input::Command(Command::FocusMain))
        .map(drop)
        .unwrap();
    let after_enable = fx.shared.take();
    assert_eq!(focused(&after_enable), vec![2, 1]);
    assert_eq!(warped(&after_enable), vec![2, 1]);
    let mut inv = snapshot();
    inv.active_window = Some(WindowId::new(1));
    *fx.shared.inventory.lock().unwrap() = Some(inv);
    fx.session.handle(Input::Tick).result.unwrap();

    // Disable `mouse_follows_focus` live again without restarting the session.
    apply_change(
        &mut fx.session,
        PreferencesChange::SetMouseFollowsFocus(false),
    )
    .expect("disabling mouse_follows_focus via preferences succeeds");

    fx.handle(tessera_app::wiring::Input::Command(Command::Focus(
        Direction::Clockwise,
    )))
    .map(drop)
    .unwrap();
    let after_disable = fx.shared.take();
    assert_eq!(focused(&after_disable), vec![2]);
    assert!(
        warped(&after_disable).is_empty(),
        "disabling mouse_follows_focus must stop warping immediately: {after_disable:?}"
    );
}

/// A focus facet that answers every focus and warp with an unconfirmed result.
struct PartialFocus {
    shared: Arc<Shared>,
}

impl WindowFocusRequest for PartialFocus {
    fn focus(&self, window: WindowId) -> Result<OperationResult<FocusOutcome>, BackendError> {
        self.shared.record(format!("focus:{}", window.raw()));
        Ok(OperationResult::Partial {
            observed: None,
            detail: DiagnosticCode::IncompleteObservation,
        })
    }

    fn warp_pointer(&self, window: WindowId) -> Result<OperationResult<WarpOutcome>, BackendError> {
        self.shared.record(format!("warp:{}", window.raw()));
        Ok(OperationResult::Partial {
            observed: None,
            detail: DiagnosticCode::IncompleteObservation,
        })
    }
}

struct PartialFocusFactory {
    shared: Arc<Shared>,
}

impl BackendFactory for PartialFocusFactory {
    fn id(&self) -> tessera_backend::BackendSlug {
        tessera_backend::BackendSlug::new("xfwm4")
    }

    fn probe(&self) -> Probe {
        Factory(Arc::clone(&self.shared)).probe()
    }

    fn open(&self, _probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(
            common::Decorated::new(Box::new(Driver(Arc::clone(&self.shared))))
                .with_window_focus_request(Arc::new(PartialFocus {
                    shared: Arc::clone(&self.shared),
                })),
        ))
    }
}

#[test]
fn partial_focus_and_warp_pointer_results_are_non_fatal() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("tessera.yml");
    std::fs::write(&config, "layouts: [column]\nmouse-follows-focus: true\n").unwrap();

    let shared = Arc::new(Shared::default());
    *shared.inventory.lock().unwrap() = Some(three_window_single_output_inventory());

    let factory: &'static PartialFocusFactory = Box::leak(Box::new(PartialFocusFactory {
        shared: Arc::clone(&shared),
    }));
    let registry = BackendRegistry::new().register(factory);
    let (session, startup_diagnostics) =
        App::load_with_registry(config.clone(), "en", &registry).unwrap();
    assert!(startup_diagnostics.is_empty());
    shared.take();

    let mut fx = Fixture {
        session,
        shared,
        config,
        _dir: dir,
        feedback: Vec::new(),
    };

    // Unconfirmed (`OperationResult::Partial`) focus and pointer warp must not
    // abort the command or tick, and still proceed through the warp step.
    let (executed, log) = capture_logs("debug", || {
        fx.handle(tessera_app::wiring::Input::Command(Command::Focus(
            Direction::Clockwise,
        )))
        .map(drop)
    });
    executed.expect("partial focus/warp must not fail the focus command");
    // A warp the backend did not confirm is logged, not dropped.
    assert!(
        log.contains("WarpPointer") && log.contains("Partial"),
        "the unconfirmed warp must reach the log: {log:?}"
    );
    fx.session
        .handle(Input::Tick)
        .result
        .expect("tick after partial focus/warp must succeed");

    let entries = fx.shared.take();
    assert_eq!(focused(&entries), vec![2]);
    assert_eq!(warped(&entries), vec![2]);
}
