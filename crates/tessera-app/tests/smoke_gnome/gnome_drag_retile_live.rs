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
use live_harness::{Controller, any_overlap, relayouts_while_held, tessera};
use tessera_backend_gnome::doubles::gnome_live;
use tessera_backend_gnome::doubles::gnome_pointer::Pointer;

/// The drop must be handled within this budget; the acceptance line says one second.
const RETILE_BUDGET: Duration = Duration::from_secs(1);
/// How long a frame pair may take before the test calls it a failure (not a budget: a failure well
/// past one second still prints the measured time).
const GIVE_UP: Duration = Duration::from_secs(5);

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
    let windows = observed_windows(&socket()).expect("HARNESS: cannot read GNOME windows");
    if let Some((id, _)) = windows.first() {
        panic!("HARNESS: foreign GNOME window {id}");
    }
}

#[test]
#[ignore = "requires the private GNOME Shell session"]
fn fixture_rejects_a_foreign_window() {
    if !test_env::require_profile("gnome_drag_retile_live", &["gnome-wayland"]) {
        return;
    }
    let (dir, _) = scratch();
    assert_fixture_ready();
    let title = "tessera-foreign";
    let _foreign = Client::spawn(&[], &dir, title);
    let (mut observer, _) = connect_observer(&socket());
    let id = window_titled(&mut observer, title).window.raw();
    drop(observer);
    let expected = format!("HARNESS: foreign GNOME window {id}");
    let message = tessera_backend_test_support::expected_panic::expect_refusal(
        &expected,
        assert_fixture_ready,
    );
    assert_eq!(message, expected);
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

#[path = "../common/mouse_resize.rs"]
mod mouse_resize;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_dragged_window_returns_to_its_cell_and_a_drop_over_another_swaps_cells() {
    exercise(None);
}

fn exercise(resize: Option<mouse_resize::Case>) {
    if !test_env::require_profile("gnome_drag_retile_live", &["gnome-wayland"]) {
        return;
    }
    let _shell = gnome_live::ShellState::observe();
    if resize.is_some() {
        mouse_resize::Case::prepare(
            &["python3"],
            "import gi; gi.require_version('Gtk','4.0'); from gi.repository import Gtk, Gio",
        );
        if !socket().exists() {
            tessera_backend_test_support::live_session::exit_unrun(
                "mouse_resize",
                "extension",
                "no Shell socket",
            );
        }
    }
    let (dir, config) = scratch();
    if let Some(case) = resize {
        std::fs::write(config.join("tessera/tessera.yml"), case.config()).unwrap();
    }
    assert_fixture_ready();

    // The named diagnosis of this run: the fixture windows, the controller binary the extension
    // must admit in peers.json, and the socket of the shipped extension.
    eprintln!(
        "drag-retile fixture: windows {:?}, controller {}, socket {}, dir {}",
        ["tessera-retile-a", "tessera-retile-b"],
        tessera_app_test_support::harness::cli::cli_test_binary().display(),
        socket().display(),
        dir.display()
    );

    let mut pointer = Pointer::on_the_first_monitor(&dir);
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
        before
            .iter()
            .all(|frame| (0..SECOND_MONITOR_X).contains(&frame.x())),
        "drag fixtures opened off the first monitor: {before:?}"
    );
    assert!(
        any_overlap(&before),
        "control: the windows already sit apart without Tessera: {before:?}"
    );

    let log = std::fs::File::create(dir.join("tessera.log")).unwrap();
    let _controller = Controller(
        tessera(
            tessera_app_test_support::harness::cli::cli_test_binary()
                .to_str()
                .expect("UTF-8 executable path"),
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
    if let Some(case) = resize {
        let mut ids = ids;
        let mut third = None;
        case.check(
            &mut pointer,
            &cells,
            &config.join("tessera/tessera.yml"),
            |open| {
                if open {
                    let title = "tessera-retile-c";
                    third = Some(Client::spawn(&[], &dir, title));
                    let (mut observer, _) = connect_observer(&socket());
                    ids.push(window_titled(&mut observer, title).window.raw());
                }
                observed_frames(&socket(), &ids).unwrap()
            },
        );
        drop(third);
        return;
    }
    let log_path = dir.join("tessera.log");
    let mark = std::fs::metadata(&log_path).unwrap().len();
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
    let relayouts = relayouts_while_held(&log_path, mark);
    assert_eq!(relayouts, 0, "relayouts while the window was held");

    // 2) Drag A over B: the two must exchange cells. Their cells differ (proven above), so an
    // unchanged layout cannot pass this.
    let expected = [b, a];
    let mark = std::fs::metadata(&log_path).unwrap().len();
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
    let relayouts = relayouts_while_held(&log_path, mark);
    assert_eq!(relayouts, 0, "relayouts while the window was held");
}

/// Left edge of the second virtual monitor of the live Shell.
const SECOND_MONITOR_X: i32 = 1920;

/// By default the windows of the second monitor are on every workspace of GNOME. A drag there is a
/// drag like any other, and it can end on the first monitor.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_window_dragged_on_the_second_monitor_swaps_there_and_goes_to_the_first() {
    if !test_env::require_profile("gnome_drag_retile_live", &["gnome-wayland"]) {
        return;
    }
    let _shell = gnome_live::ShellState::observe();
    let (dir, config) = scratch();
    assert_fixture_ready();
    let (mut observer, _epoch) = connect_observer(&socket());
    let mut pointer = Pointer::start(&dir);
    let mut windows = Vec::new();
    let mut ids = Vec::new();
    for (title, x) in [
        ("tessera-second-a", SECOND_MONITOR_X + 960),
        ("tessera-second-b", SECOND_MONITOR_X + 960),
        ("tessera-second-c", 960),
    ] {
        pointer.move_to(x, 540);
        windows.push(Client::spawn(&[], &dir, title));
        ids.push(window_titled(&mut observer, title).window.raw());
    }
    drop(observer);

    let log = std::fs::File::create(dir.join("tessera.log")).unwrap();
    let _controller = Controller(
        tessera(
            tessera_app_test_support::harness::cli::cli_test_binary()
                .to_str()
                .expect("UTF-8 executable path"),
            env!("CARGO_TARGET_TMPDIR"),
            &config,
        )
        .args(["--autostart", "--tiling-enabled", "--log"])
        .stdout(Stdio::from(log.try_clone().unwrap()))
        .stderr(Stdio::from(log))
        .spawn()
        .expect("the tessera binary starts"),
    );
    let on_the_second = |frame: &Rect| frame.x() >= SECOND_MONITOR_X;
    wait_for(
        "two tiles on the second monitor and one on the first",
        || {
            let frames = observed_frames(&socket(), &ids)?;
            let area: u32 = frames.iter().map(|f| f.width() * f.height()).sum();
            let there: Vec<bool> = frames.iter().map(on_the_second).collect();
            (there == [true, true, false] && !any_overlap(&frames) && area > 2 * 1900 * 1000)
                .then_some(())
        },
    );
    std::thread::sleep(Duration::from_secs(1));
    let cells = observed_frames(&socket(), &ids).expect("the Shell lists the windows");
    eprintln!("cells: {cells:?}");

    let expected = [cells[1], cells[0], cells[2]];
    pointer.drag(title_bar(cells[0]), centre(cells[1]));
    let (frames, taken) = poll(GIVE_UP, &ids, |frames| frames_are(frames, &expected));
    assert!(
        taken.is_some(),
        "no swap on the second monitor: expected {expected:?}, observed {frames:?}\n--- tessera log ---\n{}",
        log_of(&dir)
    );

    // Over the window of the first monitor: the two change places, as on one monitor.
    let expected = [cells[2], cells[0], cells[1]];
    pointer.drag(title_bar(cells[1]), centre(cells[2]));
    let (frames, taken) = poll(GIVE_UP, &ids, |frames| frames_are(frames, &expected));
    assert!(
        taken.is_some(),
        "no swap between the monitors: expected {expected:?}, observed {frames:?}\n--- tessera log ---\n{}",
        log_of(&dir)
    );
}
