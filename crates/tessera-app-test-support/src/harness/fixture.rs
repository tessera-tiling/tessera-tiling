// SPDX-License-Identifier: GPL-3.0-or-later
//! A session over the fake backend, and the inputs a test hands it.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use tessera_app::wiring::{Announcement, App, Input, Reply};
use tessera_backend::{BackendEvent, BackendFactory, BackendRegistry, Snapshot};

use super::{
    CountingFactory, DriverCalls, Factory, ManualClock, NoWorkspaces, SCREEN_A, SCREEN_B, Shared,
    output_id, snapshot,
};

pub struct Fixture {
    pub session: App,
    pub shared: Arc<Shared>,
    pub config: std::path::PathBuf,
    pub _dir: tempfile::TempDir,
    /// The feedback the inputs handed through [`Fixture::handle`] produced,
    /// until [`Fixture::take_feedback`] reads it.
    pub feedback: Vec<String>,
}

pub fn fixture(config_text: &str) -> Fixture {
    fixture_with(config_text, None)
}

/// Runs the session tick until every custom-layout evaluation was applied,
/// and returns the feedback the ticks produced.
///
/// Custom layouts answer off the command path, so their geometry only reaches
/// the backend on a later tick.
pub fn settle(session: &mut App) -> Vec<String> {
    let mut feedback = Vec::new();
    let mut tick = |session: &mut App| {
        let handled = session.handle(Input::Tick);
        feedback.extend(handled.feedback.into_iter().map(|notice| notice.text));
        handled.result.unwrap();
    };
    tick(session);
    while session.pending_custom_layouts() > 0 {
        assert!(
            session.wait_for_custom_layout(Duration::from_secs(10)),
            "custom layouts never settled"
        );
        tick(session);
    }
    feedback
}

pub fn fixture_with(config_text: &str, inventory: Option<Snapshot>) -> Fixture {
    fixture_in(tempfile::tempdir().unwrap(), config_text, inventory)
}

/// The frame `fixture_off_plan` gives every window: off every layout frame.
pub const OFF_PLAN_FRAME: tessera_core::geometry::Rect =
    tessera_core::geometry::Rect::new(13, 17, 900, 700).unwrap();

pub fn off_plan_frame() -> tessera_core::geometry::Rect {
    OFF_PLAN_FRAME
}

/// A fixture whose windows sit off every layout frame and go back there after each request, so
/// each placement is a real change the session has to request.
pub fn fixture_off_plan(config_text: &str) -> Fixture {
    let mut inventory = snapshot();
    for window in &mut inventory.windows {
        window.frame = off_plan_frame();
        window.client = window.frame;
    }
    let fixture = fixture_with(config_text, Some(inventory));
    fixture.every_window_goes_back();
    fixture
}

/// Opens a second session over a configuration file that already exists, the
/// way a relaunch does, with the licence the first one had.
pub fn reopen(config: &std::path::Path, shared: &Arc<Shared>) -> App {
    // Registries hold `'static` factories; leaking one tiny fake per test is
    // the documented shape of the compiled-in registry.
    let factory: &'static Factory = Box::leak(Box::new(Factory(Arc::clone(shared))));
    let registry = BackendRegistry::new().register(factory);
    let mut session = load_on(config.to_path_buf(), "en", &registry, None, pro());
    session.with_feature_access(pro());
    session
}

/// Runs `command`, then has the fake backend report what it asked for and
/// observes it. A workspace switch or a focus request counts only once an
/// observation confirms it, as in the running session. Returns the feedback
/// the observing tick produced.
pub fn execute_confirmed(
    session: &mut App,
    shared: &Shared,
    command: tessera_core::Command,
) -> Vec<String> {
    session
        .handle(tessera_app::wiring::Input::Command(command))
        .result
        .map(drop)
        .unwrap();
    let intent = session.state().intent;
    {
        let mut inventory = shared.inventory.lock().unwrap();
        let inventory = inventory.get_or_insert_with(snapshot);
        if let Some(workspace) = intent.workspace {
            inventory.workspace = workspace.value;
        }
        if let Some(active) = intent.active_window {
            inventory.active_window = active.value;
        }
    }
    let handled = session.handle(Input::Tick);
    handled.result.unwrap();
    handled
        .feedback
        .into_iter()
        .map(|notice| notice.text)
        .collect()
}

pub fn fixture_in(
    dir: tempfile::TempDir,
    config_text: &str,
    inventory: Option<Snapshot>,
) -> Fixture {
    let shared = Arc::new(Shared::default());
    // Registries hold `'static` factories; leaking one tiny fake per test is
    // the documented shape of the compiled-in registry.
    let factory: &'static Factory = Box::leak(Box::new(Factory(Arc::clone(&shared))));
    load_fixture_in(dir, config_text, inventory, shared, factory, "en")
}

/// [`fixture_with`] over a backend without workspaces, as macOS reports it.
pub fn fixture_without_workspaces(config_text: &str, inventory: Option<Snapshot>) -> Fixture {
    let shared = Arc::new(Shared::default());
    // Registries hold `'static` factories; leaking one tiny fake per test is
    // the documented shape of the compiled-in registry.
    let factory = Box::leak(Box::new(NoWorkspaces(Factory(Arc::clone(&shared)))));
    let dir = tempfile::tempdir().unwrap();
    load_fixture_in(dir, config_text, inventory, shared, factory, "en")
}

/// A fixture whose session reaches the fake driver through a
/// [`Decorated::counting`]. The counters start at zero after the session loaded.
pub fn counting_fixture(config_text: &str) -> (Fixture, Arc<Mutex<DriverCalls>>) {
    let shared = Arc::new(Shared::default());
    let calls = Arc::new(Mutex::new(DriverCalls::default()));
    // Registries hold `'static` factories; leaking one tiny fake per test is
    // the documented shape of the compiled-in registry.
    let factory: &'static CountingFactory = Box::leak(Box::new(CountingFactory::new(
        Arc::clone(&shared),
        Arc::clone(&calls),
    )));
    let fixture = load_fixture_in(
        tempfile::tempdir().unwrap(),
        config_text,
        None,
        shared,
        factory,
        "en",
    );
    *calls.lock().unwrap() = DriverCalls::default();
    (fixture, calls)
}

/// A fixture over a caller-owned `factory` (leaked, like the registry's own) and `locale`.
pub fn load_fixture_in(
    dir: tempfile::TempDir,
    config_text: &str,
    inventory: Option<Snapshot>,
    shared: Arc<Shared>,
    factory: &'static dyn BackendFactory,
    locale: &str,
) -> Fixture {
    build_fixture(dir, config_text, inventory, shared, factory, locale, None)
}

/// Exercise platform policy independently of the build host.
pub fn fixture_on(platform: tessera_ui::Platform, config_text: &str) -> Fixture {
    let shared = Arc::new(Shared::default());
    let factory = Box::leak(Box::new(Factory(Arc::clone(&shared))));
    build_fixture(
        tempfile::tempdir().unwrap(),
        config_text,
        None,
        shared,
        factory,
        "en",
        Some(platform),
    )
}

fn build_fixture(
    dir: tempfile::TempDir,
    config_text: &str,
    inventory: Option<Snapshot>,
    shared: Arc<Shared>,
    factory: &'static dyn BackendFactory,
    locale: &str,
    platform: Option<tessera_ui::Platform>,
) -> Fixture {
    let config = dir.path().join("tessera.yml");
    std::fs::write(&config, config_text).unwrap();

    *shared.opening.lock().unwrap() = inventory.clone();
    *shared.inventory.lock().unwrap() = inventory;
    let registry = BackendRegistry::new().register(factory);
    let mut session = load_on(config.clone(), locale, &registry, platform, free());
    session.with_feature_access(pro());
    shared.take();

    Fixture {
        session,
        shared,
        config,
        _dir: dir,
        feedback: Vec::new(),
    }
}

pub const CONFIG: &str = "layouts:\n  - tall\n  - wide\n";

/// Access with an active licence: every Pro feature is available.
pub fn pro() -> tessera_app::LicenseState {
    tessera_app::uniform_state(tessera_app::FeatureGate::Available)
}

/// Loads a session that starts without Pro, whose licence refuses what its access
/// does not allow the way the official licence does, so the gates answer as they
/// do in the official build. It offers two of the official MCP tools.
pub(crate) fn load_licensed(
    config: std::path::PathBuf,
    locale: &str,
    registry: &BackendRegistry,
) -> App {
    load_on(config, locale, registry, None, free())
}

fn load_on(
    config: std::path::PathBuf,
    locale: &str,
    registry: &BackendRegistry,
    platform: Option<tessera_ui::Platform>,
    licence: tessera_app::LicenseState,
) -> App {
    let monitor_arrangements = Some(config.with_file_name("monitor-arrangements.json"));
    let first_frames = Some(config.with_file_name("first-frames.json"));
    let env = tessera_app::wiring::StartupEnv::hermetic();
    App::load_with_registry_and_env(
        config,
        locale,
        registry,
        Box::new(tessera_app::wiring::SystemClock),
        tessera_app::wiring::StartupEnv {
            monitor_arrangements,
            first_frames,
            platform: platform.or(env.platform),
            extensions: tessera_app::Extensions::none()
                .with_license(crate::extension::FakeLicense(licence))
                .with_mcp_tools(["list_windows", "list_outputs"].map(|name| {
                    tessera_ui::preferences::McpToolRow {
                        name: name.to_owned(),
                        mutates: false,
                    }
                })),
            ..env
        },
    )
    .expect("the configuration loads")
    .0
}

/// Two outputs at 1.25x and 2.0x with the session already refreshed.
pub fn scaled_fixture() -> (Fixture, tessera_core::OutputId, tessera_core::OutputId) {
    use tessera_core::geometry::RationalScale;

    let mut fx = fixture("layouts: [tall]\n");
    let scale_1_25 = RationalScale::new(5, 4).expect("1.25 scale");
    let scale_2_0 = RationalScale::new(2, 1).expect("2.0 scale");
    fx.shared
        .scales
        .lock()
        .unwrap()
        .insert(SCREEN_A, scale_1_25);
    fx.shared.scales.lock().unwrap().insert(SCREEN_B, scale_2_0);
    fx.shared
        .events
        .lock()
        .unwrap()
        .push(BackendEvent::OutputsChanged);
    fx.session.handle(Input::Tick).result.unwrap();
    let a = output_id(&fx.session, "A");
    let b = output_id(&fx.session, "B");
    (fx, a, b)
}

/// Access without a licence where Pro is sold: every Pro feature is locked.
pub fn free() -> tessera_app::LicenseState {
    tessera_app::uniform_state(tessera_app::FeatureGate::Locked)
}

impl Fixture {
    /// Queues a backend event for the session's next poll.
    pub fn push_event(&self, event: BackendEvent) {
        self.shared.events.lock().unwrap().push(event);
    }

    /// Something else puts the windows back where they were when the session started.
    pub fn windows_went_back(&self) {
        let opening = self.shared.opening.lock().unwrap().clone();
        *self.shared.inventory.lock().unwrap() = opening;
    }

    /// The windows are back where they were when the session started, and from now on each goes
    /// back after every request (see [`Shared::windows_go_back`]).
    pub fn every_window_goes_back(&self) {
        self.windows_went_back();
        *self.shared.windows_go_back.lock().unwrap() = true;
    }

    /// Hands the session a [`ManualClock`] and returns it.
    pub fn manual_clock(&mut self) -> ManualClock {
        let clock = ManualClock::new();
        self.session.set_clock(Box::new(clock.clone()));
        *self.shared.clock.lock().unwrap() = Some(clock.clone());
        clock
    }

    /// Drives a Tall or Column client below its real width until the limit is confirmed.
    pub fn confirm_width_floor(&mut self, id: tessera_core::layout::WindowId, width: u32) {
        self.shared
            .inventory
            .lock()
            .unwrap()
            .get_or_insert_with(snapshot);
        *self.shared.windows_go_back.lock().unwrap() = false;
        self.shared.min_widths.lock().unwrap().insert(id, width);
        let state = self.session.state();
        let output = state.window(id).unwrap().output();
        let first = state.tiled_window_ids(output).first() == Some(&id);
        let clock = self.manual_clock();
        self.handle(Input::Command(tessera_core::Command::OnOutput {
            output,
            command: Box::new(tessera_core::Command::SetMainPaneRatio(if first {
                0.4
            } else {
                0.6
            })),
        }))
        .unwrap();
        for _ in 0..6 {
            clock.advance(Duration::from_millis(500));
            self.handle(Input::Tick).unwrap();
        }
        assert_eq!(self.session.state().minimum_floor(id).width, width);
    }

    /// Lets the save delay pass and runs one tick, so the layouts the session
    /// remembers are in the file, as the controller writes them half a
    /// second after the last change. The session gets a [`ManualClock`].
    pub fn write_scheduled_save(&mut self) {
        let clock = self.manual_clock();
        clock.advance(tessera_core::commands::REMEMBERED_LAYOUT_SAVE_DELAY);
        self.handle(Input::Tick).unwrap();
    }

    /// Runs one session tick and returns what the fake backend recorded.
    pub fn tick(&mut self) -> Vec<String> {
        self.handle(Input::Tick).unwrap();
        self.shared.take()
    }

    /// Hands one input to the session's single entry point and keeps the
    /// feedback it produced for [`Fixture::take_feedback`].
    pub fn handle(&mut self, input: Input) -> Result<Reply, tessera_app::AppError> {
        let handled = self.session.handle(input);
        self.feedback
            .extend(handled.feedback.into_iter().map(|notice| notice.text));
        handled.result
    }

    /// The feedback waiting for the HUD: what the handled inputs produced,
    /// then what the session still holds.
    pub fn take_feedback(&mut self) -> Vec<String> {
        let mut feedback = std::mem::take(&mut self.feedback);
        feedback.extend(
            self.session
                .drain_feedback()
                .into_iter()
                .map(|notice| notice.text),
        );
        feedback
    }
}

/// Hands one preferences change to the session's single entry point
/// ([`Input::Preferences`]) and answers it the way the preferences window
/// reads it: the announcement to show, if any.
pub fn apply_change(
    session: &mut App,
    change: tessera_ui::PreferencesChange,
) -> Result<Option<Announcement>, tessera_app::AppError> {
    session
        .handle(Input::Preferences(change))
        .result
        .map(|reply| match reply {
            Reply::Applied => None,
            Reply::Announce(announcement) => Some(announcement),
            other => panic!("a preferences change answered {other:?}"),
        })
}

/// Starts the controller through [`Input::Start`] and answers how the
/// shortcut registration it ran went.
pub fn start_shortcuts(
    session: &mut App,
) -> Result<Vec<tessera_backend::BindingCollision>, tessera_app::AppError> {
    match session.handle(Input::Start).result {
        Ok(Reply::Started { shortcuts }) => shortcuts,
        other => panic!("the start did not complete: {other:?}"),
    }
}

/// The language the interface was switched to, as the calling thread saw it.
///
/// The language listeners are per thread, so each test reads only its own switches and needs
/// no lock.
pub struct InterfaceLanguage(std::rc::Rc<std::cell::Cell<Option<&'static str>>>);

impl InterfaceLanguage {
    /// Starts recording the language switches of the calling thread.
    pub fn watched() -> Self {
        let seen = std::rc::Rc::new(std::cell::Cell::new(None));
        tessera_app::connect_language_changed_while(&seen, |seen, localizer| {
            seen.set(Some(localizer.locale()));
        });
        Self(seen)
    }

    /// The locale of the last switch, or `None` before any switch.
    pub fn get(&self) -> Option<&'static str> {
        self.0.get()
    }
}
