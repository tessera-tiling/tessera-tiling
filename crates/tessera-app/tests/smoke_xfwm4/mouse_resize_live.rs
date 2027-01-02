// SPDX-License-Identifier: GPL-3.0-or-later
//! Live reproduction of "I resize a window and it goes back": a real xfwm4, the
//! real `tessera` binary, and a pointer drag on the left window's right border
//! (xdotool). Each scenario prints the frames before and after (`--nocapture`).
//!
//! Needs the live-session harness (x11 profile or wider); the user's display is
//! refused.

#[allow(unused_imports)]
use crate::common;
#[allow(dead_code)]
use crate::ui_plugin;
use common::test_env;
use common::x11_session;

use std::fs;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use tessera_core::geometry::Rect;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _, KeyButMask};
use x11rb::rust_connection::RustConnection;

use x11_session::{DEADLINE, clear_of, map_titled_window, settle};

const DRAG: i32 = 200;

/// How far the settled frame may differ from the released one (borders, rounding).
const TOLERANCE: u32 = 12;

struct App(Child);

impl Drop for App {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Display {
    conn: RustConnection,
    root: u32,
    frame_extents: u32,
    screen: Rect,
}

impl Display {
    fn open(display: &str) -> Self {
        let (conn, number) = x11rb::connect(Some(display)).expect("connect to the test display");
        let root = conn.setup().roots[number].root;
        let frame_extents = conn
            .intern_atom(false, b"_NET_FRAME_EXTENTS")
            .expect("send")
            .reply()
            .expect("atom")
            .atom;
        let screen = {
            let screen = &conn.setup().roots[number];
            Rect::new(
                0,
                0,
                u32::from(screen.width_in_pixels),
                u32::from(screen.height_in_pixels),
            )
            .expect("screen size")
        };
        Self {
            conn,
            root,
            frame_extents,
            screen,
        }
    }

    /// The window with its decorations, in root coordinates.
    ///
    /// `_NET_FRAME_EXTENTS` is published by xfwm4 once it has built the frame, which can
    /// follow the client's entry in `_NET_CLIENT_LIST`: wait for the property rather than
    /// treating its absence as a harness failure.
    fn frame(&self, window: u32) -> Rect {
        let published = Instant::now() + DEADLINE;
        let [left, right, top, bottom] = loop {
            let reply = self
                .conn
                .get_property(false, window, self.frame_extents, AtomEnum::CARDINAL, 0, 4)
                .expect("send")
                .reply()
                .expect("extents");
            let extents: Vec<u32> = reply.value32().map_or_else(Vec::new, Iterator::collect);
            if let [left, right, top, bottom] = extents[..] {
                break [left, right, top, bottom];
            }
            assert!(
                Instant::now() < published,
                "HARNESS: xfwm4 did not publish _NET_FRAME_EXTENTS: {extents:?}"
            );
            sleep(Duration::from_millis(20));
        };
        let geometry = self
            .conn
            .get_geometry(window)
            .expect("send")
            .reply()
            .expect("geometry");
        let origin = self
            .conn
            .translate_coordinates(window, self.root, 0, 0)
            .expect("send")
            .reply()
            .expect("origin");
        let signed = |value: u32| i32::try_from(value).expect("extent fits");
        Rect::new(
            i32::from(origin.dst_x) - signed(left),
            i32::from(origin.dst_y) - signed(top),
            u32::from(geometry.width) + left + right,
            u32::from(geometry.height) + top + bottom,
        )
        .expect("a frame has a size")
    }
}

fn xdotool(display: &str, args: &[&str]) {
    let status = Command::new("xdotool")
        .env("DISPLAY", display)
        .args(args)
        .status()
        .expect("xdotool is required");
    assert!(status.success(), "xdotool {args:?} failed");
}

/// Frames of the three windows before the drag, right after it, and settled.
struct Outcome {
    before: Vec<Rect>,
    dragged: Rect,
    settled: Vec<Rect>,
    log: String,
}

fn resize_windows(display: &str, count: usize) -> (Display, Vec<x11_session::TitledWindow>) {
    let x = Display::open(display);
    let windows: Vec<_> = (0..count)
        .map(|n| map_titled_window(display, &format!("resize-live-{n}")).expect("a window"))
        .collect();
    x11_session::assert_only_windows(&x.conn, x.root, windows.iter().map(|w| w.id()));
    (x, windows)
}

#[test]
#[ignore = "requires the private xfwm4 display"]
fn resize_rejects_a_foreign_window_even_with_a_fixture_title() {
    if !test_env::require_profile("mouse_resize_live", &["x11", "x11-dummy", "all"]) {
        return;
    }
    let display = std::env::var("DISPLAY").expect("test display");
    test_env::assert_not_user_display(&display);
    let _serial = x11_session::display_turn();
    let foreign = map_titled_window(&display, "resize-live-0").expect("foreign client");
    let expected = format!("HARNESS: foreign X11 window {}", foreign.id());
    let message = tessera_backend_test_support::expected_panic::expect_refusal(&expected, || {
        let _windows = resize_windows(&display, 3);
    });
    assert_eq!(message, expected);
}

fn run(layout: &str, count: usize) -> Option<Outcome> {
    if !test_env::require_profile("mouse_resize_live", &["x11", "x11-dummy", "all"]) {
        return None;
    }
    let display = std::env::var("DISPLAY").expect("DISPLAY is set by the live-session harness");
    test_env::assert_not_user_display(&display);
    let _serial = x11_session::display_turn();

    let (x, windows) = resize_windows(&display, count);
    let read = || -> Vec<Rect> { windows.iter().map(|w| x.frame(w.id())).collect() };

    let home = tempfile::tempdir().expect("temp home");
    let config_dir = home.path().join("config/tessera");
    fs::create_dir_all(&config_dir).expect("config dir");
    fs::write(
        config_dir.join("tessera.yml"),
        format!(
            "tiling-enabled: true\nlayouts: [{layout}]\nwindow-margins: true\n\
             smart-window-margins: false\nwindow-margin-size: 10\n\
             enables-layout-hud: false\nenables-layout-hud-on-space-change: false\n\
             mouse-follows-focus: false\nmouse-resizes-windows: true\n\
             restore-layouts-on-launch: false\nfloat-small-windows: false\n"
        ),
    )
    .expect("config");
    let log_path = home.path().join("tessera.log");
    let log = fs::File::create(&log_path).expect("log file");
    let notify = std::os::unix::net::UnixDatagram::bind(home.path().join("notify.sock"))
        .expect("notify socket");
    notify
        .set_read_timeout(Some(Duration::from_secs(120)))
        .expect("timeout");
    // The frames as xfwm4 placed them: the reference the daemon's first layout
    // pass must change, so `settle`'s require_move observes the tiling instead
    // of waiting the whole deadline for a change that already happened before
    // `READY=1`.
    let placed = read();
    let spawned = std::time::Instant::now();
    // The command the systemd unit runs. Bare `tessera` additionally opens the
    // preferences window, whose GTK painting shares the controller's main loop
    // and starves its ticks: the drag below is then read in one batch after the
    // release and the resize reverts.
    let app = App(
        Command::new(tessera_app_test_support::harness::cli::cli_test_binary())
            .env(
                "TESSERA_UI_PLUGIN_DIR",
                ui_plugin::dir(env!("CARGO_TARGET_TMPDIR")),
            )
            .arg("--autostart")
            .env("NOTIFY_SOCKET", home.path().join("notify.sock"))
            .env("DISPLAY", &display)
            .env("WAYLAND_DISPLAY", "")
            .env("HOME", home.path())
            .env("XDG_CONFIG_HOME", home.path().join("config"))
            .env("XDG_DATA_HOME", home.path().join("data"))
            .env("XDG_STATE_HOME", home.path().join("state"))
            .env("XDG_CACHE_HOME", home.path().join("cache"))
            .env("TESSERA_LANG", "en")
            .env("RUST_LOG", "debug")
            .stdin(Stdio::null())
            .stdout(log.try_clone().expect("log handle"))
            .stderr(log)
            .spawn()
            .expect("start tessera"),
    );

    let titles: Vec<String> = (0..count).map(|n| format!("resize-live-{n}")).collect();
    let settle_frames = |from: Vec<Rect>, require_move: bool| -> Vec<Rect> {
        settle(
            from,
            require_move,
            &read,
            |frames| clear_of(x.screen, x.screen, &titles, frames).is_empty(),
            |_, _| {},
            || {},
        )
    };
    // The daemon must have tiled before the drag: until then the frames are the cascade xfwm4 chose.
    // `READY=1` is sent by the poll loop's first reconciliation: from then on the
    // daemon drains backend events, so the drag below is seen as it happens.
    let mut ready = [0u8; 256];
    loop {
        let got = notify.recv(&mut ready).expect("READY=1 from the daemon");
        if String::from_utf8_lossy(&ready[..got]).contains("READY=1") {
            break;
        }
    }
    // The unit's TimeoutStartSec must leave room for startup.
    println!("TIME-TO-READY {} ms", spawned.elapsed().as_millis());
    let mut before = settle_frames(placed, true);
    let target = if layout == "tall" {
        before
            .iter()
            .enumerate()
            .min_by_key(|(_, frame)| frame.x())
            .unwrap()
            .0
    } else {
        0
    };

    // Grab the right border of the selected window, drag it outwards in steps, release.
    let frame = before[target];
    let edge_x = frame.x() + i32::try_from(frame.width()).expect("fits") - 1;
    let mid_y = frame.y() + i32::try_from(frame.height() / 2).expect("fits");
    let (edge_x, mid_y) = (edge_x.to_string(), mid_y.to_string());
    xdotool(&display, &["mousemove", &edge_x, &mid_y]);
    // Pacing, not a state wait: xfwm4 reports no event for "the pointer is over the border".
    sleep(Duration::from_millis(300));
    let mut button = x11_session::PointerButton::press(&display);
    for step in 1..=10 {
        let x = (edge_x.parse::<i32>().expect("number") + DRAG * step / 10).to_string();
        xdotool(&display, &["mousemove", &x, &mid_y]);
        // Pacing: a drag moved in steps, like a hand, not a teleport.
        sleep(Duration::from_millis(60));
    }
    // State wait: xfwm4 applies the steps when it gets CPU; the released frame is the full drag,
    // so sampling earlier would compare the settled frame against a mid-drag one.
    let full = before[target].width() + DRAG.unsigned_abs();
    let widened = Instant::now() + DEADLINE;
    let mut dragged = x.frame(windows[target].id());
    while dragged.width() + TOLERANCE < full && Instant::now() < widened {
        sleep(Duration::from_millis(50));
        dragged = x.frame(windows[target].id());
    }
    // State wait: the release must come after the daemon has read the drag under the held button.
    // xfwm4 grabs the pointer for the drag, so the daemon learns of it only from a drain that
    // sees the button down; a daemon starved from press to release reads the whole drag as
    // already finished and re-tiles it back. Releasing on the daemon's own account of the
    // drag (its "mouse resize in progress" log line) removes that race instead of padding it.
    let observed = Instant::now() + DEADLINE;
    while !fs::read_to_string(&log_path)
        .unwrap_or_default()
        .contains("mouse resize in progress")
    {
        assert!(
            Instant::now() < observed,
            "HARNESS: the daemon never reported the drag under the held button"
        );
        sleep(Duration::from_millis(50));
    }
    button.release();
    let mut settled = settle_frames(read(), false);
    before.swap(0, target);
    settled.swap(0, target);
    drop(app);
    let log = fs::read_to_string(&log_path).unwrap_or_default();
    Some(Outcome {
        before,
        dragged,
        settled,
        log,
    })
}

fn report(layout: &str, outcome: &Outcome) {
    let hits: Vec<&str> = outcome
        .log
        .lines()
        .filter(|line| {
            let line = line.to_lowercase();
            line.contains("resiz") || line.contains("ratio")
        })
        .collect();
    println!(
        "[{layout}] before {:?}\n[{layout}] mid-drag {:?}\n[{layout}] settled {:?}\n[{layout}] log lines about resize/ratio ({}):\n{}",
        outcome.before,
        outcome.dragged,
        outcome.settled,
        hits.len(),
        hits.join("\n")
    );
}

/// The released frame is the one the user chose: it must still be there after
/// tessera has re-tiled.
fn assert_resize_persists(layout: &str, count: usize) {
    let Some(outcome) = run(layout, count) else {
        return;
    };
    report(layout, &outcome);
    assert!(
        outcome.dragged.width() > outcome.before[0].width() + 100,
        "HARNESS: the drag did not widen the window ({:?} -> {:?})",
        outcome.before[0],
        outcome.dragged
    );
    let lines: Vec<&str> = outcome.log.lines().collect();
    assert!(
        outcome.settled[0].width().abs_diff(outcome.dragged.width()) <= TOLERANCE,
        "{layout}: the resize reverted: dragged {:?}, settled {:?}\ntessera log tail:\n{}",
        outcome.dragged,
        outcome.settled[0],
        lines[lines.len().saturating_sub(60)..].join("\n")
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn column_keeps_a_mouse_resize() {
    assert_resize_persists("column", 3);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn tall_keeps_a_mouse_resize() {
    assert_resize_persists("tall", 3);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn bsp_keeps_a_mouse_resize() {
    assert_resize_persists("bsp", 3);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn grid_keeps_a_mouse_resize() {
    assert_resize_persists("grid", 3);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn four_column_left_keeps_a_mouse_resize() {
    assert_resize_persists("4column-left", 3);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn four_column_right_keeps_a_mouse_resize() {
    assert_resize_persists("4column-right", 3);
}

fn button_1_down(display: &Display) -> bool {
    let pointer = display
        .conn
        .query_pointer(display.root)
        .expect("send")
        .reply()
        .expect("pointer state");
    u16::from(pointer.mask) & u16::from(KeyButMask::BUTTON1) != 0
}

/// A scenario that panics between `mousedown` and `mouseup` must not leave button 1 held on the
/// display the next scenario reuses; releasing by hand afterwards stays harmless.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn panic_after_mousedown_releases_button_1() {
    if !test_env::require_profile("mouse_resize_live", &["x11", "x11-dummy", "all"]) {
        return;
    }
    let display = std::env::var("DISPLAY").expect("DISPLAY is set by the live-session harness");
    test_env::assert_not_user_display(&display);
    let _serial = x11_session::display_turn();
    let x = Display::open(&display);
    assert!(
        !button_1_down(&x),
        "HARNESS: button 1 was already held at the start"
    );

    tessera_backend_test_support::expected_panic::expect_refusal(
        "scenario failed while the button is held",
        || {
            let _button = x11_session::PointerButton::press(&display);
            assert!(
                button_1_down(&Display::open(&display)),
                "mousedown not seen"
            );
            panic!("scenario failed while the button is held");
        },
    );
    assert!(!button_1_down(&x), "button 1 is still held after the panic");
    let mut again = x11_session::PointerButton::press(&display);
    again.release();
    again.release();
    assert!(!button_1_down(&x), "released twice, still held");
}
