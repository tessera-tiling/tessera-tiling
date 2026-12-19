// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Atomic operation contract tests for X11 global hotkeys: `GlobalHotkeyRegister::register` and
//! `GlobalHotkeyUnregister::unregister` return `OperationResult::Applied` (`Executed` vs `NoOp`),
//! preserve earlier grabs on partial failure, and record `OperationTrace` entries under
//! `FakeClock`. One test holds one scenario.

use crate::common;

use common::{CTRL_ALT_SHIFT, ctrl_alt_shift, keycode_of};

use std::sync::Arc;
use std::sync::MutexGuard;
use std::time::{Duration, Instant};

use tessera_backend::facets::{
    GlobalHotkeyRegister, GlobalHotkeyUnregister, HotkeyRegisterOutcome, HotkeyUnregisterOutcome,
};
use tessera_backend::operation::{Clock, TraceStage};
use tessera_backend::{BindingOwner, KeyBinding, OperationResult, ShortcutAction};
use tessera_backend_test_support::FakeClock;
use tessera_backend_x11::TracedSession;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt, GrabMode, Window};
use x11rb::rust_connection::RustConnection;

const F11_KEYSYM: u32 = 0xffc8;
const F12_KEYSYM: u32 = 0xffc9;

/// The outcome of an `Applied` answer stamped at `at`; panics on any other answer.
fn applied_at<T: std::fmt::Debug>(result: &OperationResult<T>, at: Instant) -> &T {
    match result {
        OperationResult::Applied {
            observed,
            at: stamped,
        } if *stamped == at => observed,
        other => panic!("expected Applied at {at:?}, got {other:?}"),
    }
}

/// A traced session whose clock the test moves, with no Tessera grab on the display.
struct Scene {
    session: TracedSession,
    clock: Arc<FakeClock>,
    _live: MutexGuard<'static, ()>,
}

impl Scene {
    fn open(test: &str) -> Option<Self> {
        // The shortcut inventory is read through xfconf-query, which needs the session bus of `all`.
        if !common::require_profile(test, &["all"]) {
            return None;
        }
        let live = common::live_or_unrun()?;
        let clock = Arc::new(FakeClock::new());
        let session = tessera_backend_x11::open_traced_session(clock.clone())
            .expect("must open live traced session under the x11 test profile");
        let scene = Self {
            session,
            clock,
            _live: live,
        };
        let _ = scene.unregister_facet().unregister();
        Some(scene)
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

    /// Moves the fake clock on and returns the instant of the next ask.
    fn next_instant(&self) -> Instant {
        self.clock.advance(Duration::from_secs(10));
        self.clock.now()
    }

    /// `register` answers `PendingConfirmation` while the worker reads the
    /// inventory. The grabs exist only after the confirmation, so a test that
    /// checks them waits here.
    fn register_confirmed(
        &self,
        bindings: &[KeyBinding],
    ) -> OperationResult<HotkeyRegisterOutcome> {
        let pending = self
            .register_facet()
            .register(bindings)
            .expect("register must succeed");
        assert!(
            matches!(pending, OperationResult::PendingConfirmation { .. }),
            "register must not wait for the inventory, got {pending:?}"
        );
        common::await_registered(|| drop(self.session.driver().tick()), self.register_facet())
    }

    /// Runs an empty unregister, a fresh register, an unregister with grabs,
    /// a register that collides with a held chord (then unregisters it) and
    /// an unresolvable register, each at its own clock instant, and returns
    /// those instants in order.
    fn run_every_operation(&self) -> Vec<Instant> {
        let mut instants = Vec::new();
        instants.push(self.next_instant());
        self.unregister_facet()
            .unregister()
            .expect("unregister without grabs must succeed");

        instants.push(self.next_instant());
        self.register_confirmed(&f11_f12());

        instants.push(self.next_instant());
        self.unregister_facet()
            .unregister()
            .expect("unregister with grabs must succeed");

        {
            let _holder = Holder::grab_f11();
            instants.push(self.next_instant());
            // A held chord is a collision, not a fatal failure.
            self.register_confirmed(&f11_f12());
            self.unregister_facet()
                .unregister()
                .expect("unregister after a collision must succeed");
        }

        instants.push(self.next_instant());
        self.register_confirmed(&[ctrl_alt_shift(
            "NoSuchKeySymExists",
            ShortcutAction::CycleLayoutForward,
        )]);
        instants
    }
}

impl Drop for Scene {
    fn drop(&mut self) {
        let _ = self.unregister_facet().unregister();
    }
}

/// Another client that already holds the Ctrl+Alt+Shift+F11 chord on the root window.
struct Holder {
    root: Window,
    connection: RustConnection,
}

impl Holder {
    fn grab_f11() -> Self {
        let (connection, screen_num) = common::connect();
        let root = connection.setup().roots[screen_num].root;
        connection
            .grab_key(
                false,
                root,
                CTRL_ALT_SHIFT.into(),
                keycode_of(&connection, F11_KEYSYM),
                GrabMode::ASYNC,
                GrabMode::ASYNC,
            )
            .expect("GrabKey sent")
            .check()
            .expect("holder takes F11 chord first");
        Self { root, connection }
    }

    /// Whether a third client is refused the F12 chord because Tessera holds it.
    fn f12_is_taken(&self) -> bool {
        let (third_client, _) = common::connect();
        third_client
            .grab_key(
                false,
                self.root,
                CTRL_ALT_SHIFT.into(),
                keycode_of(&self.connection, F12_KEYSYM),
                GrabMode::ASYNC,
                GrabMode::ASYNC,
            )
            .expect("GrabKey sent")
            .check()
            .is_err()
    }
}

fn f11_f12() -> [KeyBinding; 2] {
    [
        ctrl_alt_shift("F11", ShortcutAction::CycleLayoutForward),
        ctrl_alt_shift("F12", ShortcutAction::CycleLayoutBackward),
    ]
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn unregister_without_grabs_is_noop() {
    let Some(scene) = Scene::open("unregister_without_grabs_is_noop") else {
        return;
    };

    let at = scene.next_instant();
    let result = scene
        .unregister_facet()
        .unregister()
        .expect("unregister must succeed");

    assert!(matches!(
        applied_at(&result, at),
        HotkeyUnregisterOutcome::NoOp
    ));
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn register_fresh_bindings_executes_without_collisions() {
    let Some(scene) = Scene::open("register_fresh_bindings_executes_without_collisions") else {
        return;
    };

    let at = scene.next_instant();
    let result = scene.register_confirmed(&f11_f12());

    assert!(
        matches!(
            applied_at(&result, at),
            HotkeyRegisterOutcome::Executed { collisions } if collisions.is_empty()
        ),
        "expected Executed register without collisions, got {result:?}"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn unregister_with_active_grabs_executes() {
    let Some(scene) = Scene::open("unregister_with_active_grabs_executes") else {
        return;
    };
    scene.register_confirmed(&f11_f12());

    let at = scene.next_instant();
    let result = scene
        .unregister_facet()
        .unregister()
        .expect("unregister must succeed");

    assert!(matches!(
        applied_at(&result, at),
        HotkeyUnregisterOutcome::Executed
    ));
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn register_reports_a_chord_another_client_holds_as_a_collision() {
    let Some(scene) = Scene::open("register_reports_a_chord_another_client_holds_as_a_collision")
    else {
        return;
    };
    let _holder = Holder::grab_f11();
    let [f11, f12] = f11_f12();

    let at = scene.next_instant();
    let result = scene.register_confirmed(&[f11.clone(), f12]);

    assert!(
        matches!(
            applied_at(&result, at),
            HotkeyRegisterOutcome::Executed { collisions }
                if collisions.len() == 1
                    && collisions[0].binding == f11
                    && collisions[0].owner == BindingOwner::Grabbed
        ),
        "expected Executed with 1 Grabbed collision for F11, got {result:?}"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn register_keeps_the_free_binding_when_another_collides() {
    let Some(scene) = Scene::open("register_keeps_the_free_binding_when_another_collides") else {
        return;
    };
    let holder = Holder::grab_f11();

    scene.register_confirmed(&f11_f12());

    assert!(
        holder.f12_is_taken(),
        "Tessera must have grabbed F12 despite F11 collision"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn register_unresolvable_bindings_is_noop() {
    let Some(scene) = Scene::open("register_unresolvable_bindings_is_noop") else {
        return;
    };
    // A completely unresolvable binding set installs 0 grabs.
    let bad_binding = ctrl_alt_shift("NoSuchKeySymExists", ShortcutAction::CycleLayoutForward);

    let at = scene.next_instant();
    let result = scene.register_confirmed(std::slice::from_ref(&bad_binding));

    assert!(
        matches!(applied_at(&result, at), HotkeyRegisterOutcome::NoOp { .. }),
        "expected NoOp for entirely unresolvable bindings, got {result:?}"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_hotkey_operation_is_dispatched_then_finalized() {
    let Some(scene) = Scene::open("every_hotkey_operation_is_dispatched_then_finalized") else {
        return;
    };
    scene.run_every_operation();

    let trace = scene.session.operation_traces();
    assert!(
        !trace.records().is_empty(),
        "trace records must not be empty"
    );
    common::assert_each_op_dispatched_then_finalized(
        &trace
            .records()
            .iter()
            .map(|r| (r.operation_id, r.stage))
            .collect::<Vec<_>>(),
        TraceStage::Sent,
        TraceStage::Final,
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn hotkey_trace_records_carry_the_instant_the_operation_ran() {
    let Some(scene) = Scene::open("hotkey_trace_records_carry_the_instant_the_operation_ran")
    else {
        return;
    };
    let instants = scene.run_every_operation();

    let trace = scene.session.operation_traces();
    for t in instants {
        assert!(
            trace.records().iter().any(|r| r.at == t),
            "the operation at {t:?} left no trace record"
        );
    }
    for record in trace.records() {
        let first = trace
            .records_for(record.operation_id)
            .next()
            .expect("the record belongs to its own operation");
        assert_eq!(
            record.at, first.at,
            "op {:?} records must share stamped timestamp",
            record.operation_id
        );
    }
}
