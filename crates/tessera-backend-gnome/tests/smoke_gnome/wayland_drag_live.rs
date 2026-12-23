// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! A window dragged with the pointer reaches the client as a drag began and a drag ended, against the
//! shipped `extension.js` in a real headless GNOME Shell: `the gnome-wayland live session <this test
//! binary>`. The pointer is injected inside Mutter (RemoteDesktop), so the move starts the compositor's own
//! grab. Outside that profile the test reports UNRUN and does nothing.

use std::fs;
use std::process::Command;

use tessera_backend_gnome::protocol::GnomeEvent;

use crate::test_env;
use tessera_backend_gnome::doubles::gnome_live;

use gnome_live::{Client, connect, socket, wait_for, window_titled};

/// Presses at (x, y) from the screen origin, drags by (dx, dy) and releases, as Mutter's own pointer.
const POINTER_PY: &str = r#"
import sys, time, gi
gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib
D = "org.gnome.Mutter.RemoteDesktop"; S = D + ".Session"
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
def call(p, i, m, a=None):
    r = bus.call_sync(D, p, i, m, a, None, Gio.DBusCallFlags.NONE, 20000, None)
    return r.unpack() if r else ()
s = call("/org/gnome/Mutter/RemoteDesktop", D, "CreateSession")[0]
call(s, S, "Start")
def rel(dx, dy):
    call(s, S, "NotifyPointerMotionRelative", GLib.Variant("(dd)", (float(dx), float(dy)))); time.sleep(0.02)
def btn(down): call(s, S, "NotifyPointerButton", GLib.Variant("(ib)", (272, down)))
try:
    x, y, dx, dy = map(int, sys.argv[1:5])
    # One axis at a time: a move that also pushes past the top edge does not reach the other monitor.
    for _ in range(60): rel(-200, 0)
    for _ in range(60): rel(0, -200)
    for _ in range(x // 50): rel(50, 0)
    for _ in range(y // 50): rel(0, 50)
    rel(x % 50, y % 50); time.sleep(0.3)
    btn(True); time.sleep(0.2)
    for _ in range(20): rel(dx / 20, dy / 20); time.sleep(0.03)
    time.sleep(0.3); btn(False)
finally:
    call(s, S, "Stop")
"#;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_window_dragged_with_the_pointer_is_reported_as_began_and_ended() {
    if !test_env::require_profile("wayland_drag_live", &["gnome-wayland"]) {
        return;
    }
    let _exclusive = crate::exclusive();
    let (mut client, _epoch) = connect(&socket());
    let dir = tempfile::tempdir().unwrap();
    let _window = Client::spawn(&[], dir.path(), "tessera-drag-live");
    let info = window_titled(&mut client, "tessera-drag-live");
    let _ = client.drain_events();

    let script = dir.path().join("pointer.py");
    fs::write(&script, POINTER_PY).unwrap();
    // The title bar of the client-side-decorated window: its top edge plus half a bar.
    let x = info.frame.x() + i32::try_from(info.frame.width()).unwrap() / 2;
    let y = info.frame.y() + 20;
    let status = Command::new("python3")
        .arg(&script)
        .args([x, y, 120, 90].map(|v| v.to_string()))
        .status()
        .expect("python3 with PyGObject is part of the gnome-session image");
    assert!(status.success(), "the pointer script failed");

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
