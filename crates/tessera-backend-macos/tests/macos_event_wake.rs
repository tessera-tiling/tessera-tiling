// SPDX-License-Identifier: GPL-3.0-or-later
//! Every macOS write that queues an event leaves the loop a reason to wake.
//!
//! The shared rule `session.event-without-wake` drains the queue, runs one write, and
//! requires the wake descriptor to be readable (or a deadline due) before the event is
//! drained. Each test below drives one real write path of the adapter over the mock client:
//! an observed notification, a hotkey press, a keyboard layout switch and the end of a pick.
#![cfg(unix)]

use std::io::Read;
use std::os::fd::BorrowedFd;
use std::sync::Arc;

use tessera_backend::WindowId;
use tessera_backend::facets::{GlobalHotkeyRegister, KeyBinding, ShortcutAction};
use tessera_backend::registry::SessionDriver;
use tessera_backend_macos::hotkeys::carbon_chord;
use tessera_backend_macos::mock::MockAxClient;
use tessera_backend_macos::{AxNotification, MacOsAxSession};
use tessera_backend_test_support::contract::{chord, event_without_wake_violations};

/// Whether the descriptor holds a byte right now. The probe reads it, which is enough here:
/// the rule stops at the first readable answer and the test drains the session afterwards.
fn readable(fd: BorrowedFd<'_>) -> bool {
    let mut stream = std::os::unix::net::UnixStream::from(fd.try_clone_to_owned().expect("dup"));
    stream.set_nonblocking(true).expect("nonblocking");
    matches!(stream.read(&mut [0_u8; 1]), Ok(1))
}

/// Runs the rule around `write` and checks that the write did queue an event.
fn assert_wakes(session: &MacOsAxSession<MockAxClient>, mut write: impl FnMut()) {
    let found = event_without_wake_violations(session, Some(readable), &mut write);
    assert!(found.is_empty(), "{found:?}");
    assert!(
        !session.events().expect("events drain").is_empty(),
        "the write queued no event, so the rule proved nothing"
    );
}

#[test]
fn an_observed_notification_that_queues_an_event_wakes_the_loop() {
    let client = Arc::new(MockAxClient::observable());
    client.set_trusted(true);
    let session = MacOsAxSession::new(Arc::clone(&client));
    assert!(session.wake_fd().is_some());
    assert_wakes(&session, || {
        client.emit(AxNotification::DisplaysReconfigured)
    });
}

#[test]
fn a_hotkey_press_wakes_the_loop() {
    let client = Arc::new(MockAxClient::new());
    let session = MacOsAxSession::new(Arc::clone(&client));
    let binding = KeyBinding {
        chord: chord("j", true, true),
        action: ShortcutAction::FocusClockwise,
    };
    session
        .register(std::slice::from_ref(&binding))
        .expect("register");
    assert!(
        session.wake_fd().is_some(),
        "hotkey press: no wake descriptor"
    );
    let (code, mods) = carbon_chord(&binding.chord, None).expect("resolvable chord");
    assert_wakes(&session, || assert!(client.press_hotkey(code, mods)));
}

#[test]
fn a_keyboard_layout_switch_wakes_the_loop() {
    let client = Arc::new(MockAxClient::new());
    let session = MacOsAxSession::new(Arc::clone(&client));
    assert!(
        session.wake_fd().is_some(),
        "layout switch: no wake descriptor"
    );
    assert_wakes(&session, || client.change_keyboard_layout(None));
}

#[test]
fn the_end_of_a_pick_wakes_the_loop() {
    let client = Arc::new(MockAxClient::with_pick_without_hotkeys());
    let session = MacOsAxSession::new(Arc::clone(&client));
    session
        .picker()
        .expect("a trusted client with an overlay picks")
        .begin_pick()
        .expect("begin");
    assert!(session.wake_fd().is_some(), "pick end: no wake descriptor");
    assert_wakes(&session, || {
        assert!(client.end_pick(Some(WindowId::new(9))));
    });
}
