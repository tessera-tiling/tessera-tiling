// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Moving a window between workspaces against the shipped `extension.js` loaded into a real
//! headless GNOME Shell: the `gnome-wayland` live session runs `<this test binary>`. Outside that
//! profile the test reports UNRUN and does nothing.
//!
//! `Applied` is only returned when the extension read back exactly the requested workspace for
//! the window; after each move the test also reads a fresh snapshot and asserts the window is on
//! the target workspace, moving it back through the adapter facet.

use tessera_backend::BackendOperation;
use tessera_backend::operation::OperationId;
use tessera_backend::registry::BackendFactory;
use tessera_backend_bridge::submit_move_to_workspace;
use tessera_backend_gnome::adapter::GnomeWaylandAdapter;
use tessera_backend_gnome::doubles::transport::submitted;

use crate::test_env;
use tessera_backend_gnome::doubles::gnome_live;
use tessera_backend_gnome::doubles::gnome_pointer::Pointer;

use gnome_live::{Client, applied, connect, socket, wait_for, window_titled};

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_window_moves_to_another_workspace_and_back_confirmed_by_the_shell() {
    if !test_env::require_profile("wayland_window_workspace_live", &["gnome-wayland"]) {
        return;
    }
    let _exclusive = crate::exclusive();
    let _shell = gnome_live::ShellState::observe();
    let (mut client, epoch) = connect(&socket());
    assert!(
        client
            .announced_operations()
            .contains(BackendOperation::WindowWorkspaceMove),
        "the real extension does not announce window_workspace_move"
    );

    let dir = tempfile::tempdir().unwrap();
    Pointer::on_the_first_monitor(dir.path());
    let _window = Client::spawn(&[], dir.path(), "tessera-move-live");
    let window = window_titled(&mut client, "tessera-move-live");

    let read = wait_for("at least two workspaces", || {
        let read = client.fetch_workspaces().ok()?;
        (read.workspaces.len() >= 2).then_some(read)
    });
    let from = read.active;
    let to = read
        .workspaces
        .iter()
        .map(|entry| entry.id)
        .find(|id| *id != from)
        .expect("a second workspace");

    // The client path: applied only after the extension read the window's workspace back.
    applied(
        submitted(&mut client, |t| {
            submit_move_to_workspace(t, epoch, OperationId::FIRST, window.window, to)
        })
        .unwrap(),
    );
    wait_for(
        "the snapshot to list the window on the target workspace",
        || {
            let snapshot = client.fetch_snapshot().ok()?;
            (snapshot.window(window.window)?.membership == to.into()).then_some(())
        },
    );

    // The adapter facet answers the same through a driver, and the move back is confirmed too.
    let adapter = GnomeWaylandAdapter::with_client(client);
    let probe = adapter.probe();
    assert!(probe.is_available(), "{probe:?}");
    let driver = adapter.open(&probe).unwrap();
    let facet = driver
        .window_workspace_move()
        .expect("window_workspace_move offered");
    applied(facet.move_window_to(window.window, from).unwrap());
    wait_for("the Shell to list the window back on its workspace", || {
        let snapshot = adapter.client().lock().unwrap().fetch_snapshot().ok()?;
        (snapshot.window(window.window)?.membership == from.into()).then_some(())
    });
}
