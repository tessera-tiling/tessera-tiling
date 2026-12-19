// SPDX-License-Identifier: GPL-3.0-or-later
//! Behavioral tests for ShortcutWorker.
use rustix::event::{PollFd, PollFlags, Timespec};
use std::io::{Read, Write};
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::time::Duration;
use tessera_backend::operation::SystemClock;
use tessera_backend::{BackendError, KeyBinding, KeyChord, Modifiers, ShortcutAction};
use tessera_backend_x11::session_internals::ShortcutWorker;
use tessera_backend_x11::xfwm4::keyboard;

struct BoundedWorker(Option<ShortcutWorker>);

impl std::ops::Deref for BoundedWorker {
    type Target = ShortcutWorker;

    fn deref(&self) -> &ShortcutWorker {
        self.0.as_ref().expect("worker is alive until dropped")
    }
}

impl Drop for BoundedWorker {
    fn drop(&mut self) {
        let Some(worker) = self.0.take() else { return };
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            drop(worker);
            let _ = done.send(());
        });
        if finished.recv_timeout(Duration::from_secs(5)).is_err() && !std::thread::panicking() {
            panic!("dropping the worker did not stop the relay within 5 s");
        }
    }
}

fn worker_over_socket() -> (BoundedWorker, UnixStream, UnixStream) {
    let (x_side, peer) = UnixStream::pair().expect("socket pair");
    let worker =
        ShortcutWorker::new(x_side.as_fd(), Arc::new(SystemClock)).expect("shortcut worker");
    (BoundedWorker(Some(worker)), x_side, peer)
}

fn wake_fd_readable(worker: &ShortcutWorker, timeout: Duration) -> bool {
    let fd = worker.wake_fd();
    let mut fds = [PollFd::new(&fd, PollFlags::IN)];
    let timeout = Timespec::try_from(timeout).expect("poll timeout");
    let ready = rustix::event::poll(&mut fds, Some(&timeout)).expect("poll the wake socket");
    ready > 0 && fds[0].revents().contains(PollFlags::IN)
}

fn becomes_ready(worker: &ShortcutWorker) -> bool {
    wake_fd_readable(worker, Duration::from_secs(1))
}

const SILENCE_WINDOW: Duration = Duration::from_millis(50);

fn stays_silent(worker: &ShortcutWorker) -> bool {
    !wake_fd_readable(worker, SILENCE_WINDOW)
}

#[test]
fn completion_makes_the_wake_fd_readable_until_the_query_is_taken() {
    let (worker, _x_side, _peer) = worker_over_socket();
    assert!(
        stays_silent(&worker),
        "the wake fd was ready before any completion"
    );

    let bindings = vec![KeyBinding {
        chord: KeyChord {
            key: "j".to_owned(),
            modifiers: Modifiers::default(),
        },
        action: ShortcutAction::FocusClockwise,
    }];
    let occupied = vec![keyboard::OccupiedBinding {
        chord: KeyChord {
            key: "k".to_owned(),
            modifiers: Modifiers::default(),
        },
        command: "xfce4-terminal".to_owned(),
    }];

    let request = worker
        .request_query(bindings.clone())
        .expect("query request");
    worker.complete(request, Ok(occupied.clone()));
    assert!(becomes_ready(&worker));

    let result = worker.take_ready_query().expect("query");
    assert_eq!(result.request.bindings, bindings);
    assert_eq!(result.occupied, Ok(occupied));
    assert!(
        stays_silent(&worker),
        "the taken query left the wake fd readable"
    );
}

#[test]
fn x_socket_activity_makes_the_wake_fd_readable() {
    let (worker, _x_side, mut peer) = worker_over_socket();
    assert!(
        stays_silent(&worker),
        "the wake fd was ready with no X activity"
    );

    peer.write_all(&[1]).expect("write to x socket");
    assert!(becomes_ready(&worker));
}

#[test]
fn draining_a_completion_lets_the_relay_announce_the_next_readiness() {
    let (worker, _x_side, mut peer) = worker_over_socket();
    let request = worker.request_query(vec![]).expect("query request");
    worker.complete(request, Ok(vec![]));
    assert!(becomes_ready(&worker));
    assert!(worker.take_ready_query().is_some(), "the query was ready");
    assert!(
        stays_silent(&worker),
        "the drained completion left the wake fd readable"
    );

    peer.write_all(&[1]).expect("write to x socket");
    assert!(becomes_ready(&worker));
}

#[test]
fn settling_a_consumed_read_leaves_no_stale_wake_byte() {
    let (worker, mut x_side, mut peer) = worker_over_socket();
    peer.write_all(&[1]).expect("write to x socket");
    assert!(becomes_ready(&worker));
    let mut consumed = [0u8; 1];
    x_side.read_exact(&mut consumed).expect("read the x socket");
    worker.settle_after_read();
    assert!(stays_silent(&worker), "the settle left a stale wake byte");
    peer.write_all(&[1]).expect("write to x socket");
    assert!(becomes_ready(&worker));
}

#[test]
fn superseded_or_cancelled_query_does_not_wake_or_store_outcome() {
    let (worker, _x_side, _peer) = worker_over_socket();
    let first = worker.request_query(vec![]).expect("first request");
    assert!(worker.request_query(vec![]).is_none(), "new request parks");

    let next = worker.complete(first, Ok(vec![])).expect("parked request");
    assert!(
        stays_silent(&worker),
        "a superseded completion woke the wake fd"
    );
    assert!(!worker.has_ready_query());
    assert!(worker.take_ready_query().is_none());

    worker.store_outcome(Err(BackendError::protocol(
        tessera_backend::BackendOperation::GlobalHotkeyRegister,
        "stale",
    )));
    worker.cancel_pending();
    worker.complete(next, Ok(vec![]));
    assert!(
        stays_silent(&worker),
        "a cancelled completion woke the wake fd"
    );
    assert!(!worker.has_ready_query());
    assert!(worker.take_outcome().is_none());
}

#[test]
fn dropping_the_worker_stops_the_relay_promptly() {
    let (worker, _x_side, _peer) = worker_over_socket();
    drop(worker);
}
