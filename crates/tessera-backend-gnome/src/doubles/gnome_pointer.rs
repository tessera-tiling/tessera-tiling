// SPDX-License-Identifier: GPL-3.0-or-later
//! The pointer of a live GNOME Shell, moved inside Mutter.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

/// One RemoteDesktop pointer session. Each stdin line `x y` moves the pointer there; `x1 y1 x2 y2`
/// presses at the first point, drags to the second and releases. The answer to each line is `ok`.
/// Mutter ignores the drag of every second short-lived session, so a test that drags more than once
/// keeps its session.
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
def btn(down): call(s, S, "NotifyPointerButton", GLib.Variant("(ib)", (272, down)))
x = y = 0
dragged = False
def walk(tx, ty):
    # The Shell stops the pointer at the right end of the top bar, so change the monitor below it.
    for point in ((x, 540), (tx, 540), (tx, ty)): step(*point)
    time.sleep(0.3)
def step(tx, ty):
    global x, y
    while x != tx or y != ty:
        dx = max(-50, min(50, tx - x)); dy = max(-50, min(50, ty - y))
        rel(dx, dy); x += dx; y += dy
held = False
try:
    # To the origin, one axis at a time. Mutter keeps the pointer on its monitor when a move would
    # end outside all of them, so a move up and left stays at the top left corner of a second monitor.
    for _ in range(20): rel(-300, 0)
    for _ in range(20): rel(0, -300)
    for line in sys.stdin:
        if line.strip() in ("press", "release"):
            held = line.strip() == "press"
            dragged = True
            btn(held)
            time.sleep(0.1)
            print("ok", flush=True)
            continue
        start, end = list(map(int, line.split()))[:2], list(map(int, line.split()))[2:]
        if held: step(*start)
        else: walk(*start)
        if end:
            dragged = True
            btn(True)
            try:
                time.sleep(0.25)
                for _ in range(20): rel((end[0] - x) / 20, (end[1] - y) / 20)
                x, y = end
                time.sleep(0.3)
            finally:
                btn(False)
        print("ok", flush=True)
finally:
    # A press beside a window opens a menu of the Shell, which holds the input of every later test.
    try:
        if held: btn(False)
        if dragged:
            for down in (True, False): call(s, S, "NotifyKeyboardKeysym", GLib.Variant("(ub)", (0xff1b, down)))
            time.sleep(0.3)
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
    pub fn on_the_first_monitor(dir: &Path) -> Self {
        let mut pointer = Self::start(dir);
        pointer.move_to(960, 540);
        pointer
    }

    pub fn move_to(&mut self, x: i32, y: i32) {
        self.send(&format!("{x} {y}"));
    }

    /// Starts a grab at the current point.
    pub fn press_at(&mut self, x: i32, y: i32) {
        self.move_to(x, y);
        self.send("press");
    }

    /// Ends the grab without travelling through the middle of the monitor.
    pub fn release_at(&mut self, x: i32, y: i32) {
        self.move_to(x, y);
        self.send("release");
    }

    /// Presses at `from`, drags to `to`, releases; returns when the release was delivered.
    pub fn drag(&mut self, from: (i32, i32), to: (i32, i32)) {
        self.send(&format!("{} {} {} {}", from.0, from.1, to.0, to.1));
    }

    fn send(&mut self, line: &str) {
        let input = self.input.as_mut().expect("the pointer session is open");
        writeln!(input, "{line}")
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
        if std::thread::panicking() {
            ShellState::record("before pointer cleanup");
        }
        drop(self.input.take());
        let _ = self.child.wait();
    }
}

/// Capture the input grab before a test acts and again if it unwinds. Eval is available
/// on the headless test Shell only. A refused probe must preserve the original failure.
pub struct ShellState;

impl ShellState {
    #[must_use]
    pub fn observe() -> Self {
        Self::record("before input");
        Self
    }

    pub fn record(phase: &str) {
        let query = r"(() => {
            const [x, y] = global.get_pointer();
            const monitor = Main.layoutManager.monitors.findIndex(m =>
                x >= m.x && x < m.x + m.width && y >= m.y && y < m.y + m.height);
            return {actionMode: Main.actionMode, modalCount: Main.modalCount, monitor, x, y};
        })()";
        match super::gnome_live::gdbus("/org/gnome/Shell", "org.gnome.Shell.Eval", &[query]) {
            Ok(out) => eprintln!(
                "Shell {phase}: {}{}",
                String::from_utf8_lossy(&out.stdout).trim(),
                String::from_utf8_lossy(&out.stderr).trim()
            ),
            Err(error) => eprintln!("Shell {phase}: {error}"),
        }
    }
}

impl Drop for ShellState {
    fn drop(&mut self) {
        if std::thread::panicking() {
            Self::record("on failure");
        }
    }
}
