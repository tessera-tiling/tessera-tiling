// SPDX-License-Identifier: GPL-3.0-or-later
//! The pointer of a live GNOME Shell, moved inside Mutter.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

/// One RemoteDesktop pointer session: each stdin line `x y` moves the pointer there, then prints `ok`.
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
    call(s, S, "NotifyPointerMotionRelative", GLib.Variant("(dd)", (float(dx), float(dy))))
    time.sleep(0.02)
x = y = 0
try:
    # One axis at a time: a move that also pushes past the top edge does not reach the other output.
    for _ in range(20): rel(-300, 0)
    for _ in range(20): rel(0, -300)
    for line in sys.stdin:
        tx, ty = map(int, line.split())
        while x != tx or y != ty:
            dx = max(-50, min(50, tx - x)); dy = max(-50, min(50, ty - y))
            rel(dx, dy); x += dx; y += dy
        time.sleep(0.3)
        print("ok", flush=True)
finally:
    call(s, S, "Stop")
"#;

/// The pointer of the live Shell. It stays where it was moved last.
pub struct Pointer {
    child: Child,
    input: Option<ChildStdin>,
    done: BufReader<ChildStdout>,
}

impl Pointer {
    pub fn start(dir: &Path) -> Self {
        let script = dir.join("pointer.py");
        std::fs::write(&script, POINTER_PY).unwrap();
        let mut child = Command::new("python3")
            .arg(&script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("python3 with PyGObject is part of the GNOME image");
        let input = child.stdin.take();
        let done = BufReader::new(child.stdout.take().unwrap());
        Self { child, input, done }
    }

    /// Puts the pointer on the first monitor, whose top left corner is the origin. Mutter opens a
    /// new window on the monitor under the pointer, and by default only this one has workspaces.
    pub fn on_the_first_monitor(dir: &Path) {
        Self::start(dir).move_to(960, 540);
    }

    pub fn move_to(&mut self, x: i32, y: i32) {
        let input = self.input.as_mut().expect("the pointer session is open");
        writeln!(input, "{x} {y}")
            .and_then(|()| input.flush())
            .expect("the pointer script is running");
        let mut reply = String::new();
        self.done.read_line(&mut reply).unwrap();
        assert_eq!(
            reply.trim(),
            "ok",
            "the pointer script failed (see its stderr)"
        );
    }
}

impl Drop for Pointer {
    fn drop(&mut self) {
        drop(self.input.take());
        let _ = self.child.wait();
    }
}
