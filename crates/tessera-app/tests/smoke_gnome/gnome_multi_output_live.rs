// SPDX-License-Identifier: GPL-3.0-or-later
//! Tier 4: with two outputs, the layout command acts on the output under the pointer, not on the
//! output of the focused window. The live GNOME Shell runs two 1920x1080 virtual monitors side by
//! side; Mutter places a new window on the monitor under the pointer.

use std::io::{BufRead, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use tessera_core::geometry::Rect;

use crate::common::test_env;
use crate::live_harness::{Controller, tessera};
use tessera_backend_gnome::doubles::gnome_live::{
    Client, connect_observer, observed_frames, socket, wait_for, window_titled,
};

/// Left edge of the second virtual monitor of the live Shell.
const SECOND_OUTPUT_X: i32 = 1920;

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
    for _ in range(80): rel(-300, -300)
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

struct Pointer {
    child: std::process::Child,
    input: Option<std::process::ChildStdin>,
    done: std::io::BufReader<std::process::ChildStdout>,
}

impl Pointer {
    fn start(dir: &Path) -> Self {
        let script = dir.join("pointer.py");
        std::fs::write(&script, POINTER_PY).unwrap();
        let mut child = Command::new("python3")
            .arg(&script)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("python3 with PyGObject is part of the GNOME image");
        let input = child.stdin.take();
        let done = std::io::BufReader::new(child.stdout.take().unwrap());
        Self { child, input, done }
    }

    fn move_to(&mut self, x: i32, y: i32) {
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

/// Side by side (`tall` with two windows) or one above the other (`wide`).
fn side_by_side(pair: &[Rect]) -> bool {
    (pair[0].y() - pair[1].y()).abs() <= 2 && (pair[0].x() - pair[1].x()).abs() > 2
}

fn stacked(pair: &[Rect]) -> bool {
    (pair[0].x() - pair[1].x()).abs() <= 2 && (pair[0].y() - pair[1].y()).abs() > 2
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn multi_output_layout_command_acts_on_the_pointer_output() {
    if !test_env::require_profile("gnome_multi_output_live", &["gnome-wayland"]) {
        return;
    }
    crate::gnome_drag_retile_live::assert_fixture_ready();
    let dir =
        std::env::temp_dir().join(format!("tessera-gnome-multi-output-{}", std::process::id()));
    let config = dir.join("config");
    std::fs::create_dir_all(config.join("tessera")).unwrap();
    std::fs::write(
        config.join("tessera").join("tessera.yml"),
        "focus-follows-mouse: true\nlayouts:\n  - tall\n  - wide\n",
    )
    .unwrap();

    // Second output first, so the last window opened (the focused one) is on the first output.
    let titles = [
        "tessera-mo-2a",
        "tessera-mo-2b",
        "tessera-mo-1a",
        "tessera-mo-1b",
    ];
    let mut pointer = Pointer::start(&dir);
    pointer.move_to(SECOND_OUTPUT_X + 960, 540);
    let mut windows = vec![
        Client::spawn(&[], &dir, titles[0]),
        Client::spawn(&[], &dir, titles[1]),
    ];
    let (mut observer, _epoch) = connect_observer(&socket());
    let mut ids: Vec<u64> = titles[..2]
        .iter()
        .map(|title| window_titled(&mut observer, title).window.raw())
        .collect();
    pointer.move_to(960, 540);
    windows.push(Client::spawn(&[], &dir, titles[2]));
    windows.push(Client::spawn(&[], &dir, titles[3]));
    ids.extend(
        titles[2..]
            .iter()
            .map(|title| window_titled(&mut observer, title).window.raw()),
    );
    drop(observer);

    let run = |args: &[&str]| {
        let mut command = tessera(
            env!("CARGO_BIN_EXE_tessera"),
            env!("CARGO_TARGET_TMPDIR"),
            &config,
        );
        command.args(args);
        command
    };
    let log = std::fs::File::create(dir.join("tessera.log")).unwrap();
    let _controller = Controller(
        run(&["--autostart", "--tiling-enabled", "--log"])
            .stdout(Stdio::from(log.try_clone().unwrap()))
            .stderr(Stdio::from(log))
            .spawn()
            .expect("the tessera binary starts"),
    );
    let tessera_do = |action: &str| {
        wait_for(&format!("tessera do {action}"), || {
            run(&["do", action])
                .output()
                .ok()
                .filter(|out| out.status.success())
        });
    };
    tessera_do("arrangement-independent-per-output");

    let split = |frames: Vec<Rect>| (frames[2..].to_vec(), frames[..2].to_vec());
    let (first, second) = wait_for("each output tiled side by side", || {
        let (first, second) = split(observed_frames(&socket(), &ids)?);
        let placed = first.iter().all(|f| f.x() < SECOND_OUTPUT_X)
            && second.iter().all(|f| f.x() >= SECOND_OUTPUT_X);
        (placed && side_by_side(&first) && side_by_side(&second)).then_some((first, second))
    });
    eprintln!("tiled: first {first:?}, second {second:?}");

    pointer.move_to(SECOND_OUTPUT_X + 960, 540);
    tessera_do("cycle-layout");
    let after = wait_for("the second output stacked", || {
        let (_, second) = split(observed_frames(&socket(), &ids)?);
        stacked(&second).then_some(second)
    });
    std::thread::sleep(Duration::from_secs(1));
    let (first_after, _) =
        split(observed_frames(&socket(), &ids).expect("the Shell lists the windows"));
    eprintln!("after: first {first_after:?}, second {after:?}");
    assert_eq!(
        first_after, first,
        "the layout command changed the output that holds the focused window"
    );
    drop(windows);
}

/// Presses Super+Page_Down, the shortcut of GNOME for the next workspace, inside Mutter.
const NEXT_WORKSPACE_PY: &str = r#"
import time, gi
gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib
D = "org.gnome.Mutter.RemoteDesktop"; S = D + ".Session"
bus = Gio.bus_get_sync(Gio.BusType.SESSION, None)
def call(p, i, m, a=None):
    r = bus.call_sync(D, p, i, m, a, None, Gio.DBusCallFlags.NONE, 20000, None)
    return r.unpack() if r else ()
s = call("/org/gnome/Mutter/RemoteDesktop", D, "CreateSession")[0]
call(s, S, "Start")
time.sleep(0.5)
for key, down in [(125, True), (109, True), (109, False), (125, False)]:
    call(s, S, "NotifyKeyboardKeycode", GLib.Variant("(ub)", (key, down)))
    time.sleep(0.1)
time.sleep(1)
call(s, S, "Stop")
"#;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_second_output_stays_tiled_across_a_workspace_switch() {
    if !test_env::require_profile("gnome_multi_output_live", &["gnome-wayland"]) {
        return;
    }
    let (dir, config) = crate::gnome_drag_retile_live::scratch();
    let mut pointer = Pointer::start(&dir);
    // GNOME offers a second workspace only while the first one holds a window.
    pointer.move_to(960, 540);
    let _first = Client::spawn(&[], &dir, "tessera-ws-first");
    let (mut observer, _epoch) = connect_observer(&socket());
    window_titled(&mut observer, "tessera-ws-first");
    pointer.move_to(SECOND_OUTPUT_X + 960, 540);
    let mut ids = Vec::new();
    let mut windows = Vec::new();
    for title in ["tessera-ws-a", "tessera-ws-b"] {
        windows.push(Client::spawn(&[], &dir, title));
        ids.push(window_titled(&mut observer, title).window.raw());
    }
    let log = std::fs::File::create(dir.join("tessera.log")).unwrap();
    let _controller = Controller(
        tessera(
            env!("CARGO_BIN_EXE_tessera"),
            env!("CARGO_TARGET_TMPDIR"),
            &config,
        )
        .args(["--autostart", "--tiling-enabled", "--log"])
        .stdout(Stdio::from(log.try_clone().unwrap()))
        .stderr(Stdio::from(log))
        .spawn()
        .expect("the tessera binary starts"),
    );
    let tiled = |ids: &[u64]| {
        let frames = observed_frames(&socket(), ids)?;
        let there = frames.iter().all(|f| f.x() >= SECOND_OUTPUT_X);
        (there && !crate::live_harness::any_overlap(&frames)).then_some(frames)
    };
    let before = wait_for("the second output tiled", || tiled(&ids));

    let active = |observer: &mut tessera_backend_gnome::client::GnomeIpcClient| {
        observer.fetch_snapshot().unwrap().workspace
    };
    let old = active(&mut observer);
    let script = dir.join("next_workspace.py");
    std::fs::write(&script, NEXT_WORKSPACE_PY).unwrap();
    assert!(
        Command::new("python3")
            .arg(&script)
            .status()
            .unwrap()
            .success()
    );
    let new = active(&mut observer);
    assert_ne!(old, new, "the Shell did not switch the workspace");
    std::thread::sleep(Duration::from_secs(2));
    let switched = observed_frames(&socket(), &ids).unwrap();
    eprintln!("switched {old:?} to {new:?}: before {before:?}, after {switched:?}");
    assert_eq!(
        switched, before,
        "the switch moved windows of the second output"
    );

    windows.push(Client::spawn(&[], &dir, "tessera-ws-c"));
    ids.push(window_titled(&mut observer, "tessera-ws-c").window.raw());
    let three = wait_for("a third window tiled with the two", || tiled(&ids));
    eprintln!("three windows: {three:?}");
}
