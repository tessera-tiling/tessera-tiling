// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

//! Every write the GNOME extension makes that queues an event leaves the loop a reason to wake.
//!
//! The shared rule `session.event-without-wake` drains the queue, runs one write, and requires
//! the wake descriptor to be readable (or a deadline due) before the event is drained. The tests
//! below drive the two ways the extension reaches the adapter: an event pushed on the socket
//! and a grabbed accelerator pressed in the Shell.

use crate::support;

use std::io::Read;
use std::os::fd::BorrowedFd;
use std::os::unix::net::UnixStream;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;

use support::MockPeerVerifier;
use support::hotkey_shell::{HotkeyShell, binding, triggered};
use tessera_backend::facets::ShortcutAction;
use tessera_backend::registry::{BackendEvent, BackendFactory, SessionDriver};
use tessera_backend_gnome::adapter::GnomeWaylandAdapter;
use tessera_backend_gnome::client::GnomeIpcClient;
use tessera_backend_gnome::connector::{ConnectorState, GnomeConnector};
use tessera_backend_gnome::doubles::fake_shell::Dir;
use tessera_backend_gnome::doubles::peer::ack_handshake;
use tessera_backend_gnome::protocol::GnomeEvent;
use tessera_backend_gnome::session::GnomeSessionDriver;
use tessera_backend_gnome::transport::{UnixTransport, write_frame};
use tessera_backend_test_support::contract::event_without_wake_violations;

const UID: u32 = 1000;
const VERIFIER: MockPeerVerifier = MockPeerVerifier { reported_uid: UID };

/// Whether the descriptor holds a byte right now. The probe reads it, which is enough here:
/// the rule stops at the first readable answer and the test drains the session afterwards.
fn readable(fd: BorrowedFd<'_>) -> bool {
    let mut stream = UnixStream::from(fd.try_clone_to_owned().expect("dup"));
    stream.set_nonblocking(true).expect("nonblocking");
    matches!(stream.read(&mut [0_u8; 1]), Ok(1))
}

/// Runs the rule around `write` and returns what the drained session reported afterwards.
fn wakes(driver: &dyn SessionDriver, mut write: impl FnMut()) -> Vec<BackendEvent> {
    let found = event_without_wake_violations(driver, Some(readable), &mut write);
    assert!(found.is_empty(), "{found:?}");
    let events = driver.events().expect("events drain");
    assert!(
        !events.is_empty(),
        "the write queued no event, so the rule proved nothing"
    );
    events
}

#[test]
fn an_event_the_extension_pushes_wakes_the_loop() {
    let (client_sock, mut shell_sock) = UnixStream::pair().expect("socketpair");
    let (push, pushed) = mpsc::channel::<()>();
    let shell = thread::spawn(move || {
        let epoch = ack_handshake(&mut shell_sock, None);
        pushed.recv().expect("the test pushes");
        let event = GnomeEvent::WindowAppeared {
            seq: 1,
            epoch,
            window_id: 7,
        };
        write_frame(&mut shell_sock, &serde_json::to_vec(&event).unwrap()).expect("push");
        // The socket stays open until the test lets the peer go.
        let _ = pushed.recv();
    });
    let mut client = GnomeIpcClient::new();
    client
        .connect(UnixTransport::new(client_sock), &VERIFIER, UID)
        .expect("connect");
    let driver = GnomeSessionDriver::new(Arc::new(Mutex::new(client)));
    assert!(driver.wake_fd().is_some());
    let events = wakes(&driver, || push.send(()).unwrap());
    assert!(
        events
            .iter()
            .any(|event| matches!(event, BackendEvent::WindowAppeared(_))),
        "{events:?}"
    );
    drop(push);
    drop(driver);
    shell.join().unwrap();
}

#[test]
fn a_pressed_accelerator_wakes_the_loop() {
    let dir = Dir::new("event-wake-hotkey");
    let shell = HotkeyShell::start(&dir, true);
    let adapter = GnomeWaylandAdapter::new();
    {
        let client = adapter.client();
        let mut client = client.lock().unwrap();
        let state = GnomeConnector::new(dir.socket(), UID).connect(&mut client, &VERIFIER);
        assert!(
            matches!(state, ConnectorState::Connected { .. }),
            "{state:?}"
        );
    }
    let probe = adapter.probe();
    assert!(probe.is_available(), "{probe:?}");
    let driver = adapter.open(&probe).expect("open");
    assert!(driver.wake_fd().is_some());
    driver
        .hotkey_register()
        .expect("announced")
        .register(&[binding("j", false, ShortcutAction::SwapMain)])
        .expect("register");
    let id = shell.script.lock().unwrap().registrations[0][0].id;
    let events = wakes(&*driver, || shell.press(id));
    assert_eq!(triggered(&events), vec![ShortcutAction::SwapMain]);
    drop(driver);
    drop(adapter);
    shell.crash();
}
