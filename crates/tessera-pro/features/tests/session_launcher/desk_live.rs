// SPDX-License-Identifier: Elastic-2.0
//! macOS, live: the session moves two windows of the test, and no window of anybody else. Each case
//! reads the places from the system, not from the session. Two windows of a second program of the
//! test stand beside them: their places, titles and process stay the same in every case.

use std::sync::Arc;
use std::time::{Duration, Instant};

use tessera_app::wiring::{App, Input, StartupEnv, SystemClock};
use tessera_app_test_support::undo_live::{TITLES, rules};
use tessera_app_test_support::{FakeContextProfiles, FakeWallClock};
use tessera_backend_macos::client::{AxClient, SystemAxClient};
use tessera_backend_test_support::own_windows::OwnWindows;
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_pro::custom_layout::{CustomLayoutHost, LayoutEvaluator};
use tessera_protocol::request::LayoutRequest;
use tessera_protocol::response::LayoutResponse;
use tessera_ui::PreferencesChange;
use tessera_ui::preferences::WelcomePress;
use tessera_ui::tray::TrayAction;
use tessera_worker::CustomLayoutError;
use tessera_worker::engine::LayoutEngine;

#[path = "desk_pointer.rs"]
mod pointer;

/// The titles of the windows that no rule arranges.
const BESIDE: [&str; 2] = ["tessera-beside-a", "tessera-beside-b"];
const STEP: Duration = Duration::from_secs(40);
const TURN: Duration = Duration::from_millis(100);
/// How many equal looks make the windows stand still.
const STILL: u32 = 10;

/// A layout of the user that puts the windows one above the other.
pub const ROWS: &str = "function layout() { return { getFrameAssignments: function (windows, screen) {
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

/// Gives `app`, whose settings are in `dir`, the engine and nothing else.
pub fn install_engine(app: &mut App) {
    app.install_custom_layouts(Box::new(CustomLayoutHost::new(Arc::new(Engine), None)));
}

pub fn write_rows(dir: &std::path::Path) {
    std::fs::create_dir_all(dir.join("layouts")).expect("the folder of the layouts");
    std::fs::write(dir.join("layouts/rows.js"), ROWS).expect("the layout");
}

/// One place, title and process: what no case may change in a window beside.
type Seen = (Rect, String, Option<u32>);

struct Desk {
    app: App,
    client: SystemAxClient,
    windows: Vec<WindowId>,
    /// Where the windows stood before the session started.
    first: Vec<Rect>,
    beside: [(WindowId, Seen); 2],
    _own: OwnWindows,
    _dir: tempfile::TempDir,
}

fn seen(client: &SystemAxClient, id: WindowId) -> Seen {
    let window = client.window(id).expect("a window of the test");
    (window.frame, window.title, window.pid)
}

impl Desk {
    fn open(config: &str, first_question: bool) -> Self {
        let client = SystemAxClient::new();
        let mut own = OwnWindows::default();
        let (pid, other) = (own.open(&TITLES), own.open(&BESIDE));
        let deadline = Instant::now() + STEP;
        let (windows, beside) = loop {
            let all = client.windows().expect("the windows of the system");
            let id = |(pid, title): (u32, &str)| {
                all.iter()
                    .find(|w| w.pid == Some(pid) && w.title == title)
                    .map(|w| w.window_id)
            };
            let mine = [(pid, TITLES[0]), (pid, TITLES[1])].map(id);
            let others = BESIDE.map(|title| id((other, title)));
            if let ([Some(a), Some(b)], [Some(c), Some(d)]) = (mine, others) {
                break (vec![a, b], [c, d]);
            }
            assert!(
                Instant::now() < deadline,
                "the windows of the test did not open"
            );
            std::thread::sleep(TURN);
        };
        let dir = tempfile::tempdir().expect("a temporary directory");
        write_rows(dir.path());
        let file = dir.path().join("tessera.yml");
        std::fs::write(
            &file,
            format!("float-small-windows: false\n{config}{}", rules()),
        )
        .expect("the settings");
        tessera_app::platform::serve_integrations(&tessera_app::ProcessLanguage::default())
            .expect("the session integrations");
        let registry =
            tessera_app::platform::backend_registry().expect("a backend for this session");
        let env = StartupEnv {
            first_question,
            ..StartupEnv::hermetic()
        };
        let frames = windows.iter().map(|id| seen(&client, *id).0).collect();
        let beside = beside.map(|id| (id, seen(&client, id)));
        let (mut app, _) =
            App::load_with_registry_and_env(file, "en", &registry, Box::new(SystemClock), env)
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
            client,
            windows,
            first: frames,
            beside,
            _own: own,
            _dir: dir,
        }
    }

    fn frames(&self) -> Vec<Rect> {
        self.windows
            .iter()
            .map(|id| seen(&self.client, *id).0)
            .collect()
    }

    fn turn(&mut self) {
        super::window_sessions_live::wait_for_session(&self.app, TURN);
        self.app.handle(Input::Tick).result.expect("a tick");
    }

    fn give(&mut self, input: Input) {
        self.app
            .handle(input)
            .result
            .expect("the session takes the input");
    }

    /// The places of the windows, when they stand still and `ready` holds for them.
    fn settled(&mut self, what: &str, ready: impl Fn(&[Rect]) -> bool) -> Vec<Rect> {
        let (deadline, mut last, mut equal) = (Instant::now() + STEP, Vec::new(), 0);
        loop {
            self.turn();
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

    /// The windows of the other program are the same, and so ends the case.
    fn end(self) {
        for (id, before) in &self.beside {
            assert_eq!(seen(&self.client, *id), *before, "a window beside changed");
            println!("beside: {before:?}");
        }
    }
}

fn beside(frames: &[Rect]) -> bool {
    frames[0].x() != frames[1].x() && frames[0].y() == frames[1].y()
}

fn stacked(frames: &[Rect]) -> bool {
    frames[0].x() == frames[1].x()
        && frames[0].width() == frames[1].width()
        && frames[0].y() != frames[1].y()
}

/// No window moves while the question of the first start waits, and all of them after the answer.
fn first_start() {
    let mut desk = Desk::open("layouts: [tall]\n", true);
    for _ in 0..50 {
        desk.turn();
        assert_eq!(
            desk.frames(),
            desk.first,
            "a window moved before the answer"
        );
    }
    let welcome = desk.app.welcome().expect("the question of the first start");
    assert!(welcome.can_arrange, "{welcome:?}");
    println!("before the answer: {:?}", desk.first);
    desk.give(Input::Preferences(
        PreferencesChange::SetWelcomeStartAtLogin(false),
    ));
    desk.give(Input::Preferences(PreferencesChange::PressWelcome(
        WelcomePress::Arrange,
    )));
    desk.settled("after the answer", beside);
    desk.end();
}

/// Two windows that stand wrong go back to their places.
fn reorganize() {
    let mut desk = Desk::open("layouts: [tall]\n", false);
    let placed = desk.settled("in their places", beside);
    for (id, by) in desk.windows.iter().zip([70, 140]) {
        desk.client
            .set_position(*id, 60 + by, 60 + by)
            .expect("the window moves");
    }
    std::thread::sleep(Duration::from_secs(1));
    let wrong = desk.frames();
    assert!(
        wrong.iter().zip(&placed).all(|(a, b)| a != b),
        "no window stands wrong: {wrong:?}"
    );
    println!("wrong: {wrong:?}");
    desk.give(Input::Tray(TrayAction::Reevaluate));
    // No tick here: a tick alone can put the windows back.
    let deadline = Instant::now() + Duration::from_secs(5);
    while desk.frames() != placed {
        assert!(
            Instant::now() < deadline,
            "the command did not put the windows back: {:?}",
            desk.frames()
        );
        std::thread::sleep(TURN);
    }
    desk.settled("reorganized", |now| now == placed);
    desk.end();
}

/// The windows of another program keep their places while the layout and the gap change.
fn other_program() {
    let mut desk = Desk::open("layouts: [tall, column]\n", false);
    desk.settled("side by side", beside);
    desk.give(Input::Tray(TrayAction::SelectLayout(
        tessera_core::layout::LayoutId::Column,
    )));
    desk.settled("another layout", |now| !beside(now));
    desk.end();
}

fn custom_layout() {
    let mut desk = Desk::open("layouts: [tall]\n", false);
    desk.settled("the layout of the file", beside);
    desk.give(Input::Tray(TrayAction::SelectCustomLayout("rows".into())));
    desk.settled("the layout of the user", stacked);
    desk.end();
}

fn profile() {
    let mut desk = Desk::open(
        "layouts: [tall, column]\nindependent-layouts-per-output: false\nprofiles:\n  - name: evening\n    when:\n      \
         time: { days: [mon], from: \"18:00\", to: \"23:00\" }\n    set: { layouts: [column] }\n",
        false,
    );
    let before = desk.settled("without the profile", beside);
    desk.give(Input::Tray(TrayAction::UseProfile(Some("evening".into()))));
    desk.settled("with the profile", |now| !beside(now));
    desk.give(Input::Tray(TrayAction::UseProfile(None)));
    desk.settled("after the profile", |now| now == before);
    desk.end();
}

/// Runs the case `name` on the main thread, where AppKit reads the displays.
pub fn run(name: &str) {
    if !SystemAxClient::new().is_process_trusted() {
        return tessera_ui_test_support::test_support::test_env::unrun(
            "desk_live",
            "Accessibility",
            "this process has no Accessibility trust",
        );
    }
    tessera_app::platform::use_session_folders();
    match name {
        "first_start" => first_start(),
        "reorganize" => reorganize(),
        "other_program" => other_program(),
        "custom_layout" => custom_layout(),
        "profile" => profile(),
        "pointer" => pointer::run(),
        other => panic!("no case {other}"),
    }
    println!("test desk_live::{name} ... ok\ntest result: ok. 1 passed; 0 failed");
}
