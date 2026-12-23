// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! A window dragged with the pointer reaches the client as a drag began and a drag ended, against the
//! shipped `extension.js` in a real headless GNOME Shell: `the gnome-wayland live session <this test
//! binary>`. The pointer is injected inside Mutter (RemoteDesktop), so the move starts the compositor's own
//! grab. Outside that profile the test reports UNRUN and does nothing.

use tessera_backend_gnome::protocol::GnomeEvent;

use crate::test_env;
use tessera_backend_gnome::doubles::gnome_live;
use tessera_backend_gnome::doubles::gnome_pointer::Pointer;

use gnome_live::{Client, connect, socket, wait_for, window_titled};

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_window_dragged_with_the_pointer_is_reported_as_began_and_ended() {
    if !test_env::require_profile("wayland_drag_live", &["gnome-wayland"]) {
        return;
    }
    let _exclusive = crate::exclusive();
    let _shell = gnome_live::ShellState::observe();
    let (mut client, _epoch) = connect(&socket());
    let dir = tempfile::tempdir().unwrap();
    let mut pointer = Pointer::on_the_first_monitor(dir.path());
    let _window = Client::spawn(&[], dir.path(), "tessera-drag-live");
    let info = window_titled(&mut client, "tessera-drag-live");
    assert!(
        (0..1920).contains(&info.frame.x()),
        "drag fixture opened off the first monitor: {:?}",
        info.frame
    );
    let _ = client.drain_events();

    // The title bar of the client-side-decorated window: its top edge plus half a bar.
    let x = info.frame.x() + i32::try_from(info.frame.width()).unwrap() / 2;
    let y = info.frame.y() + 20;
    pointer.drag((x, y), (x + 120, y + 90));

    let mut seen = Vec::new();
    wait_for("a drag began and a drag ended", || {
        seen.extend(client.drain_events());
        let began = seen
            .iter()
            .any(|e| matches!(e, GnomeEvent::WindowDragBegan { window_id, .. } if *window_id == info.window.raw()));
        let ended = seen
            .iter()
            .any(|e| matches!(e, GnomeEvent::WindowDragEnded { window_id, .. } if *window_id == info.window.raw()));
        (began && ended).then_some(())
    });
}
