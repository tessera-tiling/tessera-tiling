// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! End-to-end GNOME drag-retile acceptance: on a real (headless or private native)
//! GNOME Shell through the shipped extension, the real `tessera` binary tiles two windows and,
//! after the pointer drags one of them:
//!
//! 1. released in an area with no other window under the pointer, it is back in its planned cell
//!    within one second (the drag does not pin it where the user let go);
//! 2. released over the other tiled window, the two exchange cells.
//!
//! The frames are read from the Shell by a read-only observer connection, never from what Tessera
//! says it sent, and the pointer is injected inside Mutter (RemoteDesktop), so the compositor runs
//! its own grab exactly as for a mouse.
//!
//! Only runs in a GNOME Wayland session (the `gnome-wayland` live session); elsewhere
//! it prints the `UNRUN` line the gate collects and returns.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use tessera_core::geometry::Rect;

use crate::common;
use crate::live_harness;
use common::test_env;
use gnome_live::{
    Client, connect_observer, observed_frames, observed_windows, socket, wait_for, window_titled,
};
use live_harness::{Controller, any_overlap, tessera};
use tessera_backend_gnome::doubles::gnome_live;

/// The drop must be handled within this budget; the acceptance line says one second.
const RETILE_BUDGET: Duration = Duration::from_secs(1);
/// How long a frame pair may take before the test calls it a failure (not a budget: a failure well
/// past one second still prints the measured time).
const GIVE_UP: Duration = Duration::from_secs(5);

/// One RemoteDesktop pointer session for the whole test, as the user has one mouse: each stdin
/// line `x1 y1 x2 y2` presses at (x1, y1), drags to (x2, y2) and releases, then prints `ok`.
/// The same mechanism the backend's live drag test uses, so the compositor starts its own grab.
/// Mutter ignores the drag of every second short-lived session, so the session must not be
/// recreated between drags.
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
def slide(dx, dy, steps=20):
    for _ in range(steps):
        rel(dx / steps, dy / steps)
def btn(down): call(s, S, "NotifyPointerButton", GLib.Variant("(ib)", (272, down)))
x = y = 0
def walk(tx, ty):
    global x, y
    while x != tx or y != ty:
        dx = max(-50, min(50, tx - x)); dy = max(-50, min(50, ty - y))
        rel(dx, dy); x += dx; y += dy
try:
    # Clamp the pointer to the screen origin once.
    for _ in range(80): rel(-300, -300)
    for line in sys.stdin:
        x1, y1, x2, y2 = map(int, line.split())
        walk(x1, y1)
        time.sleep(0.3)
        btn(True); time.sleep(0.25)
        slide(x2 - x1, y2 - y1); x, y = x2, y2
        time.sleep(0.3); btn(False)
        print("ok", flush=True)
finally:
    call(s, S, "Stop")
"#;

pub(crate) fn scratch() -> (PathBuf, PathBuf) {
    let dir =
        std::env::temp_dir().join(format!("tessera-gnome-drag-retile-{}", std::process::id()));
    let config = dir.join("config");
    std::fs::create_dir_all(config.join("tessera")).unwrap();
    // Dropping on another tiled window swaps only with this preference on (default is off);
    // the rest keeps the run quiet.
    std::fs::write(
        config.join("tessera").join("tessera.yml"),
        "mouse-swaps-windows: true\nnotification-style: hud\nhud-duration-ms: 2000\n",
    )
    .unwrap();
    (dir, config)
}

/// The fixture chain the live harness needs, asserted with a readable reason instead of a
/// silent 40 s timeout: the client script is `python3` with PyGObject + GTK4, and it must inherit
/// the Shell's Wayland socket from this process.
pub(crate) fn assert_fixture_ready() {
    for key in ["WAYLAND_DISPLAY", "XDG_RUNTIME_DIR"] {
        assert!(
            std::env::var_os(key).is_some(),
            "the live run must inherit {key} from the GNOME session"
        );
    }
    let probe = Command::new("python3")
        .args(["-c", "import gi; gi.require_version('Gtk','4.0'); from gi.repository import Gtk; gi.require_version('Gio','2.0'); from gi.repository import Gio"])
        .output()
        .expect("python3 with PyGObject is part of the GNOME image");
    assert!(
        probe.status.success(),
        "python3 cannot import PyGObject GTK4+Gio, so no client window can appear: {}",
        String::from_utf8_lossy(&probe.stderr)
    );
}

fn same(a: Rect, b: Rect) -> bool {
    (a.x() - b.x()).abs() <= 2
        && (a.y() - b.y()).abs() <= 2
        && a.width().abs_diff(b.width()) <= 2
        && a.height().abs_diff(b.height()) <= 2
}

fn frames_are(frames: &[Rect], expected: &[Rect]) -> bool {
    frames.len() == expected.len() && frames.iter().zip(expected).all(|(a, b)| same(*a, *b))
}

/// Polls the Shell for the frames of `ids` until `ready` holds or `within` runs out. Returns the
/// last frames read and how long the accepted pair took.
fn poll(
    within: Duration,
    ids: &[u64],
    mut ready: impl FnMut(&[Rect]) -> bool,
) -> (Vec<Rect>, Option<Duration>) {
    let start = Instant::now();
    let mut last = Vec::new();
    loop {
        if let Some(frames) = observed_frames(&socket(), ids) {
            last = frames;
            if ready(&last) {
                return (last, Some(start.elapsed()));
            }
        }
        if start.elapsed() >= within {
            return (last, None);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The last lines of the daemon log, for a failure message.
fn log_of(dir: &Path) -> String {
    let text = std::fs::read_to_string(dir.join("tessera.log")).unwrap_or_default();
    let tail: String = text.chars().rev().take(4000).collect();
    tail.chars().rev().collect()
}

/// Every window the Shell lists now, named, so a failure shows what the compositor really holds
/// (an absent fixture, a missing title, a window on another workspace) instead of only the expected
/// frames.
fn snapshot_dump() -> String {
    match observed_windows(&socket()) {
        Some(windows) if !windows.is_empty() => windows
            .iter()
            .map(|(id, frame)| format!("  window {id}: {frame:?}"))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => "  the Shell lists no window (or refused the observer read)".to_owned(),
    }
}

/// The one pointer session; dropping it stops the session.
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

    /// Presses at `from`, drags to `to`, releases; returns when the release was delivered.
    fn drag(&mut self, from: (i32, i32), to: (i32, i32)) {
        use std::io::{BufRead, Write};
        let input = self.input.as_mut().expect("the pointer session is open");
        writeln!(input, "{} {} {} {}", from.0, from.1, to.0, to.1)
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

fn centre(frame: Rect) -> (i32, i32) {
    (
        frame.x() + i32::try_from(frame.width() / 2).unwrap(),
        frame.y() + i32::try_from(frame.height() / 2).unwrap(),
    )
}

fn title_bar(frame: Rect) -> (i32, i32) {
    (
        frame.x() + i32::try_from(frame.width() / 2).unwrap(),
        frame.y() + 20,
    )
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_dragged_window_returns_to_its_cell_and_a_drop_over_another_swaps_cells() {
    if !test_env::require_profile("gnome_drag_retile_live", &["gnome-wayland"]) {
        return;
    }
    let (dir, config) = scratch();
    assert_fixture_ready();

    // The named diagnosis of this run: the fixture windows, the controller binary the extension
    // must admit in peers.json, and the socket of the shipped extension.
    eprintln!(
        "drag-retile fixture: windows {:?}, controller {}, socket {}, dir {}",
        ["tessera-retile-a", "tessera-retile-b"],
        env!("CARGO_BIN_EXE_tessera"),
        socket().display(),
        dir.display()
    );

    let titles = ["tessera-retile-a", "tessera-retile-b"];
    let _windows = [
        Client::spawn(&[], &dir, titles[0]),
        Client::spawn(&[], &dir, titles[1]),
    ];

    // Identify both windows while no daemon holds the controller slot.
    let (mut observer, _epoch) = connect_observer(&socket());
    let ids: Vec<u64> = titles
        .iter()
        .map(|title| window_titled(&mut observer, title).window.raw())
        .collect();
    drop(observer);

    // Control: with no Tessera running the two windows overlap where Mutter places them; without
    // this, "apart" below would prove nothing.
    std::thread::sleep(Duration::from_millis(2000));
    let before = observed_frames(&socket(), &ids).expect("the Shell lists both windows");
    assert!(
        any_overlap(&before),
        "control: the windows already sit apart without Tessera: {before:?}"
    );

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

    wait_for("the two windows tiled apart", || {
        let frames = observed_frames(&socket(), &ids)?;
        let apart = !any_overlap(&frames);
        let moved = frames.iter().zip(&before).filter(|(a, b)| a != b).count();
        (apart && moved >= 1).then_some(())
    });
    let cells = observed_frames(&socket(), &ids).expect("the Shell lists both tiled windows");
    eprintln!("tiled cells (windows {ids:?}): {cells:?}");
    let (a, b) = (cells[0], cells[1]);
    assert!(
        a.width() > 100 && a.height() > 100 && b.width() > 100 && b.height() > 100,
        "a tiled window collapsed: {cells:?}"
    );
    assert!(
        !same(a, b),
        "the two tiled cells are indistinguishable, so a swap could not be proven: {cells:?}"
    );

    // 1) Drag A and release where no other window is under the pointer (inside A's own half, so
    // not over B): A must be back in its planned cell, and B must not move.
    let mut pointer = Pointer::start(&dir);
    pointer.drag(
        title_bar(a),
        (a.x() + i32::try_from(a.width() / 4).unwrap(), centre(a).1),
    );
    let (frames, taken) = poll(GIVE_UP, &ids, |frames| frames_are(frames, &cells));
    let taken = taken.unwrap_or_else(|| {
        panic!(
            "the dragged window did not return to its cell: expected {cells:?}, observed {frames:?}\n--- windows the Shell lists ---\n{}\n--- tessera log ---\n{}",
            snapshot_dump(),
            log_of(&dir)
        )
    });
    eprintln!("retile observed after {taken:?}: {frames:?}");
    assert!(
        taken <= RETILE_BUDGET,
        "the dragged window returned to its cell after {taken:?}, over the {RETILE_BUDGET:?} budget: {frames:?}"
    );

    // 2) Drag A over B: the two must exchange cells. Their cells differ (proven above), so an
    // unchanged layout cannot pass this.
    let expected = [b, a];
    pointer.drag(title_bar(cells[0]), centre(cells[1]));
    let (frames, taken) = poll(GIVE_UP, &ids, |frames| frames_are(frames, &expected));
    let taken = taken.unwrap_or_else(|| {
        panic!(
            "a drop over the other window did not swap cells: expected {expected:?}, observed {frames:?}\n--- windows the Shell lists ---\n{}\n--- tessera log ---\n{}",
            snapshot_dump(),
            log_of(&dir)
        )
    });
    eprintln!("swap observed after {taken:?}: {frames:?}");
}
