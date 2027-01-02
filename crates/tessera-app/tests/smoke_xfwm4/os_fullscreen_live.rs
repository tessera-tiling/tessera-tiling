// SPDX-License-Identifier: GPL-3.0-or-later
//! Live contract for the system fullscreen (`_NET_WM_STATE_FULLSCREEN`, what F11 asks of
//! xfwm4), as the real `tessera` binary sees it on a private Xvfb + xfwm4.
//!
//! - Three windows in `tall`, fullscreen on the secondary one, a new window while it is
//!   fullscreen, then the leave request: the fullscreen window is out of the plan while it
//!   lasts, the others are re-tiled, and after leaving every window is back in the plan.
//! - The same round trip with a client-side-decorated client that publishes
//!   `_GTK_FRAME_EXTENTS`, drops them while fullscreen and republishes them after leaving, as
//!   GTK does: the visible frame must end equal to the tile it had before.
//!
//! Needs `the x11 live session|all`; elsewhere every test prints its `UNRUN` line and
//! returns. The user's display is refused. Every scenario prints what it observed
//! (`--nocapture`).

#[allow(unused_imports)]
use crate::common;
use crate::ui_plugin;
use common::test_env;
use common::x11_session;

use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{JoinHandle, sleep, spawn};
use std::time::{Duration, Instant};

use tessera_backend_x11::client::batch::SETTLE_DEADLINE;
use tessera_core::geometry::Rect;
use tessera_core::ops::SAFETY_REFRESH;
use x11rb::connection::Connection;
use x11rb::protocol::Event;
use x11rb::protocol::xproto::{
    AtomEnum, ConnectionExt as _, CreateWindowAux, EventMask, MapState, PropMode, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::{COPY_DEPTH_FROM_PARENT, COPY_FROM_PARENT};

use x11_session::{
    QUIET, TitledWindow, clear_of, map_titled_window, read_visible_frame,
    set_fullscreen as send_fullscreen, settle,
};

const POLL: Duration = Duration::from_millis(25);
/// How long a state the daemon has to reach after a request is awaited.
const REACH: Duration = Duration::from_secs(10);
/// One tick of the daemon: the safety refresh plus the settle deadline. Leaving fullscreen has
/// to be back in the plan within one tick of the request, not two.
const TICK: Duration =
    Duration::from_millis(SAFETY_REFRESH.as_millis() as u64 + SETTLE_DEADLINE.as_millis() as u64);
/// Nothing may move for this long once a state was reached.
const HOLD: Duration = Duration::from_secs(1);
/// The invisible shadow margins the test client draws, per side.
const SHADOW: u32 = 20;
/// How long the test client takes to republish its shadow after it left fullscreen: GTK lays
/// the shadow out in its own main loop, after the window manager already published the state.
const SHADOW_DELAY: Duration = Duration::from_millis(60);

/// How long no HUD window may appear once a fullscreen window is up.
const HUD_WATCH: Duration = Duration::from_secs(3);

/// One display and one window manager: scenarios must not interleave.
static LIVE: Mutex<()> = Mutex::new(());

const CONFIG: &str = "tiling-enabled: true\nlayouts: [tall]\nwindow-margins: true\n\
    smart-window-margins: false\nwindow-margin-size: 10\nwindow-minimum-width: 0\n\
    window-minimum-height: 0\nfloat-small-windows: false\nscreen-padding-top: 0\n\
    screen-padding-right: 0\nscreen-padding-bottom: 0\nscreen-padding-left: 0\n\
    enables-layout-hud: false\nenables-layout-hud-on-space-change: false\n\
    mouse-follows-focus: false\nrestore-layouts-on-launch: false\nignore-menu-bar: false\n";

/// `CONFIG` with the layout HUD on, so a layout change announces itself, and two layouts to
/// cycle. The HUD notification style is asked for: the default system notification would
/// reach the desktop's notification daemon instead of a Tessera window.
const CONFIG_LAYOUT_HUD: &str = "tiling-enabled: true\nlayouts: [tall, wide]\nwindow-margins: true\n\
    smart-window-margins: false\nwindow-margin-size: 10\nwindow-minimum-width: 0\n\
    window-minimum-height: 0\nfloat-small-windows: false\nscreen-padding-top: 0\n\
    screen-padding-right: 0\nscreen-padding-bottom: 0\nscreen-padding-left: 0\n\
    enables-layout-hud: true\nenables-layout-hud-on-space-change: false\nnotification-style: hud\n\
    mouse-follows-focus: false\nrestore-layouts-on-launch: false\nignore-menu-bar: false\n";

/// The X side of the test: a connection that reads frames and sends the EWMH requests a
/// pager or the user's F11 produce.
struct Probe {
    conn: RustConnection,
    root: u32,
    screen: Rect,
    gtk_frame_extents: u32,
}

impl Probe {
    fn open(display: &str) -> Self {
        let (conn, number) = x11rb::connect(Some(display)).expect("connect to the test display");
        let (root, width, height) = {
            let screen = &conn.setup().roots[number];
            (screen.root, screen.width_in_pixels, screen.height_in_pixels)
        };
        let gtk_frame_extents = intern(&conn, b"_GTK_FRAME_EXTENTS");
        Self {
            conn,
            root,
            screen: Rect::new(0, 0, u32::from(width), u32::from(height)).expect("screen size"),
            gtk_frame_extents,
        }
    }

    fn cardinals(&self, window: u32, property: u32) -> Vec<u32> {
        self.conn
            .get_property(false, window, property, AtomEnum::CARDINAL, 0, 64)
            .expect("send")
            .reply()
            .expect("property")
            .value32()
            .map_or_else(Vec::new, Iterator::collect)
    }

    /// The window as the user sees it, in root coordinates: the client plus its
    /// decorations, or, for a client that publishes `_GTK_FRAME_EXTENTS`, the client minus
    /// its invisible shadow margins.
    fn visible(&self, window: u32) -> Rect {
        read_visible_frame(&self.conn, self.root, window)
            .expect("HARNESS: failed to read visible frame")
    }

    /// The `_NET_WM_STATE` client message to the root window that F11 of an application
    /// becomes: the window manager applies it.
    fn set_fullscreen(&self, window: u32, on: bool) {
        send_fullscreen(&self.conn, self.root, window, on);
    }

    /// The windows the window manager lists in `_NET_CLIENT_LIST`, HUD windows included.
    fn managed(&self) -> Vec<u32> {
        let list = intern(&self.conn, b"_NET_CLIENT_LIST");
        self.conn
            .get_property(false, self.root, list, AtomEnum::WINDOW, 0, 4096)
            .expect("send")
            .reply()
            .expect("property")
            .value32()
            .map_or_else(Vec::new, Iterator::collect)
    }
    /// True if the window is currently mapped (VIEWABLE).
    fn is_viewable(&self, window: u32) -> bool {
        self.conn
            .get_window_attributes(window)
            .ok()
            .and_then(|c| c.reply().ok())
            .is_some_and(|attr| attr.map_state == MapState::VIEWABLE)
    }
}

fn intern(conn: &RustConnection, name: &[u8]) -> u32 {
    conn.intern_atom(false, name)
        .expect("send")
        .reply()
        .expect("atom")
        .atom
}

/// A client-side-decorated client: it publishes `_GTK_FRAME_EXTENTS` before it maps, drops
/// them when the window manager makes it fullscreen and republishes them `SHADOW_DELAY`
/// after the fullscreen state is gone.
struct CsdWindow {
    conn: Arc<RustConnection>,
    window: u32,
    worker: Option<JoinHandle<()>>,
}

impl CsdWindow {
    fn map(display: &str, title: &str) -> Self {
        let (conn, number) = x11rb::connect(Some(display)).expect("connect for the CSD client");
        let conn = Arc::new(conn);
        let root = conn.setup().roots[number].root;
        let window = conn.generate_id().expect("id");
        conn.create_window(
            COPY_DEPTH_FROM_PARENT,
            window,
            root,
            0,
            0,
            320,
            240,
            0,
            WindowClass::INPUT_OUTPUT,
            COPY_FROM_PARENT,
            &CreateWindowAux::new()
                .event_mask(EventMask::PROPERTY_CHANGE | EventMask::STRUCTURE_NOTIFY),
        )
        .expect("create");
        let utf8 = intern(&conn, b"UTF8_STRING");
        let net_name = intern(&conn, b"_NET_WM_NAME");
        conn.change_property8(PropMode::REPLACE, window, net_name, utf8, title.as_bytes())
            .expect("title");
        conn.change_property8(
            PropMode::REPLACE,
            window,
            AtomEnum::WM_NAME,
            AtomEnum::STRING,
            title.as_bytes(),
        )
        .expect("legacy title");
        let gtk = intern(&conn, b"_GTK_FRAME_EXTENTS");
        let net_state = intern(&conn, b"_NET_WM_STATE");
        let fullscreen = intern(&conn, b"_NET_WM_STATE_FULLSCREEN");
        let publish = {
            let conn = Arc::clone(&conn);
            move |margin: u32| {
                conn.change_property32(
                    PropMode::REPLACE,
                    window,
                    gtk,
                    AtomEnum::CARDINAL,
                    &[margin; 4],
                )
                .expect("publish extents");
                conn.flush().expect("flush");
            }
        };
        publish(SHADOW);
        conn.map_window(window).expect("map");
        conn.flush().expect("flush");

        let worker = {
            let conn = Arc::clone(&conn);
            spawn(move || {
                let mut was_fullscreen = false;
                while let Ok(event) = conn.wait_for_event() {
                    match event {
                        Event::DestroyNotify(gone) if gone.window == window => return,
                        Event::PropertyNotify(change) if change.atom == net_state => {
                            let Ok(Ok(reply)) = conn
                                .get_property(false, window, net_state, AtomEnum::ATOM, 0, 64)
                                .map(|cookie| cookie.reply())
                            else {
                                continue;
                            };
                            let now = reply
                                .value32()
                                .is_some_and(|mut atoms| atoms.any(|atom| atom == fullscreen));
                            if now && !was_fullscreen {
                                publish(0);
                            } else if !now && was_fullscreen {
                                sleep(SHADOW_DELAY);
                                publish(SHADOW);
                            }
                            was_fullscreen = now;
                        }
                        _ => {}
                    }
                }
            })
        };
        let this = Self {
            conn,
            window,
            worker: Some(worker),
        };
        assert!(
            x11_session::wait_managed(&this.conn, root, window, REACH),
            "HARNESS: xfwm4 never managed the CSD client"
        );
        this
    }
}

impl Drop for CsdWindow {
    fn drop(&mut self) {
        let _ = self.conn.destroy_window(self.window);
        let _ = self.conn.flush();
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

enum Client {
    Plain(Box<TitledWindow>),
    Csd(CsdWindow),
}

impl Client {
    fn id(&self) -> u32 {
        match self {
            Self::Plain(window) => window.id(),
            Self::Csd(window) => window.window,
        }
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

fn tessera(display: &str, home: &Path) -> Command {
    let mut command = Command::new(
        tessera_app_test_support::harness::cli::cli_test_binary()
            .to_str()
            .expect("UTF-8 executable path"),
    );
    ui_plugin::provide(&mut command, env!("CARGO_TARGET_TMPDIR"));
    command.arg("--autostart");
    command
        .env("DISPLAY", display)
        .env("WAYLAND_DISPLAY", "")
        .env("HOME", home)
        .env("XDG_CONFIG_HOME", home.join("config"))
        .env("XDG_DATA_HOME", home.join("data"))
        .env("XDG_STATE_HOME", home.join("state"))
        .env("XDG_CACHE_HOME", home.join("cache"))
        .env("TESSERA_LANG", "en")
        .env(
            "RUST_LOG",
            "tessera_app=debug,tessera_core=debug,tessera_backend=debug,tessera_backend_x11=debug",
        )
        .stdin(Stdio::null());
    command
}

/// A running daemon over the windows of one scenario.
struct Run {
    probe: Probe,
    display: String,
    clients: Vec<Client>,
    titles: Vec<String>,
    app: App,
    log_path: std::path::PathBuf,
    _home: tempfile::TempDir,
    report: String,
}

impl Run {
    fn frames(&self) -> Vec<Rect> {
        self.clients
            .iter()
            .map(|client| self.probe.visible(client.id()))
            .collect()
    }

    fn note(&mut self, text: &str) {
        println!("{text}");
        let _ = writeln!(self.report, "{text}");
    }

    fn assert_alive(&mut self) {
        if let Some(status) = self.app.0.try_wait().expect("poll tessera") {
            panic!(
                "HARNESS: tessera exited early with {status}\n{}",
                self.log()
            );
        }
    }

    fn log(&self) -> String {
        let text = fs::read_to_string(&self.log_path).unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        lines[lines.len().saturating_sub(400)..].join("\n")
    }

    /// Polls until `reached` accepts the frames of all clients; returns how long it took, or
    /// panics with the last reading when `limit` passes.
    fn until(
        &mut self,
        what: &str,
        limit: Duration,
        reached: impl Fn(&[Rect]) -> bool,
    ) -> Duration {
        let begun = Instant::now();
        loop {
            let frames = self.frames();
            if reached(&frames) {
                let took = begun.elapsed();
                self.note(&format!("{what}: reached in {took:?}: {frames:?}"));
                return took;
            }
            assert!(
                begun.elapsed() < limit,
                "{what}: not reached in {limit:?}; last {frames:?}\n{}\nlog:\n{}",
                self.report,
                self.log()
            );
            self.assert_alive();
            sleep(POLL);
        }
    }

    /// Presses the layout key until `reached` accepts the frames, re-pressing the way a user
    /// does: the daemon installs its grab only after it queried the desktop's occupied
    /// chords, so the first press can arrive before the grab is live. A re-press happens only
    /// after the previous press changed nothing for `PRESS_RETRY`, so `reached` sees one
    /// press's effect.
    fn cycle_until(&mut self, what: &str, limit: Duration, reached: impl Fn(&[Rect]) -> bool) {
        const PRESS_RETRY: Duration = Duration::from_secs(2);
        let begun = Instant::now();
        loop {
            cycle_layout(self);
            let pressed = Instant::now();
            while pressed.elapsed() < PRESS_RETRY {
                let frames = self.frames();
                if reached(&frames) {
                    self.note(&format!(
                        "{what}: reached in {:?}: {frames:?}",
                        begun.elapsed()
                    ));
                    return;
                }
                assert!(
                    begun.elapsed() < limit,
                    "{what}: not reached in {limit:?}; last {frames:?}\n{}\nlog:\n{}",
                    self.report,
                    self.log()
                );
                self.assert_alive();
                sleep(POLL);
            }
        }
    }

    /// Nothing moves for `HOLD`; returns the frames.
    fn holds(&mut self, what: &str) -> Vec<Rect> {
        let frames = self.frames();
        let begun = Instant::now();
        while begun.elapsed() < HOLD {
            sleep(POLL);
            assert_eq!(
                self.frames(),
                frames,
                "{what}: frames moved while they had to hold\n{}\nlog:\n{}",
                self.report,
                self.log()
            );
        }
        frames
    }

    fn ids_clear(&self, indexes: &[usize], frames: &[Rect]) -> bool {
        let titles: Vec<String> = indexes.iter().map(|i| self.titles[*i].clone()).collect();
        let picked: Vec<Rect> = indexes.iter().map(|i| frames[*i]).collect();
        clear_of(self.probe.screen, self.probe.screen, &titles, &picked).is_empty()
    }
}

/// Starts the daemon over three windows (the secondary one of kind `secondary`) and waits
/// until the `tall` layout settled. `None` outside the live-session harness.
fn start(test: &str, csd_secondary: bool) -> Option<Run> {
    start_with(test, csd_secondary, CONFIG)
}

/// `start` with the given configuration instead of `CONFIG`.
fn start_with(test: &str, csd_secondary: bool, config: &str) -> Option<Run> {
    if !test_env::require_profile(test, &["x11", "all"]) {
        return None;
    }
    let display = std::env::var("DISPLAY").expect("DISPLAY is set by the live-session harness");
    test_env::assert_not_user_display(&display);
    let probe = Probe::open(&display);
    let titles: Vec<String> = (1..=3).map(|n| format!("os-fs-{n}")).collect();
    let clients: Vec<Client> = titles
        .iter()
        .enumerate()
        .map(|(index, title)| {
            if csd_secondary && index == 1 {
                Client::Csd(CsdWindow::map(&display, title))
            } else {
                Client::Plain(Box::new(
                    map_titled_window(&display, title).expect("a managed window"),
                ))
            }
        })
        .collect();

    x11_session::assert_only_windows(&probe.conn, probe.root, clients.iter().map(Client::id));
    let home = tempfile::tempdir().expect("temp home");
    let config_dir = home.path().join("config/tessera");
    fs::create_dir_all(&config_dir).expect("config dir");
    fs::write(config_dir.join("tessera.yml"), config).expect("config");
    let log_path = home.path().join("tessera.log");
    let log = fs::File::create(&log_path).expect("log file");
    let app = App(tessera(&display, home.path())
        .stdout(log.try_clone().expect("log handle"))
        .stderr(log)
        .spawn()
        .expect("start tessera"));
    let mut run = Run {
        probe,
        display,
        clients,
        titles,
        app,
        log_path,
        _home: home,
        report: String::new(),
    };
    let first = run.frames();
    let settled = {
        let run = &run;
        settle(
            first,
            true,
            || run.frames(),
            |frames| run.ids_clear(&[0, 1, 2], frames),
            |at, frames| println!("t+{:.1}s {frames:?}", at.as_secs_f32()),
            || {},
        )
    };
    assert!(
        run.ids_clear(&[0, 1, 2], &settled),
        "tall never settled: {settled:?}\n{}",
        run.log()
    );
    run.holds("initial tiling");
    Some(run)
}

fn set_fullscreen(run: &mut Run, index: usize, on: bool) {
    let id = run.clients[index].id();
    run.probe.set_fullscreen(id, on);
    run.note(&format!(
        "{} fullscreen request sent for {}",
        if on { "enter" } else { "leave" },
        run.titles[index]
    ));
}

/// The whole contract with the real binary, including a window that opens while another
/// is fullscreen.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn system_fullscreen_takes_the_window_out_of_the_plan_and_the_leave_returns_it() {
    let _serial = LIVE.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(mut run) = start("os_fullscreen_live", false) else {
        return;
    };
    let screen = run.probe.screen;
    let before = run.frames();
    assert!(
        before.iter().all(|frame| *frame != screen),
        "HARNESS: a tile covers the screen: {before:?}"
    );

    // Enter on the secondary window.
    set_fullscreen(&mut run, 1, true);
    run.until(
        "fullscreen entered and the others re-tiled",
        REACH,
        |frames| {
            frames[1] == screen
                && frames[2] != before[2]
                && frames[0].height() > before[0].height().min(before[2].height())
        },
    );
    let during = run.holds("during fullscreen");
    assert_eq!(
        during[1], screen,
        "the fullscreen window left its fullscreen frame: the daemon moved it"
    );
    assert!(
        run.ids_clear(&[0, 2], &during),
        "the other windows overlap or leave the screen: {during:?}"
    );
    assert!(
        during[0].height() > before[2].height() && during[2].height() > before[2].height(),
        "the two remaining windows were not re-tiled into the vacated cell: {before:?} -> {during:?}"
    );

    // A new window opens while one is fullscreen.
    let title = "os-fs-4".to_owned();
    let display = run.display.clone();
    run.clients.push(Client::Plain(Box::new(
        map_titled_window(&display, &title).expect("a managed window"),
    )));
    run.titles.push(title);
    run.until("a new window is tiled during fullscreen", REACH, |frames| {
        frames[1] == screen
            && frames[3].width() > 320
            && frames[3].height() > 240
            && clear_of(
                screen,
                screen,
                &["w1".into(), "w3".into(), "w4".into()],
                &[frames[0], frames[2], frames[3]],
            )
            .is_empty()
    });
    let during = run.holds("new window during fullscreen");
    assert_eq!(during[1], screen, "the fullscreen window was moved");

    // Leave.
    let left_at = Instant::now();
    set_fullscreen(&mut run, 1, false);
    let titles = run.titles.clone();
    run.until("everything back in the plan", TICK, |frames| {
        frames[1] != screen && clear_of(screen, screen, &titles, frames).is_empty()
    });
    let took = left_at.elapsed();
    run.note(&format!("leave took {took:?} (bound {TICK:?})"));
    assert!(
        took <= TICK + POLL,
        "leaving took {took:?}, more than one tick ({TICK:?})"
    );
    let after = run.holds("after leaving fullscreen");

    // `tall` with four windows: the main window on the left, the other three stacked on
    // the right with one width, the same x, and the column as high as the main window.
    let mut column = [after[1], after[2], after[3]];
    column.sort_by_key(|frame| frame.y());
    assert!(
        column
            .iter()
            .all(|frame| frame.x() == column[0].x() && frame.width() == column[0].width()),
        "right column is not aligned: {after:?}"
    );
    assert_eq!(
        (
            column[0].y(),
            column[2].y() + i32::try_from(column[2].height()).unwrap()
        ),
        (
            after[0].y(),
            after[0].y() + i32::try_from(after[0].height()).unwrap()
        ),
        "right column does not span the height of the main window: {after:?}"
    );
    assert!(
        after[0].x() < column[0].x(),
        "main is not on the left: {after:?}"
    );
}

/// Presses the layout key the way the user does; the daemon owns the grab.
fn cycle_layout(run: &Run) {
    let status = Command::new("xdotool")
        .env("DISPLAY", &run.display)
        .args(["key", "alt+shift+space"])
        .status()
        .expect("xdotool is required to press the layout key");
    assert!(
        status.success(),
        "xdotool key alt+shift+space failed: {status}"
    );
}

/// The WM_CLASS of `id`, lowercased, empty when the property is unreadable.
fn window_class(run: &Run, id: u32) -> String {
    run.probe
        .conn
        .get_property(false, id, AtomEnum::WM_CLASS, AtomEnum::STRING, 0, 128)
        .ok()
        .and_then(|cookie| cookie.reply().ok())
        .map(|reply| String::from_utf8_lossy(&reply.value).to_ascii_lowercase())
        .unwrap_or_default()
}

/// The first Tessera window the window manager lists that is not a scenario client, if any
/// within `within`. Other applications' windows are never the HUD: the desktop panel is
/// listed and viewable on every run and would otherwise stand in for a HUD that never hid.
fn hud_window(run: &mut Run, within: Duration) -> Option<u32> {
    let begun = Instant::now();
    loop {
        let foreign = run.probe.managed().into_iter().find(|id| {
            !run.clients.iter().any(|client| client.id() == *id)
                && run.probe.is_viewable(*id)
                && window_class(run, *id).contains("tessera")
        });
        if foreign.is_some() {
            return foreign;
        }
        if begun.elapsed() >= within {
            return None;
        }
        sleep(POLL);
    }
}

/// Whether no Tessera window is listed within `within`, so the HUD has hidden.
fn hud_gone(run: &mut Run, within: Duration) -> bool {
    let begun = Instant::now();
    while begun.elapsed() < within {
        if hud_window(run, Duration::ZERO).is_none() {
            return true;
        }
        sleep(POLL);
    }
    false
}

/// A layout change shows the layout HUD. Under a fullscreen window that HUD must stay away:
/// its output is the fullscreen one, so no HUD window may be listed. The change without
/// fullscreen first shows that the window list does carry a HUD when there is one.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn layout_hud_stays_away_from_a_fullscreen_output() {
    let _serial = LIVE.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(mut run) = start_with("os_fullscreen_hud_live", false, CONFIG_LAYOUT_HUD) else {
        return;
    };
    let screen = run.probe.screen;

    let before = run.frames();
    run.cycle_until("control: layout changed", REACH, |frames| {
        frames != before.as_slice()
    });
    let shown = hud_window(&mut run, REACH);
    run.note(&format!(
        "control: HUD window without fullscreen: {shown:?}"
    ));
    assert!(
        shown.is_some(),
        "no HUD window observed without fullscreen\n{}",
        run.log()
    );
    assert!(
        hud_gone(&mut run, REACH),
        "control HUD never hid\n{}",
        run.log()
    );

    set_fullscreen(&mut run, 0, true);
    run.until("fullscreen reached", REACH, |frames| frames[0] == screen);
    let before = run.frames();
    run.cycle_until("layout changed under fullscreen", REACH, |frames| {
        frames[1..] != before[1..]
    });

    let begun = Instant::now();
    while begun.elapsed() < HUD_WATCH {
        sleep(POLL);
        if let Some(id) = hud_window(&mut run, Duration::ZERO) {
            panic!(
                "HUD window {id} listed while os-fs-1 is fullscreen\n{}\nlog:\n{}",
                run.report,
                run.log()
            );
        }
        run.assert_alive();
    }
    run.note("no HUD window listed while os-fs-1 is fullscreen");
}

/// The round trip: the visible frames after leaving fullscreen equal the tiles before it.
fn round_trip(test: &str, csd_secondary: bool) {
    let Some(mut run) = start(test, csd_secondary) else {
        return;
    };
    let screen = run.probe.screen;
    let before = run.frames();
    run.note(&format!("tiles before: {before:?}"));

    set_fullscreen(&mut run, 1, true);
    run.until(
        "fullscreen entered and the remaining two windows re-tiled",
        REACH,
        |frames| frames[1] == screen && frames[2] != before[2],
    );
    run.holds("during fullscreen");

    let left_at = Instant::now();
    set_fullscreen(&mut run, 1, false);
    if csd_secondary {
        // Sample as fast as the connection answers from the leave request on. Once the client
        // published its shadow again (`_GTK_FRAME_EXTENTS` == SHADOW, read before and after the
        // geometry so the reading is consistent) the visible frame must already be the tile:
        // xfwm4 restored the client geometry that gives it (`client.c:3070-3081`) and the
        // extents notify moves nothing of a window that is neither maximized nor tiled
        // (`events.c:1809-1822`). Any other reading is a request Tessera built with the zero
        // extents of the fullscreen shape.
        let id = run.clients[1].id();
        let gtk = run.probe.gtk_frame_extents;
        let mut samples = 0_u32;
        loop {
            let first = run.probe.cardinals(id, gtk);
            let visible = run.probe.visible(id);
            let second = run.probe.cardinals(id, gtk);
            if first == [SHADOW; 4] && second == first {
                samples += 1;
                assert_eq!(
                    visible,
                    before[1],
                    "the client republished its extents ({SHADOW}) {:?} after the leave but its \
                     visible frame is not the tile: Tessera sent a request built with the stale \
                     zero extents\n{}\nlog:\n{}",
                    left_at.elapsed(),
                    run.report,
                    run.log()
                );
                if samples >= 50 {
                    break;
                }
            }
            assert!(
                left_at.elapsed() < TICK,
                "the CSD client never republished its extents\n{}",
                run.log()
            );
            sleep(Duration::from_millis(1));
        }
        run.note(&format!(
            "{samples} consistent samples with extents {SHADOW} all on the tile, from {:?}",
            left_at.elapsed()
        ));
    }
    run.until(
        "visible frames equal the tiles again",
        TICK.saturating_sub(left_at.elapsed()).max(POLL),
        |frames| frames == before.as_slice(),
    );
    let took = left_at.elapsed();
    run.note(&format!("leave took {took:?} (bound {TICK:?})"));
    assert!(
        took <= TICK + POLL,
        "leaving took {took:?}, more than one tick ({TICK:?})"
    );
    let after = run.holds("after leaving fullscreen");
    assert_eq!(
        after, before,
        "the visible frames are not the tiles after leaving"
    );
    // Every window, the CSD one included, stays on its tile: xfwm4 restores the geometry
    // once (`client.c:3076-3081`) and a `_GTK_FRAME_EXTENTS` change only resizes maximized
    // or tiled windows (`events.c:1809-1822`), so any later move is Tessera's.
    sleep(QUIET.saturating_sub(HOLD));
    assert_eq!(run.frames(), before, "frames moved after the leave settled");
}

/// Plain client, strict equality with the tile before fullscreen.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn leaving_system_fullscreen_restores_the_tile_of_a_plain_client() {
    let _serial = LIVE.lock().unwrap_or_else(PoisonError::into_inner);
    round_trip("os_fullscreen_live", false);
}

/// A GTK-like client that drops `_GTK_FRAME_EXTENTS` while fullscreen and republishes
/// them after leaving must end with its visible frame on the tile.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn leaving_system_fullscreen_restores_the_tile_of_a_client_side_decorated_client() {
    let _serial = LIVE.lock().unwrap_or_else(PoisonError::into_inner);
    round_trip("os_fullscreen_live", true);
}
