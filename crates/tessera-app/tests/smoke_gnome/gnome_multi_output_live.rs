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

/// Presses Super and the key code of the first argument inside Mutter.
const SUPER_KEY_PY: &str = r#"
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
time.sleep(0.5)
key = int(sys.argv[1])
for code, down in [(125, True), (key, True), (key, False), (125, False)]:
    call(s, S, "NotifyKeyboardKeycode", GLib.Variant("(ub)", (code, down)))
    time.sleep(0.1)
time.sleep(1)
call(s, S, "Stop")
"#;

/// Super with these goes to the next and the previous workspace of GNOME.
const PAGE_DOWN: &str = "109";
const PAGE_UP: &str = "104";

/// `workspaces-only-on-primary` of the Shell, given back on drop.
struct OnlyOnPrimary;

impl OnlyOnPrimary {
    fn set(&self, value: &str) {
        self.run(&[
            "set",
            "org.gnome.mutter",
            "workspaces-only-on-primary",
            value,
        ]);
        std::thread::sleep(Duration::from_secs(2));
    }

    fn run(&self, args: &[&str]) {
        let status = Command::new("gsettings").args(args).status().unwrap();
        assert!(status.success(), "gsettings {args:?}");
    }
}

impl Drop for OnlyOnPrimary {
    fn drop(&mut self) {
        self.run(&["reset", "org.gnome.mutter", "workspaces-only-on-primary"]);
    }
}

/// The program with the configuration of one test.
struct Program<'a>(&'a Path);

impl Program<'_> {
    fn run(&self, args: &[&str]) -> Command {
        let mut command = tessera(
            env!("CARGO_BIN_EXE_tessera"),
            env!("CARGO_TARGET_TMPDIR"),
            self.0,
        );
        command.args(args);
        command
    }

    fn start(&self, log: &Path) -> Controller {
        let log = std::fs::File::create(log).unwrap();
        Controller(
            self.run(&["--autostart", "--tiling-enabled", "--log"])
                .stdout(Stdio::from(log.try_clone().unwrap()))
                .stderr(Stdio::from(log))
                .spawn()
                .expect("the tessera binary starts"),
        )
    }

    fn act(&self, action: &str) {
        wait_for(&format!("tessera do {action}"), || {
            let out = self.run(&["do", action]).output().ok();
            out.filter(|out| out.status.success())
        });
    }
}

/// The frames of `ids` once they fill the second output without an overlap.
fn tiled_on_the_second(ids: &[u64]) -> Option<Vec<Rect>> {
    let frames = observed_frames(&socket(), ids)?;
    let there = frames.iter().all(|f| f.x() >= SECOND_OUTPUT_X);
    let area: u32 = frames.iter().map(|f| f.width() * f.height()).sum();
    (there && !crate::live_harness::any_overlap(&frames) && area > 1900 * 1000).then_some(frames)
}

fn press_super(dir: &Path, key: &str) {
    let script = dir.join("super_key.py");
    std::fs::write(&script, SUPER_KEY_PY).unwrap();
    let status = Command::new("python3").arg(&script).arg(key).status();
    assert!(status.unwrap().success());
}

/// With workspaces only on the primary monitor, the default of GNOME, the second one shows the same
/// windows on every workspace: they are tiled, and a workspace switch does not move them.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_second_output_keeps_its_tiles_whatever_the_workspaces_do() {
    if !test_env::require_profile("gnome_multi_output_live", &["gnome-wayland"]) {
        return;
    }
    let only_on_primary = OnlyOnPrimary;
    only_on_primary.set("true");
    let (dir, config) = crate::gnome_drag_retile_live::scratch();
    // The card with the layout takes the keyboard focus on GNOME, and `toggle-sticky` needs it.
    std::fs::write(
        config.join("tessera").join("tessera.yml"),
        "enables-layout-hud: false\nenables-layout-hud-on-space-change: false\n",
    )
    .unwrap();
    let (mut observer, _epoch) = connect_observer(&socket());
    // GNOME offers a second workspace only while the first one holds a window of the primary output.
    let mut pointer = Pointer::start(&dir);
    pointer.move_to(960, 540);
    let _first = Client::spawn(&[], &dir, "tessera-ws-first");
    let first = window_titled(&mut observer, "tessera-ws-first");
    assert!(first.frame.x() < SECOND_OUTPUT_X, "{first:?}");
    pointer.move_to(SECOND_OUTPUT_X + 960, 540);
    let mut ids = Vec::new();
    let mut windows = Vec::new();
    for title in ["tessera-ws-a", "tessera-ws-b"] {
        windows.push(Client::spawn(&[], &dir, title));
        ids.push(window_titled(&mut observer, title).window.raw());
    }
    let program = Program(&config);
    let _controller = program.start(&dir.join("tessera.log"));
    let tiled = tiled_on_the_second;
    // The frames after everything that is under way has settled.
    let settled = |ids: &[u64]| {
        std::thread::sleep(Duration::from_secs(3));
        observed_frames(&socket(), ids).unwrap()
    };

    let first = wait_for("the second output tiled", || tiled(&ids));
    program.act("swap-main");
    let swapped = wait_for("the two windows swapped", || {
        tiled(&ids).filter(|now| now[0] == first[1] && now[1] == first[0])
    });
    let old = observer.fetch_snapshot().unwrap().workspace;
    press_super(&dir, PAGE_DOWN);
    let new = observer.fetch_snapshot().unwrap().workspace;
    assert_ne!(old, new, "the Shell did not switch the workspace");
    assert_eq!(settled(&ids), swapped, "the switch moved windows");

    windows.push(Client::spawn(&[], &dir, "tessera-ws-c"));
    ids.push(window_titled(&mut observer, "tessera-ws-c").window.raw());
    let three = wait_for("a third window tiled with the two", || tiled(&ids));
    eprintln!("two {swapped:?}, three {three:?}");

    // The window that has the focus is the third one.
    program.act("toggle-sticky");
    wait_for("the two others alone in the layout", || {
        tiled(&ids[..2]).filter(|now| *now == swapped)
    });
    let pinned = window_titled(&mut observer, "tessera-ws-c");
    assert!(pinned.state.sticky.is_known_true(), "{pinned:?}");
    // The second output has workspaces now and shows the arrangement of the active one, which is not
    // the first. What it showed comes back with the setting.
    only_on_primary.set("false");
    settled(&ids[..2]);
    assert!(tiled(&ids[..2]).is_some(), "not tiled with workspaces");
    let pinned = window_titled(&mut observer, "tessera-ws-c");
    assert!(pinned.state.sticky.is_known_true(), "{pinned:?}");
    only_on_primary.set("true");
    assert_eq!(settled(&ids[..2]), swapped, "the setting moved windows");
    program.act("toggle-sticky");
    let three = wait_for("the three tiled again", || tiled(&ids));

    press_super(&dir, PAGE_UP);
    assert_eq!(observer.fetch_snapshot().unwrap().workspace, old);
    assert_eq!(settled(&ids), three, "the way back moved windows");
}

/// A window of a monitor without workspaces stays when it is sent to one, and the request fails.
/// Once the Shell gives workspaces to that monitor, the running program sends the window.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_window_of_the_second_output_goes_to_a_workspace_only_when_it_has_them() {
    if !test_env::require_profile("gnome_multi_output_live", &["gnome-wayland"]) {
        return;
    }
    let only_on_primary = OnlyOnPrimary;
    only_on_primary.set("true");
    let (dir, config) = crate::gnome_drag_retile_live::scratch();
    std::fs::write(
        config.join("tessera").join("tessera.yml"),
        "enables-layout-hud: false\nenables-layout-hud-on-space-change: false\n",
    )
    .unwrap();
    let (mut observer, _epoch) = connect_observer(&socket());
    // GNOME offers a second workspace only while the first one holds a window of the primary output.
    let mut pointer = Pointer::start(&dir);
    pointer.move_to(960, 540);
    let _first = Client::spawn(&[], &dir, "tessera-mv-first");
    let first = window_titled(&mut observer, "tessera-mv-first");
    assert!(first.frame.x() < SECOND_OUTPUT_X, "{first:?}");
    pointer.move_to(SECOND_OUTPUT_X + 960, 540);
    let _sent = Client::spawn(&[], &dir, "tessera-mv-sent");
    let id = window_titled(&mut observer, "tessera-mv-sent").window.raw();
    let program = Program(&config);
    let _controller = program.start(&dir.join("tessera.log"));
    let tiled = wait_for("the second output tiled", || tiled_on_the_second(&[id]));

    let old = observer.fetch_snapshot().unwrap().workspace;
    let refused = program.run(&["do", "throw-space-2"]).output().unwrap();
    eprintln!("refused: {refused:?}");
    // The active workspace went to the other one and came back within two seconds.
    for _ in 0..20 {
        assert_eq!(observer.fetch_snapshot().unwrap().workspace, old);
        std::thread::sleep(Duration::from_millis(150));
    }
    assert!(
        !refused.status.success(),
        "the request says that it is done"
    );
    assert_eq!(tiled_on_the_second(&[id]), Some(tiled));

    only_on_primary.set("false");
    let before = window_titled(&mut observer, "tessera-mv-sent").membership;
    program.act("throw-space-2");
    let sent = wait_for("the window on the other workspace", || {
        let now = window_titled(&mut observer, "tessera-mv-sent").membership;
        (now != before).then_some(now)
    });
    eprintln!("before {before:?}, sent {sent:?}");
}

/// The second monitor shows the first workspace, so its layout comes back from there although the
/// program starts while another workspace is active.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_restart_on_another_workspace_keeps_the_layout_of_the_second_output() {
    if !test_env::require_profile("gnome_multi_output_live", &["gnome-wayland"]) {
        return;
    }
    let only_on_primary = OnlyOnPrimary;
    only_on_primary.set("true");
    let (dir, config) = crate::gnome_drag_retile_live::scratch();
    std::fs::write(
        config.join("tessera").join("tessera.yml"),
        "per-workspace-layouts: true\nindependent-layouts-per-output: true\n\
         focus-follows-mouse: true\nlayouts:\n  - tall\n  - wide\n\
         enables-layout-hud: false\nenables-layout-hud-on-space-change: false\n",
    )
    .unwrap();
    let (mut observer, _epoch) = connect_observer(&socket());
    let mut pointer = Pointer::start(&dir);
    pointer.move_to(960, 540);
    let _first = Client::spawn(&[], &dir, "tessera-re-first");
    let first = window_titled(&mut observer, "tessera-re-first");
    assert!(first.frame.x() < SECOND_OUTPUT_X, "{first:?}");
    pointer.move_to(SECOND_OUTPUT_X + 960, 540);
    let titles = ["tessera-re-a", "tessera-re-b"];
    let _windows = titles.map(|title| Client::spawn(&[], &dir, title));
    let ids = titles.map(|title| window_titled(&mut observer, title).window.raw());

    let program = Program(&config);
    let stacked_there = || tiled_on_the_second(&ids).filter(|pair| stacked(pair));
    let controller = program.start(&dir.join("tessera.log"));
    wait_for("the second output side by side", || {
        tiled_on_the_second(&ids).filter(|pair| side_by_side(pair))
    });
    program.act("cycle-layout");
    let chosen = wait_for("the second output stacked", stacked_there);
    let old = observer.fetch_snapshot().unwrap().workspace;
    press_super(&dir, PAGE_DOWN);
    let new = observer.fetch_snapshot().unwrap().workspace;
    assert_ne!(old, new, "the Shell did not switch the workspace");
    // The save of the layout is delayed.
    std::thread::sleep(Duration::from_secs(3));
    drop(controller);

    let _controller = program.start(&dir.join("tessera-2.log"));
    // Already set, so it only shows that the program answers. It has placed the windows by then.
    program.act("arrangement-independent-per-output");
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(stacked_there(), Some(chosen), "after the restart");
}
