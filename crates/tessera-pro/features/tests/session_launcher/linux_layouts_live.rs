// SPDX-License-Identifier: Elastic-2.0
//! On the live Linux desktops, two windows of the test take the places of a layout of the user and
//! of a profile. The places come from the desktop, not from the session, and a rule keeps Tessera
//! away from every other window.

use std::sync::Arc;
use std::time::{Duration, Instant};

use tessera_app::wiring::{App, Input, StartupEnv, SystemClock};
use tessera_app_test_support::undo_live::{TITLES, rules, x11_windows};
use tessera_app_test_support::{FakeContextProfiles, FakeWallClock};
use tessera_backend_gnome::doubles::gnome_live;
use tessera_backend_test_support::live_session::require_profile;
use tessera_core::geometry::Rect;
use tessera_pro::custom_layout::{CustomLayoutHost, LayoutEvaluator};
use tessera_protocol::request::LayoutRequest;
use tessera_protocol::response::LayoutResponse;
use tessera_ui::tray::TrayAction;
use tessera_worker::CustomLayoutError;
use tessera_worker::engine::LayoutEngine;

use super::window_sessions_live::{admit_live_peer, wait_for_session};

const PROFILES: [&str; 3] = ["x11", "gnome-wayland", "kwin-wayland"];
const STEP: Duration = Duration::from_secs(40);
/// The longest wait for an event of the desktop before the windows are read again.
const TURN: Duration = Duration::from_millis(100);
/// How long the windows keep their places before a look at them counts.
const STILL: Duration = Duration::from_secs(1);
/// On a fractional scale a place can come back as its neighbour at each end.
const ROUNDING: i64 = 2;

/// A layout of the user that puts the windows one above the other.
const ROWS: &str = "function layout() { return { getFrameAssignments: function (windows, screen) {
    const frames = {}, height = Math.floor(screen.height / windows.length);
    windows.forEach(function (window, row) {
        frames[window.id] = { x: screen.x, y: screen.y + row * height, width: screen.width, height: height };
    });
    return frames;
} }; }";

/// The engine of the layout worker inside this process.
struct Engine;

impl LayoutEvaluator for Engine {
    fn evaluate(
        &self,
        mut request: LayoutRequest,
        _: Duration,
    ) -> Result<LayoutResponse, CustomLayoutError> {
        // A busy machine can hold the test back for longer than the limit of the product.
        request.timeout_ms = 60_000;
        Ok(LayoutEngine::new().evaluate(&request))
    }
}

struct Desk {
    app: App,
    /// The places of the two windows, as the desktop tells them; it keeps the windows open.
    read: Box<dyn Fn() -> Option<Vec<Rect>>>,
    _dir: tempfile::TempDir,
}

/// Opens the two windows and gives the reader of their places.
fn open_windows(dir: &std::path::Path) -> Box<dyn Fn() -> Option<Vec<Rect>>> {
    if !gnome_live::shell_answers() {
        return Box::new(x11_windows().expect("the windows of the test"));
    }
    let own = TITLES.map(|title| gnome_live::Client::spawn(&[], dir, title));
    let socket = gnome_live::socket();
    let (mut observer, _) = gnome_live::connect_observer(&socket);
    let ids = TITLES.map(|title| gnome_live::window_titled(&mut observer, title).window.raw());
    Box::new(move || {
        let _open = &own;
        gnome_live::observed_frames(&socket, &ids)
    })
}

impl Desk {
    fn open(settings: &str) -> Self {
        admit_live_peer();
        tessera_app::platform::use_session_folders();
        tessera_app::platform::serve_integrations(&tessera_app::ProcessLanguage::default())
            .expect("the session integrations");
        tessera_app::platform::wait_for_integrations();
        let dir = tempfile::tempdir().expect("a temporary directory");
        let read = open_windows(dir.path());
        std::fs::create_dir(dir.path().join("layouts")).expect("the folder of the layouts");
        std::fs::write(dir.path().join("layouts/rows.js"), ROWS).expect("the layout");
        let file = dir.path().join("tessera.yml");
        std::fs::write(
            &file,
            format!(
                "tiling-enabled: true\nfloat-small-windows: false\n{settings}{}",
                rules()
            ),
        )
        .expect("the settings");
        let registry =
            tessera_app::platform::backend_registry().expect("a backend for this session");
        let (mut app, _) = App::load_with_registry_and_env(
            file,
            "en",
            &registry,
            Box::new(SystemClock),
            StartupEnv::hermetic(),
        )
        .expect("the session loads");
        app.with_feature_access(tessera_app::uniform_state(
            tessera_app::FeatureGate::Available,
        ));
        app.install_custom_layouts(Box::new(CustomLayoutHost::new(Arc::new(Engine), None)));
        app.install_context_profiles(Box::new(FakeContextProfiles::new(Arc::new(
            FakeWallClock::default(),
        ))));
        app.handle(Input::Start).result.expect("the session starts");
        Self {
            app,
            read,
            _dir: dir,
        }
    }

    fn choose(&mut self, action: TrayAction) {
        self.app
            .handle(Input::Tray(action))
            .result
            .expect("the session takes the choice of the tray");
    }

    /// The places of the windows, when they stand still and `ready` holds for them.
    fn settled(&mut self, what: &str, ready: impl Fn(&[Rect]) -> bool) -> Vec<Rect> {
        let deadline = Instant::now() + STEP;
        let (mut last, mut since) = (None, Instant::now());
        loop {
            wait_for_session(&self.app, TURN);
            self.app.handle(Input::Tick).result.expect("a tick");
            let now = (self.read)();
            if now != last {
                (last, since) = (now, Instant::now());
            }
            if let Some(frames) = &last
                && since.elapsed() >= STILL
                && ready(frames)
            {
                println!("{what}: {frames:?}");
                return frames.clone();
            }
            assert!(Instant::now() < deadline, "{what}: {last:?}");
        }
    }
}

/// The left, top, right and bottom edge.
fn edges(frame: Rect) -> [i64; 4] {
    let (left, top) = (i64::from(frame.x()), i64::from(frame.y()));
    let (width, height) = (i64::from(frame.width()), i64::from(frame.height()));
    [left, top, left + width, top + height]
}

fn near(a: i64, b: i64) -> bool {
    (a - b).abs() <= ROUNDING
}

fn side_by_side(frames: &[Rect]) -> bool {
    let [a, b] = [edges(frames[0]), edges(frames[1])];
    near(a[1], b[1]) && !near(a[0], b[0])
}

fn stacked(frames: &[Rect]) -> bool {
    let [a, b] = [edges(frames[0]), edges(frames[1])];
    near(a[0], b[0]) && near(a[2], b[2]) && !near(a[1], b[1])
}

fn same(now: &[Rect], before: &[Rect]) -> bool {
    now.iter().zip(before).all(|(now, before)| {
        let mut pairs = edges(*now).into_iter().zip(edges(*before));
        pairs.all(|(now, before)| near(now, before))
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn linux_windows_take_the_places_of_a_custom_layout_from_the_tray() {
    if !require_profile(
        "linux_windows_take_the_places_of_a_custom_layout_from_the_tray",
        &PROFILES,
    ) {
        return;
    }
    let mut desk = Desk::open("layouts: [tall]\n");
    desk.settled("the layout of the file", side_by_side);
    desk.choose(TrayAction::SelectCustomLayout("rows".into()));
    desk.settled("the layout of the user", stacked);
}

/// One layout holds for all monitors: the windows still follow the layout of the profile.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn linux_windows_follow_a_profile_and_go_back_when_it_ends() {
    if !require_profile(
        "linux_windows_follow_a_profile_and_go_back_when_it_ends",
        &PROFILES,
    ) {
        return;
    }
    let mut desk = Desk::open(
        "layouts: [tall, column]\nindependent-layouts-per-output: false\nprofiles:\n  - name: evening\n    when:\n      \
         time: { days: [mon], from: \"18:00\", to: \"23:00\" }\n    set: { layouts: [column] }\n",
    );
    let before = desk.settled("without the profile", side_by_side);
    desk.choose(TrayAction::UseProfile(Some("evening".into())));
    desk.settled("with the profile", |now| !side_by_side(now));
    desk.choose(TrayAction::UseProfile(None));
    desk.settled("after the profile", |now| same(now, &before));
}
