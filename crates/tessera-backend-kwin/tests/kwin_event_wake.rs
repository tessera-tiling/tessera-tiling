// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Every write the KWin script makes that queues an event leaves the loop a reason to wake.
//!
//! The shared rule `session.event-without-wake` drains the queue, runs one write, and requires
//! the wake descriptor to be readable (or a deadline due) before the event is drained. The test
//! below pushes an event over the session bus the way KWin's `callDBus` does.

use std::io::Read;
use std::os::fd::BorrowedFd;
use std::os::unix::net::UnixStream;
use std::sync::Arc;

use tessera_backend::registry::{BackendEvent, SessionDriver};
use tessera_backend_kwin::KWinSessionDriver;
use tessera_backend_kwin::protocol::{KWinEvent, KWinPush, KWinReply};
use tessera_backend_test_support::contract::event_without_wake_violations;

use crate::fake_script;

use fake_script::{Daemon, QUICK, Script};

/// Whether the descriptor holds a byte right now. The probe reads it, which is enough here:
/// the rule stops at the first readable answer and the test drains the session afterwards.
fn readable(fd: BorrowedFd<'_>) -> bool {
    let mut stream = UnixStream::from(fd.try_clone_to_owned().expect("dup"));
    stream.set_nonblocking(true).expect("nonblocking");
    matches!(stream.read(&mut [0_u8; 1]), Ok(1))
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_event_the_script_pushes_wakes_the_loop() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let driver = KWinSessionDriver::new(Arc::clone(&daemon.client));
    assert!(driver.wake_fd().is_some());
    let found = event_without_wake_violations(&driver, Some(readable), &mut || {
        let event = KWinEvent::WindowAppeared {
            seq: 1,
            epoch,
            window_id: 7,
            window_type: tessera_backend_bridge::WireWindowType::Normal,
        };
        assert_eq!(script.push(&KWinPush::Event(event)), KWinReply::Accepted);
    });
    assert!(found.is_empty(), "{found:?}");
    let events = driver.events().expect("events drain");
    assert!(
        events
            .iter()
            .any(|event| matches!(event, BackendEvent::WindowAppeared(_))),
        "the write queued no event, so the rule proved nothing: {events:?}"
    );
}
