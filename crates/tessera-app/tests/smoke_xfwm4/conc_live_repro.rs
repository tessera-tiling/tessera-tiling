// SPDX-License-Identifier: GPL-3.0-or-later
//! Live reproduction of the report "windows overlap or leave the screen next to
//! the XFCE panel when `ignore-menu-bar` is true": a real xfwm4, a dock that
//! publishes `_NET_WM_STRUT_PARTIAL`, windows that declare a minimum size, and
//! the real `tessera` binary on a copy of the reporter's layout options.
//!
//! Needs the live-session harness (x11 profile or wider); the user's display is
//! refused. Every scenario prints the frames it observed (`--nocapture`).

#[allow(unused_imports)]
use crate::common;
use crate::ui_plugin;
use common::test_env;
// Shared by several live-test binaries; each uses a subset.
use common::x11_session;

use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread::sleep;
use std::time::{Duration, Instant};

use tessera_core::geometry::Rect;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt as _};
use x11rb::rust_connection::RustConnection;

use x11_session::{
    DEADLINE, QUIET, clear_of, map_panel, map_titled_window, map_window_with_maximum_size,
    map_window_with_minimum_size, settle,
};
/// The reporter's panel: xfwm4 moved a frame from y=10 to y=30.
const PANEL_HEIGHT: u32 = 30;
const POLL: Duration = Duration::from_millis(100);
/// The `layouts` of the reporter's `tessera.yml`, in its order.
const REPORTER_LAYOUTS: &str =
    "[tall, grid, wide, 3column-right, column, bsp, 3column-left, middle-wide, fullscreen]";
/// Minimums that fit every `tall` cell on a 1920x1080 screen: no clamp expected.
const FITTING_MINIMUMS: &[(u32, u32)] = &[(700, 300), (520, 250), (520, 250), (520, 250)];

struct Scenario {
    ignore_menu_bar: bool,
    layouts: &'static str,
    minimums: &'static [(u32, u32)],
}

/// The layout options of the reporter's file; HUDs and layout persistence off.
fn config(scenario: &Scenario) -> String {
    format!(
        "tiling-enabled: true\nlayouts: {}\nwindow-margins: true\nsmart-window-margins: false\n\
         window-margin-size: 10\nwindow-minimum-width: 0\nwindow-minimum-height: 0\n\
         float-small-windows: true\nsmall-window-size: 500\nscreen-padding-top: 0\n\
         screen-padding-right: 0\nscreen-padding-bottom: 0\nscreen-padding-left: 0\n\
         enables-layout-hud: false\nenables-layout-hud-on-space-change: false\n\
         mouse-follows-focus: false\nrestore-layouts-on-launch: false\nignore-menu-bar: {}\n",
        scenario.layouts, scenario.ignore_menu_bar
    )
}

struct Display {
    conn: RustConnection,
    root: u32,
    frame_extents: u32,
    net_workarea: u32,
    screen: Rect,
}

impl Display {
    fn open(display: &str) -> Self {
        let (conn, number) = x11rb::connect(Some(display)).expect("connect to the test display");
        let (root, width, height) = {
            let screen = &conn.setup().roots[number];
            (screen.root, screen.width_in_pixels, screen.height_in_pixels)
        };
        let atom = |name: &[u8]| {
            conn.intern_atom(false, name)
                .expect("send")
                .reply()
                .expect("atom")
                .atom
        };
        let (frame_extents, net_workarea) = (atom(b"_NET_FRAME_EXTENTS"), atom(b"_NET_WORKAREA"));
        let screen = Rect::new(0, 0, u32::from(width), u32::from(height)).expect("screen size");
        Self {
            conn,
            root,
            frame_extents,
            net_workarea,
            screen,
        }
    }

    fn cardinals(&self, window: u32, property: u32) -> Vec<u32> {
        let reply = self
            .conn
            .get_property(false, window, property, AtomEnum::CARDINAL, 0, 64)
            .expect("send")
            .reply()
            .expect("property");
        reply.value32().map_or_else(Vec::new, Iterator::collect)
    }

    /// `_NET_WORKAREA` of the first desktop: the screen minus the dock struts.
    fn work_area(&self) -> Option<Rect> {
        match self.cardinals(self.root, self.net_workarea).as_slice() {
            [x, y, width, height, ..] => Rect::new(
                i32::try_from(*x).ok()?,
                i32::try_from(*y).ok()?,
                *width,
                *height,
            ),
            _ => None,
        }
    }

    /// The window with its decorations, in root coordinates.
    fn frame(&self, window: u32) -> Rect {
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
        // xfwm4 publishes the extents when it has framed the window, a moment after the map.
        let begun = Instant::now();
        let mut extents = self.cardinals(window, self.frame_extents);
        while extents.len() < 4 && begun.elapsed() < DEADLINE {
            sleep(POLL);
            extents = self.cardinals(window, self.frame_extents);
        }
        let [left, right, top, bottom] = extents[..] else {
            panic!("HARNESS: xfwm4 did not publish _NET_FRAME_EXTENTS: {extents:?}");
        };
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

/// The daemon, killed on drop.
struct App(Child);

impl Drop for App {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// `tessera` on the virtual display, with every user directory under `home`.
fn tessera(display: &str, home: &Path) -> Command {
    let mut command = Command::new(
        tessera_app_test_support::harness::cli::cli_test_binary()
            .to_str()
            .expect("UTF-8 executable path"),
    );
    ui_plugin::provide(&mut command, env!("CARGO_TARGET_TMPDIR"));
    command
        .env("DISPLAY", display)
        .env("WAYLAND_DISPLAY", "")
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_DATA_HOME", home.join("data"))
        .env("XDG_STATE_HOME", home.join("state"))
        .env("XDG_CACHE_HOME", home.join("cache"))
        .env("TESSERA_LANG", "en")
        .env("RUST_LOG", "tessera_app=debug,tessera_core=debug")
        .stdin(Stdio::null());
    command
}

struct Live {
    screen: Rect,
    work_area: Rect,
    titles: Vec<String>,
    /// Every distinct reading of the frames; the first is before tessera starts.
    timeline: Vec<(Duration, Vec<Rect>)>,
    stable: bool,
    debug_info: String,
    log_tail: String,
}

impl Live {
    fn settled(&self) -> &[Rect] {
        &self.timeline.last().expect("a reading").1
    }
}

fn bottom(frame: Rect) -> i64 {
    i64::from(frame.y()) + i64::from(frame.height())
}

fn run(scenario: &Scenario) -> Option<Live> {
    if !test_env::require_profile("conc_live_repro", &["x11", "x11-dummy", "all"]) {
        return None;
    }
    let display = std::env::var("DISPLAY").expect("DISPLAY is set by the live-session harness");
    test_env::assert_not_user_display(&display);
    let _serial = x11_session::display_turn();

    let x = Display::open(&display);
    let _panel = map_panel(&display, x.screen.width(), PANEL_HEIGHT).expect("map the panel");
    let strut = i32::try_from(PANEL_HEIGHT).expect("small");
    let started = Instant::now();
    while x.work_area().is_none_or(|area| area.y() != strut) {
        assert!(
            started.elapsed() < DEADLINE,
            "HARNESS: xfwm4 never reserved the panel strut"
        );
        sleep(POLL);
    }
    let work_area = x.work_area().expect("work area");

    let titles: Vec<String> = (1..=scenario.minimums.len())
        .map(|n| format!("conc-live-{n}"))
        .collect();
    let windows: Vec<_> = titles
        .iter()
        .zip(scenario.minimums)
        .map(|(title, minimum)| {
            map_window_with_minimum_size(&display, title, *minimum).expect("a managed window")
        })
        .collect();
    x11_session::assert_only_windows(&x.conn, x.root, windows.iter().map(|w| w.id()));
    let read = || -> Vec<Rect> { windows.iter().map(|w| x.frame(w.id())).collect() };

    let home = tempfile::tempdir().expect("temp home");
    let config_dir = home.path().join("config/tessera");
    fs::create_dir_all(&config_dir).expect("config dir");
    fs::write(config_dir.join("tessera.yml"), config(scenario)).expect("config");
    let log_path = home.path().join("tessera.log");
    let log = fs::File::create(&log_path).expect("log file");
    let mut app = App(tessera(&display, home.path())
        .stdout(log.try_clone().expect("log handle"))
        .stderr(log)
        .spawn()
        .expect("start tessera"));

    let mut timeline = vec![(Duration::ZERO, read())];
    let first = timeline[0].1.clone();
    let last = settle(
        first,
        true,
        &read,
        |frames| clear_of(x.screen, work_area, &titles, frames).is_empty(),
        |at, frames| timeline.push((at, frames.to_vec())),
        || {
            if let Some(status) = app.0.try_wait().expect("poll tessera") {
                panic!("HARNESS: tessera exited early with {status}");
            }
        },
    );
    // Negative wait: after settling, nothing may move for QUIET more.
    sleep(QUIET);
    let stable = read() == last;
    let debug_info = tessera(&display, home.path())
        .arg("--debug-info")
        .output()
        .map(|out| String::from_utf8_lossy(&out.stdout).into_owned())
        .unwrap_or_default();
    let log_text = fs::read_to_string(&log_path).unwrap_or_default();
    let lines: Vec<&str> = log_text.lines().collect();
    let log_tail = lines[lines.len().saturating_sub(40)..].join("\n");
    drop(app);
    Some(Live {
        screen: x.screen,
        work_area,
        titles,
        timeline,
        stable,
        debug_info,
        log_tail,
    })
}

fn report(live: &Live) -> String {
    let mut text = format!(
        "screen {:?}\nwork area {:?} (panel {PANEL_HEIGHT} px)\nstable after settling: {}\n",
        live.screen, live.work_area, live.stable
    );
    for (at, frames) in &live.timeline {
        let _ = writeln!(text, "t+{:.1}s", at.as_secs_f32());
        for (title, frame) in live.titles.iter().zip(frames) {
            let _ = writeln!(
                text,
                "  {title}: x={} y={} w={} h={} bottom={}",
                frame.x(),
                frame.y(),
                frame.width(),
                frame.height(),
                bottom(*frame)
            );
        }
    }
    let _ = write!(
        text,
        "--debug-info:\n{}\ntessera log tail:\n{}\n",
        live.debug_info, live.log_tail
    );
    text
}

/// What is wrong with the settled frames, and whether they still changed after settling.
fn violations(live: &Live) -> Vec<String> {
    let mut found = clear_of(live.screen, live.work_area, &live.titles, live.settled());
    if !live.stable {
        found.push("the frames still changed after settling".to_owned());
    }
    found
}

fn assert_clear(live: &Live) {
    let text = report(live);
    eprintln!("{text}");
    assert!(
        live.timeline.len() > 1,
        "HARNESS: tessera never moved the windows\n{text}"
    );
    let found = violations(live);
    assert!(found.is_empty(), "{}\n{text}", found.join("\n"));
}

/// The report: `ignore-menu-bar: true`, a top panel, windows with minimum sizes.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn ignore_menu_bar_true_keeps_minimum_size_windows_clear_of_the_panel_strut() {
    let scenario = Scenario {
        ignore_menu_bar: true,
        layouts: REPORTER_LAYOUTS,
        minimums: FITTING_MINIMUMS,
    };
    if let Some(live) = run(&scenario) {
        assert_clear(&live);
    }
}

/// Control: the same windows and panel with `ignore-menu-bar: false`.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn ignore_menu_bar_false_control_keeps_the_same_windows_inside_the_work_area() {
    let scenario = Scenario {
        ignore_menu_bar: false,
        layouts: REPORTER_LAYOUTS,
        minimums: FITTING_MINIMUMS,
    };
    if let Some(live) = run(&scenario) {
        assert_clear(&live);
    }
}

/// Floors: a minimum height above the equal split of the right column of
/// `tall`, with `ignore-menu-bar: false`; the clamp must be learned and absorbed.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_minimum_above_the_equal_split_is_absorbed_with_ignore_menu_bar_false() {
    let scenario = Scenario {
        ignore_menu_bar: false,
        layouts: REPORTER_LAYOUTS,
        minimums: &[(700, 300), (520, 420), (520, 200), (520, 200)],
    };
    if let Some(live) = run(&scenario) {
        assert_clear(&live);
    }
}

/// The report's exact combination: `ignore-menu-bar: true` and a minimum height
/// above the equal split of the right column of `tall`.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn ignore_menu_bar_true_with_a_minimum_above_the_equal_split_keeps_windows_clear() {
    let scenario = Scenario {
        ignore_menu_bar: true,
        layouts: REPORTER_LAYOUTS,
        minimums: &[(700, 300), (520, 420), (520, 200), (520, 200)],
    };
    if let Some(live) = run(&scenario) {
        assert_clear(&live);
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn declared_maximum_hints_cap_first_placement_and_removal_expands_live() {
    if !test_env::require_profile("conc_live_repro", &["x11", "x11-dummy", "all"]) {
        return;
    }
    let display = std::env::var("DISPLAY").expect("DISPLAY is set by the live-session harness");
    test_env::assert_not_user_display(&display);
    let _serial = x11_session::display_turn();

    let x = Display::open(&display);
    let work_area = x.work_area().unwrap_or(x.screen);
    let w1 = map_window_with_maximum_size(&display, "ceiling-capped", (300, 32767))
        .expect("map capped window");
    let w2 = map_titled_window(&display, "ceiling-neighbor").expect("map neighbor window");
    x11_session::assert_only_windows(&x.conn, x.root, [w1.id(), w2.id()]);
    let read = || -> Vec<Rect> { vec![x.frame(w1.id()), x.frame(w2.id())] };
    let _ = x.frame(w1.id());
    let extents = x.cardinals(w1.id(), x.frame_extents);
    let expected_w1_width =
        300 + extents.first().copied().unwrap_or(0) + extents.get(1).copied().unwrap_or(0);

    let home = tempfile::tempdir().expect("temp home");
    let config_dir = home.path().join("config/tessera");
    fs::create_dir_all(&config_dir).expect("config dir");
    fs::write(
        config_dir.join("tessera.yml"),
        "tiling-enabled: true\nlayouts: [column]\nwindow-margins: false\n\
         window-minimum-width: 0\nwindow-minimum-height: 0\n\
         float-small-windows: false\nenables-layout-hud: false\n\
         enables-layout-hud-on-space-change: false\nmouse-follows-focus: false\n\
         restore-layouts-on-launch: false\n",
    )
    .expect("config");
    let mut app = App(tessera(&display, home.path())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("start tessera"));

    let capped = settle(
        read(),
        true,
        &read,
        |frames| {
            frames[0].width() == expected_w1_width
                && frames[0].height() == frames[1].height()
                && frames[1].width() == work_area.width() - expected_w1_width
                && frames[0].intersection(frames[1]).is_none()
        },
        |_, _| {},
        || {
            if let Some(status) = app.0.try_wait().expect("poll tessera") {
                panic!("HARNESS: tessera exited early with {status}");
            }
        },
    );
    assert_eq!(capped[0].width(), expected_w1_width, "capped={capped:?}");
    assert_eq!(capped[0].height(), capped[1].height(), "capped={capped:?}");
    assert_eq!(
        capped[1].width(),
        work_area.width() - expected_w1_width,
        "capped={capped:?}"
    );
    assert!(
        capped[0].intersection(capped[1]).is_none(),
        "capped={capped:?}"
    );

    assert!(w1.set_normal_hints_maximum(None), "clear WM_NORMAL_HINTS");
    let half = work_area.width() / 2;
    let expanded = settle(
        capped,
        true,
        &read,
        |frames| {
            frames[0].width() >= half.saturating_sub(2)
                && frames[1].width() <= half + 2
                && frames[0].intersection(frames[1]).is_none()
        },
        |_, _| {},
        || {
            if let Some(status) = app.0.try_wait().expect("poll tessera") {
                panic!("HARNESS: tessera exited early with {status}");
            }
        },
    );
    assert!(
        expanded[0].width() > expected_w1_width,
        "expected window 1 to expand after removing maximum: {expanded:?}"
    );
    assert!(
        expanded[0].intersection(expanded[1]).is_none(),
        "expanded={expanded:?}"
    );
    drop(app);
}
