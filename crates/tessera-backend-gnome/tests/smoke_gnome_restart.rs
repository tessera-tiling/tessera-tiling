// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Against the shipped `extension.js` in a real headless GNOME Shell, the Shell is
//! killed and started again, and the daemon's client must see the extension go away, then
//! reconnect under a new epoch, with nothing of the old session carried over.
//! the `gnome-wayland` live session runs `<compiled smoke_gnome_restart test binary>`. It is its own test
//! binary, hence its own container run, because it replaces the profile's compositor: tests that
//! share the first Shell must not run after it. Outside that profile it reports UNRUN.

use rustix::process::{Pid, Signal, kill_process};
use serde_json::json;
use tessera_backend::facets::GeometryStatus;
use tessera_backend::operation::OperationId;
use tessera_backend_bridge::submit_and_observe_geometry;
use tessera_backend_gnome::GnomeIpcClient;
use tessera_backend_gnome::connector::ConnectorState;
use tessera_backend_gnome::doubles::transport::submitted;
use tessera_backend_gnome::protocol::REASON_STALE_EPOCH;
use tessera_core::geometry::Rect;

use tessera_backend_gnome::doubles::gnome_live;
#[path = "support/test_env.rs"]
mod test_env;

use gnome_live::{
    Client, RawPeer, applied, dial, extension_state, shell_answers, socket, wait_for,
};
use tessera_backend_gnome::doubles::shell_process::{shell_pids, start_replacement_shell};

/// After the Shell restarts, the same client reconnects: the new extension hands out a new
/// epoch, the old epoch is dead on the wire, the event stream starts over, and the windows of the
/// old session are gone with it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_restarted_shell_reconnects_under_a_new_epoch() {
    if !test_env::require_profile("wayland_restart", &["gnome-wayland"]) {
        return;
    }
    if !test_env::throwaway_shell("wayland_restart") {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let mut client = GnomeIpcClient::new();
    let ConnectorState::Connected { epoch: former, .. } = dial(&socket(), &mut client) else {
        panic!("could not connect to the shipped extension");
    };
    assert_ne!(former, 0);
    let before = Client::spawn(&[], dir.path(), "tessera-restart-before");
    wait_for("the window of the first Shell", || {
        let snapshot = client.fetch_snapshot().ok()?;
        (!snapshot.windows.is_empty()).then_some(())
    });

    // The restart as a crash: SIGKILL, so nothing is cleaned up and the socket file stays behind.
    drop(before);
    let victims = shell_pids();
    assert!(!victims.is_empty(), "no gnome-shell to restart");
    for pid in &victims {
        kill_process(
            Pid::from_raw(i32::try_from(*pid).unwrap()).unwrap(),
            Signal::KILL,
        )
        .expect("kill gnome-shell");
    }
    wait_for("the former gnome-shell to exit", || {
        shell_pids().is_empty().then_some(())
    });

    // Control is suspended while no Shell is there: the old session answers nothing, and a new
    // dial finds the stale socket refusing, never a connection that could be mistaken for the old one.
    wait_for("the old session to read as gone", || {
        client.fetch_snapshot().is_err().then_some(())
    });
    let mut down = GnomeIpcClient::new();
    assert!(
        matches!(
            dial(&socket(), &mut down),
            ConnectorState::Unavailable { .. }
        ),
        "no Shell, no extension to talk to"
    );
    assert!(
        client.fetch_snapshot().is_err(),
        "the old connection must stay dead"
    );

    start_replacement_shell();
    wait_for("the new Shell on the bus", || shell_answers().then_some(()));
    wait_for("the extension active in the new Shell", || {
        (extension_state() == Some(1.0)).then_some(())
    });
    let successors = shell_pids();
    assert!(
        !successors.is_empty() && successors.iter().all(|pid| !victims.contains(pid)),
        "the Shell answering is not a new process: {successors:?} vs {victims:?}"
    );

    // The daemon's own reconnect path, on the very client of the old session.
    let (epoch, snapshot) = wait_for("the restarted extension to listen", || {
        match dial(&socket(), &mut client) {
            ConnectorState::Connected { epoch, snapshot } => Some((epoch, snapshot)),
            ConnectorState::Unavailable { .. } => None,
        }
    });
    assert!(
        epoch > former,
        "reconnect must open a new epoch ({epoch} <= {former})"
    );
    assert_eq!(client.epoch(), epoch);
    assert!(
        snapshot.windows.is_empty(),
        "the windows of the old session died with it: {snapshot:?}"
    );

    // The old epoch is dead in the new extension: nothing stamped with it is applied. The
    // extension admits one controller, so the client steps aside for the raw peer meanwhile.
    client.disconnect();
    let mut peer = RawPeer::connect(&socket());
    let fresh = peer.handshake();
    assert!(fresh > former);
    peer.send(
        "move_resize_window",
        json!({
            "epoch": former,
            "operation_id": 9,
            "window_id": 1,
            "frame": { "x": 0, "y": 0, "width": 500, "height": 400 },
        }),
    );
    let outcome = peer.recv_type("operation_outcome").expect("an outcome");
    assert_eq!(outcome["payload"]["status"], "denied", "{outcome}");
    assert_eq!(
        outcome["payload"]["detail"]["reason"], REASON_STALE_EPOCH,
        "{outcome}"
    );
    drop(peer);
    let (epoch, _) = wait_for("the raw peer's controller slot to be free", || {
        match dial(&socket(), &mut client) {
            ConnectorState::Connected { epoch, .. } => Some((epoch, ())),
            ConnectorState::Unavailable { .. } => None,
        }
    });
    assert!(epoch > fresh, "the slot is taken back under a new epoch");

    // The new session works end to end under the new epoch, its events counting from 1.
    let _after = Client::spawn(&[], dir.path(), "tessera-restart-after");
    let window = wait_for("a window in the restarted Shell", || {
        client.fetch_snapshot().ok()?.windows.first().cloned()
    });
    let moved = Rect::new(
        window.frame.x() + 40,
        window.frame.y() + 30,
        window.frame.width(),
        window.frame.height(),
    )
    .unwrap();
    let stale = submitted(&mut client, |t| {
        submit_and_observe_geometry(t, former, OperationId::FIRST, window.window, moved)
    });
    assert!(
        !matches!(&stale, Ok(result) if result.is_applied()),
        "an operation of the former epoch must not apply: {stale:?}"
    );
    let outcome = applied(
        submitted(&mut client, |t| {
            submit_and_observe_geometry(
                t,
                epoch,
                OperationId(OperationId::FIRST.0 + 1),
                window.window,
                moved,
            )
        })
        .unwrap_or_else(|e| panic!("a move under the new epoch failed: {e:?}")),
    );
    assert_eq!(outcome.status, GeometryStatus::Applied, "{outcome:?}");
    assert_eq!(outcome.effective, moved);
    let events = client.drain_events();
    assert!(!events.is_empty(), "the new session pushed no event");
    for (index, event) in events.iter().enumerate() {
        assert_eq!(
            event.epoch(),
            epoch,
            "an event of the old session leaked: {event:?}"
        );
        assert_eq!(event.seq(), index as u64 + 1, "{events:?}");
    }
}
