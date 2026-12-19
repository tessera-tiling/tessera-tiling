// SPDX-License-Identifier: GPL-3.0-or-later
//! Keymap claim tests for shortcut worker.
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use tessera_backend::operation::{Clock, SystemClock};
use tessera_backend::{BackendError, KeyBinding, KeyChord, Modifiers, ShortcutAction};
use tessera_backend_x11::session_internals::ShortcutWorker;
use tessera_backend_x11::{
    ShortcutInventory, ShortcutWorkerSpawner, ThreadWorkerSpawner, XfconfQueryInventory,
};

fn worker() -> (
    ShortcutWorker,
    Arc<tessera_backend_test_support::QueryHook>,
    UnixStream,
    UnixStream,
) {
    let hook = Arc::new(tessera_backend_test_support::QueryHook::new());
    let (x_side, peer) = UnixStream::pair().expect("socket pair");
    let query_hook = Arc::clone(&hook);
    let spawn_hook = Arc::clone(&hook);
    let worker = ShortcutWorker::with_ports(
        x_side.as_fd(),
        Arc::new(SystemClock),
        Arc::new(move |clock: &dyn Clock| {
            query_hook.run_query(
                tessera_backend::BackendOperation::GlobalHotkeyRegister,
                || XfconfQueryInventory.read_inventory(clock),
            )
        }),
        Arc::new(move |job: Box<dyn FnOnce() + Send>| {
            spawn_hook.run_spawn(|| ThreadWorkerSpawner.spawn(job))
        }),
    )
    .expect("shortcut worker");
    (worker, hook, x_side, peer)
}

fn binding(key: &str) -> Vec<KeyBinding> {
    vec![KeyBinding {
        chord: KeyChord {
            key: key.to_owned(),
            modifiers: Modifiers::default(),
        },
        action: ShortcutAction::FocusClockwise,
    }]
}

#[test]
fn abandon_hands_the_parked_request_its_error() {
    let (worker, _hook, _x, _peer) = worker();
    let first = worker.request_query(binding("a")).expect("first request");
    assert!(worker.request_query(binding("b")).is_none(), "parks");

    worker.abandon_keymap_query(
        first,
        BackendError::protocol(
            tessera_backend::BackendOperation::GlobalHotkeyRegister,
            "spawn failed",
        ),
    );

    let result = worker.take_ready_query().expect("parked outcome");
    assert_eq!(result.request.bindings, binding("b"));
    assert_eq!(
        result.occupied,
        Err(BackendError::protocol(
            tessera_backend::BackendOperation::GlobalHotkeyRegister,
            "spawn failed",
        ))
    );
    assert!(
        worker.request_query(binding("c")).is_some(),
        "the abandoned claim must be released"
    );
}

#[test]
fn abandon_without_a_parked_request_fails_request_itself() {
    let (worker, _hook, _x, _peer) = worker();
    let request = worker.request_query(binding("a")).expect("request");

    worker.abandon_keymap_query(
        request,
        BackendError::protocol(
            tessera_backend::BackendOperation::GlobalHotkeyRegister,
            "spawn failed",
        ),
    );

    let result = worker.take_ready_query().expect("outcome");
    assert_eq!(result.request.bindings, binding("a"));
    assert_eq!(
        result.occupied,
        Err(BackendError::protocol(
            tessera_backend::BackendOperation::GlobalHotkeyRegister,
            "spawn failed",
        ))
    );
    assert!(worker.request_query(binding("b")).is_some());
}

#[test]
fn completed_run_publishes_its_answer_and_releases_the_claim() {
    let (worker, hook, _x, _peer) = worker();
    hook.set_override(Some(String::new()));
    let request = worker.request_query(binding("a")).expect("request");

    worker.run_keymap_queries(request);

    let result = worker.take_ready_query().expect("answer");
    assert_eq!(result.request.bindings, binding("a"));
    assert_eq!(result.occupied, Ok(vec![]));
    assert!(worker.request_query(binding("b")).is_some());
}

#[test]
fn starting_the_query_returns_before_the_answer() {
    let (x_side, _peer) = UnixStream::pair().expect("socket pair");
    let (schedule, scheduled) = std::sync::mpsc::channel();
    let worker = Arc::new(
        ShortcutWorker::with_ports(
            x_side.as_fd(),
            Arc::new(SystemClock),
            Arc::new(|_: &dyn Clock| Ok(String::new())),
            Arc::new(move |job: Box<dyn FnOnce() + Send>| {
                schedule.send(job).expect("test receives the scheduled job");
                Ok(())
            }),
        )
        .expect("shortcut worker"),
    );

    worker.start_query(binding("a"));
    assert!(!worker.has_ready_query(), "the scheduled job has not run");
    let job = scheduled
        .try_recv()
        .expect("start schedules inventory work");
    job();

    let result = worker
        .take_ready_query()
        .expect("the job answers the query");
    assert_eq!(result.occupied, Ok(vec![]));
    assert!(
        worker.request_query(binding("b")).is_some(),
        "the answered query released the claim"
    );
}

#[test]
fn panicking_run_fails_the_parked_request_and_releases_the_claim() {
    let (worker, hook, _x, _peer) = worker();
    let first = worker.request_query(binding("a")).expect("first request");
    assert!(worker.request_query(binding("b")).is_none(), "parks");
    hook.set_panics(1);
    let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        worker.run_keymap_queries(first);
    }));
    assert!(unwound.is_err(), "the injected panic must unwind");

    let result = worker.take_ready_query().expect("parked outcome");
    assert_eq!(result.request.bindings, binding("b"));
    assert!(
        result.occupied.is_err(),
        "the parked request must be failed"
    );
    assert!(
        worker.request_query(binding("c")).is_some(),
        "the unwound claim must be released"
    );
}

#[test]
fn panicking_run_without_a_parked_request_fails_the_request_itself() {
    let (worker, hook, _x, _peer) = worker();
    let request = worker.request_query(binding("a")).expect("request");
    hook.set_panics(1);
    let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        worker.run_keymap_queries(request);
    }));
    assert!(unwound.is_err(), "the injected panic must unwind");

    let result = worker.take_ready_query().expect("outcome");
    assert_eq!(result.request.bindings, binding("a"));
    assert!(result.occupied.is_err());
    assert!(worker.request_query(binding("b")).is_some());
}
