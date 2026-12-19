// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Contract tests for the asynchronous keymap re-registration of the X11 hotkeys: a keymap change
//! re-registers the shortcuts without blocking the tick, reads the xfconf inventory in a worker
//! thread, coalesces bursts, and is cancelled by `register` and `unregister`. One test holds one
//! scenario.

use crate::common;

use common::ctrl_alt_shift;

use std::sync::{Arc, MutexGuard};
use std::time::{Duration, Instant};

use tessera_backend::facets::{
    GlobalHotkeyRegister, GlobalHotkeyUnregister, HotkeyRegisterOutcome,
};
use tessera_backend::{BackendError, KeyBinding, OperationResult, ShortcutAction};
use tessera_backend_test_support::{FakeClock, QueryHook};
use tessera_backend_x11::TracedSession;

/// The inventory line that makes the chord of `key` collide.
fn xfce_shortcut_on(key: &str) -> String {
    format!("/commands/custom/<Primary><Alt><Shift>{key} custom_app\n")
}

fn assert_pending(result: &OperationResult<HotkeyRegisterOutcome>) {
    assert!(
        matches!(result, OperationResult::PendingConfirmation { .. }),
        "the registration must answer PendingConfirmation while the worker runs, got: {result:?}"
    );
}

/// The collisions of an `Applied` answer; panics on any other.
fn applied_collisions(
    result: Result<OperationResult<HotkeyRegisterOutcome>, BackendError>,
) -> Vec<KeyBinding> {
    match result.expect("poll outcome") {
        OperationResult::Applied { observed, .. } => observed
            .collisions()
            .iter()
            .map(|collision| collision.binding.clone())
            .collect(),
        other => panic!("expected Applied outcome, got: {other:?}"),
    }
}

/// A live traced session under the profile that has the session bus xfconf-query needs.
struct Scene {
    session: TracedSession,
    hook: Arc<QueryHook>,
    _live: MutexGuard<'static, ()>,
}

impl Scene {
    fn open(test: &str) -> Option<Self> {
        if !common::require_profile(test, &["all"]) {
            return None;
        }
        let live = common::live_or_unrun()?;
        let hook = Arc::new(QueryHook::new());
        let session = tessera_backend_x11::open_session_with_options(
            common::options_with_query_hook(Arc::new(FakeClock::new()), &hook),
        )
        .expect("must open live traced session under the x11 test profile");
        Some(Self {
            session,
            hook,
            _live: live,
        })
    }

    fn register_facet(&self) -> &dyn GlobalHotkeyRegister {
        self.session
            .driver()
            .hotkey_register()
            .expect("hotkey_register facet")
    }

    fn unregister_facet(&self) -> &dyn GlobalHotkeyUnregister {
        self.session
            .driver()
            .hotkey_unregister()
            .expect("hotkey_unregister facet")
    }

    fn reregister(&self, binding: &KeyBinding) -> OperationResult<HotkeyRegisterOutcome> {
        self.register_facet()
            .reregister_keymap(std::slice::from_ref(binding))
            .expect("reregister succeeds")
    }

    fn register(&self, binding: &KeyBinding) -> OperationResult<HotkeyRegisterOutcome> {
        self.register_facet()
            .register(std::slice::from_ref(binding))
            .expect("register succeeds")
    }

    /// Drives the driver until the registration answers, successfully or not.
    fn await_outcome(&self) -> Result<OperationResult<HotkeyRegisterOutcome>, BackendError> {
        let deadline = Instant::now() + common::DEADLINE;
        loop {
            self.session
                .driver()
                .tick()
                .expect("tick applies pending grabs");
            if let Some(result) = self.register_facet().poll_reregister_keymap()? {
                return Ok(result);
            }
            assert!(
                Instant::now() < deadline,
                "worker did not publish its outcome"
            );
            std::thread::sleep(common::POLL);
        }
    }

    /// Waits until `completions` xfconf queries have ended, then lets the driver tick once.
    fn tick_after_completions(&self, completions: usize) {
        let deadline = Instant::now() + common::DEADLINE;
        while self.hook.completions() < completions && Instant::now() < deadline {
            std::thread::sleep(common::POLL);
        }
        let _ = self.session.driver().tick();
    }

    /// One burst of keymap changes, one per key, each answered `PendingConfirmation`.
    /// Returns the collisions of the single outcome the burst publishes and the queries it cost.
    fn run_burst(&self, keys: &[&str]) -> (Vec<KeyBinding>, usize) {
        let last = keys[keys.len() - 1];
        self.hook.reset();
        // 500ms keeps a burst inside the first query window on a loaded runner; a
        // slower burst would only add queries, never misapply a layout.
        self.hook.set_delay(Duration::from_millis(500));
        // Only the LAST layout's chord is occupied: a collision on it proves the
        // applied outcome came from the last reregister_keymap call.
        self.hook.set_override(Some(xfce_shortcut_on(last)));

        for key in keys {
            let layout = ctrl_alt_shift(key, ShortcutAction::CycleLayoutForward);
            assert_pending(&self.reregister(&layout));
        }

        let collisions = applied_collisions(self.await_outcome());
        let queries = self.hook.calls();
        self.hook.set_delay(Duration::ZERO);
        self.hook.set_override(None);
        (collisions, queries)
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn register_does_not_wait_for_the_inventory() {
    let Some(scene) = Scene::open("register_does_not_wait_for_the_inventory") else {
        return;
    };
    scene.hook.reset();
    scene.hook.set_override(None);
    scene.hook.set_delay(Duration::from_millis(200));

    let start = Instant::now();
    let result = scene.register(&ctrl_alt_shift("F12", ShortcutAction::CycleLayoutForward));
    let elapsed = start.elapsed();

    assert_pending(&result);
    assert!(
        elapsed < Duration::from_millis(100),
        "register must not wait for the inventory ({elapsed:?})"
    );

    let confirmed = scene.await_outcome().expect("register confirmation");
    scene.hook.set_delay(Duration::ZERO);
    assert!(
        matches!(confirmed, OperationResult::Applied { .. }),
        "the registration must confirm as applied, got {confirmed:?}"
    );
    assert_eq!(scene.hook.calls(), 1, "the inventory is read exactly once");
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn keymap_reregistration_does_not_block_the_tick() {
    let Some(scene) = Scene::open("keymap_reregistration_does_not_block_the_tick") else {
        return;
    };
    let b1 = ctrl_alt_shift("F12", ShortcutAction::CycleLayoutForward);
    scene.register(&b1);
    // A 200ms delay proves non-blocking execution.
    scene.hook.set_delay(Duration::from_millis(200));

    let start = Instant::now();
    let result = scene.reregister(&b1);
    let elapsed = start.elapsed();

    assert_pending(&result);
    assert!(
        elapsed < Duration::from_millis(100),
        "keymap reregistration must not block ({elapsed:?})"
    );
    // Let the worker finish so it does not leak into the next test.
    scene.await_outcome().expect("poll outcome");
    scene.hook.set_delay(Duration::ZERO);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn keymap_reregistration_ends_applied() {
    let Some(scene) = Scene::open("keymap_reregistration_ends_applied") else {
        return;
    };
    let b1 = ctrl_alt_shift("F12", ShortcutAction::CycleLayoutForward);
    scene.register(&b1);
    assert_pending(&scene.reregister(&b1));

    let outcome = scene.await_outcome().expect("poll outcome");

    assert!(matches!(outcome, OperationResult::Applied { .. }));
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn keymap_reregistration_detects_modified_xfce_shortcuts() {
    let Some(scene) = Scene::open("keymap_reregistration_detects_modified_xfce_shortcuts") else {
        return;
    };
    let b1 = ctrl_alt_shift("F11", ShortcutAction::CycleLayoutBackward);
    scene.hook.reset();
    scene.hook.set_override(None);
    scene.hook.set_delay(Duration::ZERO);
    // Registered against an empty XFCE inventory: no collision yet.
    scene.register(&b1);
    // The XFCE inventory now occupies the same chord.
    scene.hook.set_override(Some(xfce_shortcut_on("F11")));

    assert_pending(&scene.reregister(&b1));
    let collisions = applied_collisions(scene.await_outcome());

    scene.hook.set_override(None);
    assert_eq!(
        collisions,
        vec![b1],
        "must detect collision with modified XFCE inventory"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn keymap_reregistration_burst_coalesces_queries() {
    let Some(scene) = Scene::open("keymap_reregistration_burst_coalesces_queries") else {
        return;
    };

    let (_, queries) = scene.run_burst(&["F6", "F7", "F8", "F9", "F10"]);

    // Exactly one re-read for the parked burst: a single query means the
    // parked request was answered with the first read's inventory.
    assert_eq!(
        queries, 2,
        "a burst of 5 keymap changes must cost one query plus one re-read"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn keymap_reregistration_burst_applies_the_last_layout() {
    let Some(scene) = Scene::open("keymap_reregistration_burst_applies_the_last_layout") else {
        return;
    };

    let (collisions, _) = scene.run_burst(&["F6", "F7", "F8", "F9", "F10"]);

    assert_eq!(
        collisions,
        vec![ctrl_alt_shift("F10", ShortcutAction::CycleLayoutForward)],
        "the last layout is applied"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn keymap_reregistration_is_cancelled_by_unregister() {
    let Some(scene) = Scene::open("keymap_reregistration_is_cancelled_by_unregister") else {
        return;
    };
    scene.hook.reset();
    scene.hook.set_delay(Duration::from_millis(150));
    assert_pending(&scene.reregister(&ctrl_alt_shift("F12", ShortcutAction::CycleLayoutForward)));

    // Unregister immediately while the worker is still querying.
    let unregistered = scene
        .unregister_facet()
        .unregister()
        .expect("unregister succeeds");
    assert!(matches!(unregistered, OperationResult::Applied { .. }));
    scene.tick_after_completions(1);

    let polled = scene
        .register_facet()
        .poll_reregister_keymap()
        .expect("poll succeeds");
    scene.hook.set_delay(Duration::ZERO);
    assert!(
        polled.is_none(),
        "cancelled query must not produce an outcome"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn keymap_reregistration_is_cancelled_by_new_register() {
    let Some(scene) = Scene::open("keymap_reregistration_is_cancelled_by_new_register") else {
        return;
    };
    scene.hook.reset();
    // Only the F11 chord is occupied, so the outcome that lands names the
    // bindings of the register and not those of the reregistration.
    scene.hook.set_override(Some(xfce_shortcut_on("F11")));
    scene.hook.set_delay(Duration::from_millis(150));
    assert_pending(&scene.reregister(&ctrl_alt_shift("F12", ShortcutAction::CycleLayoutForward)));
    // Clear the delay before the second request so it runs quickly.
    scene.hook.set_delay(Duration::ZERO);

    // Register F11 while the worker for F12 is in flight. It supersedes the
    // reregistration and answers through the same confirmation path.
    assert_pending(&scene.register(&ctrl_alt_shift("F11", ShortcutAction::CycleLayoutBackward)));

    let confirmed = scene.await_outcome().expect("register confirmation");
    scene.hook.set_override(None);
    let collisions = applied_collisions(Ok(confirmed));
    assert_eq!(
        collisions,
        vec![ctrl_alt_shift("F11", ShortcutAction::CycleLayoutBackward)],
        "the superseded reregistration must not overwrite the register"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn keymap_reregistration_coalescer_rearms_after_each_burst() {
    let Some(scene) = Scene::open("keymap_reregistration_coalescer_rearms_after_each_burst") else {
        return;
    };
    // A claim left in flight after the first burst would park the second one forever.
    scene.run_burst(&["F6", "F7", "F8", "F9", "F10"]);

    let (collisions, queries) = scene.run_burst(&["F2", "F3", "F4"]);

    assert_eq!(
        collisions,
        vec![ctrl_alt_shift("F4", ShortcutAction::CycleLayoutForward)]
    );
    assert_eq!(
        queries, 2,
        "a burst of 3 keymap changes must cost one query plus one re-read"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn keymap_reregistration_unregister_drops_parked_request() {
    let Some(scene) = Scene::open("keymap_reregistration_unregister_drops_parked_request") else {
        return;
    };
    scene.hook.reset();
    // A mocked inventory: the completion count never depends on the binary.
    scene.hook.set_override(Some(String::new()));
    scene.hook.set_delay(Duration::from_millis(500));
    assert_pending(&scene.reregister(&ctrl_alt_shift("F12", ShortcutAction::CycleLayoutForward)));
    // Parks b2 behind the in-flight query for b1.
    assert_pending(&scene.reregister(&ctrl_alt_shift("F11", ShortcutAction::CycleLayoutBackward)));

    // Unregister bumps the epoch and must drop the parked b2 with it.
    let unregistered = scene
        .unregister_facet()
        .unregister()
        .expect("unregister succeeds");
    assert!(matches!(unregistered, OperationResult::Applied { .. }));

    // The first query ends after the injected delay. A parked request that
    // survived the unregister would start its re-read right then and publish
    // an outcome one delay later: wait past both before judging.
    scene.tick_after_completions(1);
    assert_eq!(
        scene.hook.completions(),
        1,
        "the first query must have completed"
    );
    std::thread::sleep(Duration::from_millis(500 + 400));
    let _ = scene.session.driver().tick();

    let polled = scene
        .register_facet()
        .poll_reregister_keymap()
        .expect("poll succeeds");
    let queries = scene.hook.calls();
    scene.hook.set_delay(Duration::ZERO);
    scene.hook.set_override(None);
    assert!(
        polled.is_none(),
        "cancelled burst must not publish an outcome for the parked request"
    );
    assert_eq!(
        queries, 1,
        "the parked request must not trigger a second query after unregister"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn keymap_reregistration_query_error_still_applies_parked_request() {
    let Some(scene) = Scene::open("keymap_reregistration_query_error_still_applies_parked_request")
    else {
        return;
    };
    let b2 = ctrl_alt_shift("F11", ShortcutAction::CycleLayoutBackward);
    scene.hook.reset();
    scene.hook.set_delay(Duration::from_millis(200));
    scene.hook.set_failures(1);
    scene.hook.set_override(Some(xfce_shortcut_on("F11")));

    // The first query fails; b2, parked behind it, must still be applied.
    assert_pending(&scene.reregister(&ctrl_alt_shift("F12", ShortcutAction::CycleLayoutForward)));
    assert_pending(&scene.reregister(&b2));
    let collisions = applied_collisions(scene.await_outcome());

    let queries = scene.hook.calls();
    scene.hook.set_delay(Duration::ZERO);
    scene.hook.set_override(None);
    scene.hook.set_failures(0);
    assert_eq!(
        queries, 2,
        "the failed query must be followed by exactly one re-read of the parked request"
    );
    assert_eq!(collisions, vec![b2]);
}

/// b1 starts the worker that panics; b2 parks behind it.
fn start_panicking_worker(scene: &Scene) {
    scene.hook.reset();
    scene.hook.set_override(Some(String::new()));
    scene.hook.set_delay(Duration::from_millis(500));
    scene.hook.set_panics(1);
    for key in ["F12", "F11"] {
        assert_pending(&scene.reregister(&ctrl_alt_shift(key, ShortcutAction::CycleLayoutForward)));
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn keymap_reregistration_worker_panic_fails_the_parked_request() {
    let Some(scene) = Scene::open("keymap_reregistration_worker_panic_fails_the_parked_request")
    else {
        return;
    };
    start_panicking_worker(&scene);

    let failed = scene.await_outcome();

    scene.hook.set_delay(Duration::ZERO);
    scene.hook.set_override(None);
    assert!(
        failed.is_err(),
        "a panicked worker must fail the parked request, got {failed:?}"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn keymap_reregistration_worker_panic_releases_the_claim() {
    let Some(scene) = Scene::open("keymap_reregistration_worker_panic_releases_the_claim") else {
        return;
    };
    start_panicking_worker(&scene);
    let _ = scene.await_outcome();
    scene.hook.set_delay(Duration::ZERO);

    assert_pending(&scene.reregister(&ctrl_alt_shift("F11", ShortcutAction::CycleLayoutBackward)));
    let applied = scene.await_outcome().expect("recovered outcome");

    scene.hook.set_override(None);
    assert!(
        matches!(applied, OperationResult::Applied { .. }),
        "expected Applied after recovery, got {applied:?}"
    );
}

/// The first request hits a failing spawn and its outcome is an error.
fn fail_first_spawn(scene: &Scene, binding: &KeyBinding) -> Result<(), BackendError> {
    scene.hook.reset();
    scene.hook.set_override(Some(String::new()));
    scene.hook.set_spawn_failures(1);
    assert_pending(&scene.reregister(binding));
    scene.await_outcome().map(|_| ())
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn keymap_reregistration_spawn_failure_reports_error() {
    let Some(scene) = Scene::open("keymap_reregistration_spawn_failure_reports_error") else {
        return;
    };

    let failed = fail_first_spawn(
        &scene,
        &ctrl_alt_shift("F12", ShortcutAction::CycleLayoutForward),
    );

    scene.hook.set_override(None);
    assert!(
        failed.is_err(),
        "a failed spawn must report an error outcome, got {failed:?}"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn keymap_reregistration_spawn_failure_releases_the_claim() {
    let Some(scene) = Scene::open("keymap_reregistration_spawn_failure_releases_the_claim") else {
        return;
    };
    let b1 = ctrl_alt_shift("F12", ShortcutAction::CycleLayoutForward);
    let _ = fail_first_spawn(&scene, &b1);

    assert_pending(&scene.reregister(&b1));
    let applied = scene.await_outcome().expect("recovered outcome");

    scene.hook.set_override(None);
    assert!(
        matches!(applied, OperationResult::Applied { .. }),
        "expected Applied after the failed spawn, got {applied:?}"
    );
}
