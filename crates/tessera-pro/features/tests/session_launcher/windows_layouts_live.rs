// SPDX-License-Identifier: Elastic-2.0
//! On the live Windows desktop, two windows of the test take the places of a layout of the user and
//! of a profile. The places come from Windows, not from the session, and a rule keeps Tessera away
//! from every other window.
#![allow(unsafe_code)]

use std::sync::Arc;
use std::time::{Duration, Instant};

use tessera_app::wiring::{App, Input, StartupEnv, SystemClock};
use tessera_app_test_support::undo_live::{RULES, TITLES};
use tessera_app_test_support::{FakeContextProfiles, FakeWallClock, live_client};
use tessera_backend_test_support::live_session::require_profile;
use tessera_pro::custom_layout::{CustomLayoutHost, LayoutEvaluator};
use tessera_protocol::request::LayoutRequest;
use tessera_protocol::response::LayoutResponse;
use tessera_ui::tray::TrayAction;
use tessera_worker::CustomLayoutError;
use tessera_worker::engine::LayoutEngine;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowRect};
use windows::core::{HSTRING, PCWSTR};

const STEP: Duration = Duration::from_secs(40);
const TURN: Duration = Duration::from_millis(100);
/// How many equal looks make the windows stand still.
const STILL: u32 = 10;
/// Tessera places windows in whole 96-dpi lengths: above 100% an odd pixel can come back as its
/// neighbour.
const ROUNDING: i32 = 1;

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

pub fn install_engine(app: &mut App) {
    app.install_custom_layouts(Box::new(CustomLayoutHost::new(Arc::new(Engine), None)));
}

pub fn write_rows(dir: &std::path::Path) {
    std::fs::create_dir_all(dir.join("layouts")).expect("the folder of the layouts");
    std::fs::write(dir.join("layouts/rows.js"), ROWS).expect("the layout");
}

struct Desk {
    app: App,
    windows: [HWND; 2],
    _own: Vec<live_client::Client>,
    _dir: tempfile::TempDir,
}

impl Desk {
    fn open(settings: &str) -> Self {
        let dir = tempfile::tempdir().expect("a temporary directory");
        let own = live_client::open(dir.path(), &TITLES).expect("the windows of the test");
        let deadline = Instant::now() + STEP;
        let windows = TITLES.map(|title| {
            let title = HSTRING::from(title);
            loop {
                // SAFETY: `title` lives through the call.
                if let Ok(window) = unsafe { FindWindowW(PCWSTR::null(), &title) } {
                    return window;
                }
                assert!(Instant::now() < deadline, "{title} did not open");
                std::thread::sleep(TURN);
            }
        });
        write_rows(dir.path());
        let file = dir.path().join("tessera.yml");
        std::fs::write(
            &file,
            format!("tiling-enabled: true\nfloat-small-windows: false\n{settings}{RULES}"),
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
        install_engine(&mut app);
        app.install_context_profiles(Box::new(FakeContextProfiles::new(Arc::new(
            FakeWallClock::default(),
        ))));
        app.handle(Input::Start).result.expect("the session starts");
        Self {
            app,
            windows,
            _own: own,
            _dir: dir,
        }
    }

    fn frames(&self) -> [RECT; 2] {
        self.windows.map(|window| {
            let mut frame = RECT::default();
            // SAFETY: any handle value is sound; `frame` is a valid out-pointer.
            unsafe { GetWindowRect(window, &raw mut frame) }.expect("Windows reports the frame");
            frame
        })
    }

    fn choose(&mut self, action: TrayAction) {
        self.app
            .handle(Input::Tray(action))
            .result
            .expect("the session takes the choice of the tray");
    }

    /// The places of the windows, when they stand still and `ready` holds for them.
    fn settled(&mut self, what: &str, ready: impl Fn(&[RECT; 2]) -> bool) -> [RECT; 2] {
        let (deadline, mut last, mut equal) = (Instant::now() + STEP, self.frames(), 0);
        loop {
            std::thread::sleep(TURN);
            self.app.handle(Input::Tick).result.expect("a tick");
            let now = self.frames();
            equal = if now == last { equal + 1 } else { 0 };
            last = now;
            if equal >= STILL && ready(&last) {
                println!("{what}: {last:?}");
                return last;
            }
            assert!(Instant::now() < deadline, "{what}: {last:?}");
        }
    }
}

fn near(a: i32, b: i32) -> bool {
    (a - b).abs() <= ROUNDING
}

fn side_by_side([a, b]: &[RECT; 2]) -> bool {
    near(a.top, b.top) && !near(a.left, b.left)
}

fn stacked([a, b]: &[RECT; 2]) -> bool {
    near(a.left, b.left) && near(a.right, b.right) && !near(a.top, b.top)
}

fn same(a: &[RECT; 2], b: &[RECT; 2]) -> bool {
    a.iter().zip(b).all(|(a, b)| {
        near(a.left, b.left)
            && near(a.top, b.top)
            && near(a.right, b.right)
            && near(a.bottom, b.bottom)
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn windows_take_the_places_of_a_custom_layout_from_the_tray() {
    if !require_profile(
        "windows_take_the_places_of_a_custom_layout_from_the_tray",
        &["windows"],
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
fn windows_follow_a_profile_and_go_back_when_it_ends() {
    if !require_profile(
        "windows_follow_a_profile_and_go_back_when_it_ends",
        &["windows"],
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
