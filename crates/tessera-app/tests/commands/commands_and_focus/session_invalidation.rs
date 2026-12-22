// SPDX-License-Identifier: GPL-3.0-or-later
#[allow(unused_imports)]
use crate::commands_and_focus::common;
use common::*;

use std::sync::Arc;

use tessera_app::message_ids;
use tessera_app_test_support::{FakeContextProfiles, FakeWallClock};
use tessera_backend::{
    BackendEvent, GeometryOutcome, GeometryStatus, SessionInvalidation, ShortcutAction, WindowId,
};
use tessera_core::SessionEpoch;
use tessera_core::profiles::{Fact, LocalMinute, LocalTime, Weekday};
use tessera_ui::preferences::PreferencesChange;

fn push(fx: &Fixture, events: impl IntoIterator<Item = BackendEvent>) {
    fx.shared.events.lock().unwrap().extend(events);
}

fn invalidate(fx: &Fixture, reason: SessionInvalidation) {
    push(
        fx,
        [BackendEvent::SessionInvalidated {
            epoch: SessionEpoch::initial(),
            reason,
        }],
    );
}

fn snapshot_ready() -> BackendEvent {
    BackendEvent::SnapshotReady {
        epoch: SessionEpoch::initial(),
        sequence: 1,
    }
}

/// Runs one tick and returns the backend log it produced.
fn tick(fx: &mut Fixture) -> Vec<String> {
    fx.session.handle(Input::Tick).result.unwrap();
    fx.shared.take()
}

fn has(log: &[String], prefix: &str) -> bool {
    log.iter().any(|entry| entry.starts_with(prefix))
}

fn assert_suspended(log: &[String], context: &str) {
    assert!(
        !has(log, "geometry:"),
        "{context}: geometry dispatched while suspended: {log:?}"
    );
}

fn assert_resumed(log: &[String], context: &str) {
    assert!(
        has(log, "geometry:"),
        "{context}: tiling did not resume: {log:?}"
    );
}

fn resume(fx: &mut Fixture) -> Vec<String> {
    push(fx, [snapshot_ready()]);
    tick(fx)
}

#[test]
fn every_invalidation_reason_suspends_mutations_until_a_validated_snapshot_arrives() {
    for reason in [
        SessionInvalidation::SessionRestarted,
        SessionInvalidation::IntegrationLost,
        SessionInvalidation::EventLoss,
    ] {
        let mut fx = fixture_off_plan(CONFIG);
        let divergences_before = fx.session.divergences();
        invalidate(&fx, reason);
        push(
            &fx,
            [BackendEvent::GeometryReconciled(GeometryOutcome::new(
                WindowId::new(1),
                rect(0, 0, 500, 800),
                rect(100, 100, 400, 300),
                GeometryStatus::Clamped,
            ))],
        );

        for _ in 0..4 {
            let log = tick(&mut fx);
            assert_suspended(&log, &format!("{reason:?}"));
            assert_eq!(
                fx.session.divergences(),
                divergences_before,
                "reason {reason:?}: stale geometry outcome changed pending-frame state"
            );
        }

        let resumed = resume(&mut fx);
        assert_resumed(
            &resumed,
            &format!("reason {reason:?} failed to resume tiling after SnapshotReady"),
        );
    }
}

#[test]
fn invalidation_is_applied_when_keyboard_reregistration_fails() {
    let mut fx = fixture_off_plan(CONFIG);
    *fx.shared.faults.fail_shortcut_register.lock().unwrap() = true;
    push(&fx, [BackendEvent::KeyboardLayoutChanged]);
    invalidate(&fx, SessionInvalidation::IntegrationLost);

    assert_suspended(&tick(&mut fx), "same-batch invalidation");
    assert_suspended(&tick(&mut fx), "empty tick");

    let resumed = resume(&mut fx);
    assert_resumed(&resumed, "validated snapshot");
}

#[test]
fn a_failing_tick_tail_is_returned_when_keyboard_reregistration_fails() {
    let mut fx = fixture(CONFIG);
    *fx.shared.faults.fail_shortcut_register.lock().unwrap() = true;
    // The tick's tail fails too: the new window's frame request meets a
    // lost connection in this same tick.
    *fx.shared.faults.fail_geometry_connection.lock().unwrap() = true;
    let mut inventory = snapshot();
    inventory
        .windows
        .push(window(4, SCREEN_A, rect(20, 20, 600, 600)));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    push(
        &fx,
        [
            BackendEvent::KeyboardLayoutChanged,
            BackendEvent::WindowAppeared(WindowId::new(4)),
        ],
    );

    let error = fx.session.handle(Input::Tick).result.unwrap_err();
    assert_eq!(error.message_id(), message_ids::OPERATION_REQUEST_FAILED);
    assert!(
        error.detail().unwrap().contains("mock connection lost"),
        "the tail geometry failure is returned since keyboard reregister failure does not fail tick: {:?}",
        error.detail()
    );
}

/// A permission change re-opens the backend instead of waiting for a
/// `SnapshotReady` the adapter never sends: the new session reports its own
/// capabilities and tiling resumes.
#[test]
fn a_permission_change_reopens_the_backend_and_resumes_tiling() {
    for reason in [
        SessionInvalidation::PermissionRevoked,
        SessionInvalidation::PermissionGranted,
    ] {
        let mut fx = fixture_off_plan(CONFIG);
        invalidate(&fx, reason);
        tick(&mut fx);
        let log = tick(&mut fx);
        assert_resumed(&log, &format!("{reason:?}"));
    }
}

/// The re-opened backend starts with no grab: a started controller registers
/// its configured shortcuts on it again, and a session that never started (the
/// preferences window) grabs nothing.
#[test]
fn a_reopened_backend_gets_the_started_controllers_shortcuts_again() {
    let registrations = |fx: &Fixture| fx.shared.shortcut_registrations.lock().unwrap().clone();
    let reopen_on_tick = |fx: &mut Fixture| {
        invalidate(fx, SessionInvalidation::PermissionGranted);
        tick(fx);
    };

    let mut started = fixture_off_plan(CONFIG);
    start_shortcuts(&mut started.session).expect("the start registers the shortcuts");
    let at_start = registrations(&started);
    assert_eq!(at_start.len(), 1, "one registration at start");
    assert!(!at_start[0].is_empty(), "the configuration has shortcuts");
    reopen_on_tick(&mut started);
    assert_eq!(
        registrations(&started),
        vec![at_start[0].clone(), at_start[0].clone()],
        "the re-opened backend was asked for the same bindings"
    );

    let mut never_started = fixture_off_plan(CONFIG);
    reopen_on_tick(&mut never_started);
    assert!(
        registrations(&never_started).is_empty(),
        "a session that never started grabs no key"
    );
}

#[test]
fn batch_event_ordering_determines_session_validity() {
    let reason = SessionInvalidation::SessionRestarted;
    let mut recovers = fixture_off_plan(CONFIG);
    invalidate(&recovers, reason);
    push(&recovers, [snapshot_ready()]);
    assert_resumed(
        &tick(&mut recovers),
        "SnapshotReady after SessionInvalidated",
    );

    let mut stays_invalid = fixture_off_plan(CONFIG);
    push(&stays_invalid, [snapshot_ready()]);
    invalidate(&stays_invalid, reason);
    assert_suspended(&tick(&mut stays_invalid), "trailing SessionInvalidated");
}

#[test]
fn pointer_entry_during_invalidation_does_not_dispatch_focus() {
    let mut fx = fixture_off_plan("focus_follows_mouse: true\nlayouts:\n  - tall\n");
    invalidate(&fx, SessionInvalidation::IntegrationLost);
    push(&fx, [BackendEvent::PointerEntered(WindowId::new(2))]);
    let log = tick(&mut fx);
    assert!(
        !has(&log, "focus:"),
        "focus request dispatched to invalidated backend: {log:?}"
    );
    assert_suspended(&log, "pointer entry");
}

#[test]
fn recovery_reconciles_changed_inventory_gracefully() {
    let mut fx = fixture_off_plan(CONFIG);
    invalidate(&fx, SessionInvalidation::SessionRestarted);
    assert!(!has(&tick(&mut fx), "geometry:"));

    // While invalidated, backend inventory changes: window 2 removed, window 4 added off-plan.
    let mut updated_inventory = snapshot();
    updated_inventory.windows = vec![
        window(1, SCREEN_A, off_plan_frame()),
        window(4, SCREEN_A, off_plan_frame()),
        window(3, SCREEN_B, off_plan_frame()),
    ];
    *fx.shared.inventory.lock().unwrap() = Some(updated_inventory);

    let log = resume(&mut fx);
    assert!(
        has(&log, "geometry:1:"),
        "window 1 was not retiled: {log:?}"
    );
    assert!(
        has(&log, "geometry:4:"),
        "new window 4 was not tiled: {log:?}"
    );
    assert!(
        !has(&log, "geometry:2:"),
        "stale window 2 was tiled unexpectedly: {log:?}"
    );
}

fn hide_geometry(fx: &Fixture, hidden: bool) {
    *fx.shared.faults.hide_geometry_request.lock().unwrap() = hidden;
    *fx.shared.faults.hide_geometry_submit.lock().unwrap() = hidden;
}

/// The inputs that project the configuration again.
const PROJECTIONS: [&str; 3] = ["reload", "profile switch", "layout reset"];

const WITH_A_PROFILE: &str = "layouts:\n  - tall\n  - wide\nprofiles:\n  - name: evening\n    \
     when:\n      time: { days: [mon], from: \"18:00\", to: \"23:00\" }\n    \
     set:\n      layouts: [wide]\n";

/// A Pro session at noon on [`WITH_A_PROFILE`]; the evening of the clock switches the profile.
fn projecting_fixture() -> (Fixture, Arc<FakeWallClock>) {
    let mut fx = fixture_off_plan(WITH_A_PROFILE);
    let clock = Arc::new(FakeWallClock::default());
    clock.set(monday(12));
    fx.session
        .install_context_profiles(Box::new(FakeContextProfiles::new(clock.clone())));
    fx.session.with_feature_access(tessera_app::uniform_state(
        tessera_ui::extension::FeatureGate::Available,
    ));
    (fx, clock)
}

fn monday(hour: u8) -> Fact<LocalTime> {
    Fact::Known(LocalTime {
        day: Weekday::Mon,
        minute: LocalMinute::from_hm(hour, 0).unwrap(),
    })
}

/// Loses the integration with the operations it served, projects the configuration again while
/// it is gone, and brings it back with one more window.
fn return_after_a_projection_in_the_gap(
    fx: &mut Fixture,
    clock: &FakeWallClock,
    projection: &str,
) -> Vec<String> {
    hide_geometry(fx, true);
    invalidate(fx, SessionInvalidation::IntegrationLost);
    assert_suspended(&tick(fx), "the integration is gone");
    let projected = match projection {
        "reload" => fx.session.handle(Input::Reload),
        "layout reset" => fx
            .session
            .handle(Input::Preferences(PreferencesChange::ResetLayouts)),
        _ => {
            clock.set(monday(19));
            fx.session.handle(Input::Tick)
        }
    };
    projected.result.unwrap();
    assert_eq!(
        fx.session.active_profile().is_some(),
        projection == "profile switch",
        "{projection}"
    );
    assert_suspended(&fx.shared.take(), projection);

    hide_geometry(fx, false);
    let mut inventory = snapshot();
    inventory
        .windows
        .push(window(4, SCREEN_A, off_plan_frame()));
    *fx.shared.inventory.lock().unwrap() = Some(inventory);
    push(fx, [BackendEvent::WindowAppeared(WindowId::new(4))]);
    resume(fx)
}

#[test]
fn a_configuration_projected_while_the_integration_is_gone_does_not_stop_tiling() {
    let mut stopped = Vec::new();
    for projection in PROJECTIONS {
        let (mut fx, clock) = projecting_fixture();
        let returned = return_after_a_projection_in_the_gap(&mut fx, &clock, projection);
        push(
            &fx,
            [BackendEvent::ShortcutTriggered(
                ShortcutAction::CycleLayoutForward,
            )],
        );
        let shortcut = tick(&mut fx);
        if !has(&returned, "geometry:4:") || !has(&shortcut, "geometry:") {
            stopped.push(projection);
        }
    }
    assert_eq!(stopped, Vec::<&str>::new(), "tiling stopped after these");
}

#[test]
fn tiling_the_user_turned_off_stays_off_when_the_integration_returns() {
    for projection in PROJECTIONS {
        for off_in_the_gap in [false, true] {
            let (mut fx, clock) = projecting_fixture();
            if off_in_the_gap {
                invalidate(&fx, SessionInvalidation::IntegrationLost);
                tick(&mut fx);
            }
            fx.session
                .handle(Input::Command(tessera_core::Command::DisableTiling))
                .result
                .unwrap();
            fx.shared.take();

            let log = return_after_a_projection_in_the_gap(&mut fx, &clock, projection);
            assert_suspended(&log, projection);
            assert!(!fx.session.state().policy.tiling_enabled, "{projection}");
        }
    }
}
