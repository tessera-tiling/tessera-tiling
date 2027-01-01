// SPDX-License-Identifier: GPL-3.0-or-later
//! The live proof of Undo, one scenario for every toolkit: the user changes the gap in the real
//! Preferences window, the windows of the desktop move and the file holds the new gap; Undo puts
//! the windows, the control and the file back. The session is the real one, over the real backend
//! ([`Desk::live`]) or, where the desktop belongs to a person, over fake windows ([`Desk::fake`]).
//!
//! Pattern: Template Method. The scenario owns the steps and their order; a toolkit gives a
//! [`GapPage`], which only touches the controls of its own window.
//!
//! The steps run as timer callbacks of the toolkit's own loop, so nothing here panics: a panic
//! must not cross a native callback. A failed step ends the loop and is returned.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tessera_app::wiring::{App, Input, preferences_model, preferences_on_change};
use tessera_backend::{BackendRegistry, InspectionRequest, InspectionScope, TitleVisibility};
use tessera_core::geometry::Rect;
use tessera_core::rules::WindowRuleSet;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::pages::notices::TOAST_ACTION_LIFETIME;
use tessera_ui::preferences::{ChangeFailure, OpenWindows, PreferencesChange};
use tessera_ui::{
    ActionBus, AppLifecycle, NotificationStrategy, Notifier, PreferencesHost, Timers,
};

use crate::harness::{Factory, Shared, Silent, snapshot};

/// The gap in the file before the change, and the one the user gives.
pub(crate) const GAP: u32 = 8;
pub(crate) const WIDER: u32 = 40;
/// How often a step looks again.
pub(crate) const POLL: Duration = Duration::from_millis(100);
/// How many equal looks make the windows stand still.
pub(crate) const STILL: u32 = 10;
/// How long one step may take.
pub(crate) const STEP: Duration = Duration::from_secs(40);
/// The titles of the two windows the caller opens; the rules tile no other window.
pub const TITLES: [&str; 2] = ["tessera-undo-a", "tessera-undo-b"];
/// The settings that leave every window alone but the two of the test.
pub fn rules() -> String {
    tessera_backend_test_support::own_windows::beside_a_person(&TITLES)
}

/// What the scenario does to the controls of one toolkit's window. Every call answers `false` or
/// `None` while the control is not on screen, and the scenario then looks again.
pub trait GapPage {
    /// Gives the gap control `pixels`, as the input of a user does.
    fn set_gap(&self, pixels: u32) -> bool;
    /// The gap the control shows.
    fn shown_gap(&self) -> Option<u32>;
    /// Whether the window offers Undo.
    fn offers_undo(&self) -> bool;
    /// Puts the keyboard focus on Undo.
    fn focus_undo(&self) -> bool;
    /// Presses Undo.
    fn press_undo(&self) -> bool;
}

#[derive(Clone, Copy, Debug)]
enum Step {
    /// The windows are tiled with the first gap.
    Tiled,
    /// The user gave the gap control a new value: the window offers Undo.
    Changed,
    /// Undo has the focus since then: the notice stays past its lifetime, and the change reached
    /// the control, the file and the windows.
    Held(Instant),
    /// Undo was pressed: everything is as before.
    Back,
}

struct Scenario<P, F> {
    session: Rc<RefCell<App>>,
    config: PathBuf,
    page: P,
    frames: F,
    step: Step,
    since: Instant,
    last: Vec<Rect>,
    equal: u32,
    before: Vec<Rect>,
}

/// The gap `file` holds.
pub(crate) fn saved_gap(file: &Path) -> Option<u32> {
    std::fs::read_to_string(file)
        .ok()?
        .lines()
        .find_map(|line| line.strip_prefix("window-margin-size:"))?
        .trim()
        .parse()
        .ok()
}

/// Whether no window lies on another, as tiled windows do not. The frame that Windows reports is
/// some pixels wider than the window the user sees.
pub(crate) fn apart(frames: &[Rect]) -> bool {
    const BORDER: u32 = 16;
    frames.iter().enumerate().all(|(at, one)| {
        frames[at + 1..].iter().all(|other| {
            one.intersection(*other)
                .is_none_or(|shared| shared.width() <= BORDER || shared.height() <= BORDER)
        })
    })
}

/// What the session knows of the desktop, to tell a lost integration from a rule that leaves the
/// windows alone.
pub(crate) fn session_state(session: &App) -> String {
    let state = session.state();
    let windows: Vec<_> = state
        .windows
        .values()
        .map(|window| (state.placement_class(window.id()), window.observed.frame))
        .collect();
    format!(
        "the session of {} misses {:?}, tiles: {}, and holds {windows:?}",
        session.backend().id().as_str(),
        session.missing_tiling_operations(),
        state.policy.tiling_enabled
    )
}

/// A scenario on the loop of a toolkit.
pub(crate) trait Look {
    /// One look; `Ok(true)` ends the scenario.
    fn look(&mut self) -> Result<bool, String>;
}

impl<P: GapPage, F: Fn() -> Option<Vec<Rect>>> Scenario<P, F> {
    fn enter(&mut self, step: Step) {
        self.step = step;
        self.since = Instant::now();
        self.equal = 0;
    }

    /// Whether the control, the file and the windows, which stand still, hold `gap`.
    fn holds(&self, gap: u32) -> bool {
        self.equal >= STILL
            && self.page.shown_gap() == Some(gap)
            && saved_gap(&self.config) == Some(gap)
    }
}

impl<P: GapPage, F: Fn() -> Option<Vec<Rect>>> Look for Scenario<P, F> {
    fn look(&mut self) -> Result<bool, String> {
        // The borrow ends here: a control calls back into the session.
        let ticked = self.session.borrow_mut().handle(Input::Tick).result;
        ticked.map_err(|error| format!("{:?}: the session failed: {error}", self.step))?;
        let now = (self.frames)().unwrap_or_default();
        self.equal = if !now.is_empty() && now == self.last {
            self.equal + 1
        } else {
            0
        };
        self.last = now;
        match self.step {
            Step::Tiled => {
                if self.holds(GAP) && apart(&self.last) && self.page.set_gap(WIDER) {
                    self.before = self.last.clone();
                    self.enter(Step::Changed);
                }
            }
            Step::Changed => {
                if self.page.offers_undo() && self.page.focus_undo() {
                    self.enter(Step::Held(Instant::now()));
                }
            }
            Step::Held(from) => {
                if !self.page.offers_undo() {
                    return Err(format!(
                        "the notice went after {:?} with the focus on Undo",
                        from.elapsed()
                    ));
                }
                if from.elapsed() > TOAST_ACTION_LIFETIME + Duration::from_secs(2)
                    && self.holds(WIDER)
                    && self.last != self.before
                {
                    if !self.page.press_undo() {
                        return Err("the held Undo does not answer a press".to_owned());
                    }
                    self.enter(Step::Back);
                }
            }
            Step::Back => {
                if self.holds(GAP) && self.last == self.before {
                    return Ok(true);
                }
            }
        }
        if self.since.elapsed() > STEP {
            return Err(format!(
                "{:?} timed out: the control shows {:?}, the file holds {:?}, Undo offered: {}, \
                 the windows are at {:?} and were at {:?}; {}",
                self.step,
                self.page.shown_gap(),
                saved_gap(&self.config),
                self.page.offers_undo(),
                self.last,
                self.before,
                session_state(&self.session.borrow())
            ));
        }
        Ok(false)
    }
}

/// Looks every [`POLL`], one look after the other: a look may turn the loop itself.
fn poll<R, S>(runtime: Rc<R>, mut scenario: S, outcome: Outcome)
where
    R: AppLifecycle + Timers + 'static,
    S: Look + 'static,
{
    let next = Rc::clone(&runtime);
    runtime.once_after(
        POLL,
        Box::new(move || {
            let failures = next.take_failures();
            let looked = if failures.is_empty() {
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| scenario.look()))
                    .unwrap_or_else(|_| Err("live input or observation panicked".to_owned()))
            } else {
                Err(format!("the toolkit failed: {failures:?}"))
            };
            match looked {
                Ok(false) => poll(next, scenario, outcome),
                Ok(true) => end(&*next, &outcome, Ok(())),
                Err(reason) => end(&*next, &outcome, Err(reason)),
            }
        }),
    );
}

type Outcome = Rc<RefCell<Option<Result<(), String>>>>;

fn end(runtime: &dyn AppLifecycle, outcome: &Outcome, result: Result<(), String>) {
    *outcome.borrow_mut() = Some(result);
    runtime.quit();
}

/// Wayland clients lack global coordinates. Ask the compositor for the client origin of
/// Preferences; the two test windows can belong to this process too.
pub(crate) fn origin(app: &App) -> Option<(i32, i32)> {
    let windows = app
        .backend()
        .inspection()
        .ok()?
        .windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Visible,
            },
            &WindowRuleSet::default(),
        )
        .ok()?;
    let own = windows
        .iter()
        .filter(|w| w.pid == Some(std::process::id()) && !TITLES.contains(&w.title.as_str()))
        .max_by_key(|w| u64::from(w.frame.width()) * u64::from(w.frame.height()))?;
    let (x, y) = own
        .frame_extents
        .map_or((0, 0), |e| (e.left as i32, e.top as i32));
    Some((own.frame.x() + x, own.frame.y() + y))
}

/// The windows the scenario moves: the backend that sees them, and the rules of the session.
pub struct Desk {
    pub(crate) registry: BackendRegistry,
    pub(crate) rules: String,
}

impl Desk {
    /// The real session of this desktop. It tiles the two windows the caller opened with
    /// [`TITLES`] and no other window.
    pub fn live() -> Result<Self, String> {
        crate::test_env::admit_live_peer();
        tessera_app::platform::serve_integrations(&tessera_app::ProcessLanguage::default())
            .map_err(|error| format!("the session integrations: {error}"))?;
        let registry = tessera_app::platform::backend_registry()
            .map_err(|error| format!("a backend for this session: {error}"))?;
        Ok(Self {
            registry,
            rules: rules(),
        })
    }

    /// Fake windows that take the places they are given, and the reader of those places: the
    /// toolkit's window and the file are real, the windows of the desktop stay untouched.
    pub fn fake() -> (Self, impl Fn() -> Option<Vec<Rect>> + 'static) {
        let shared = Arc::new(Shared::default());
        *shared.inventory.lock().unwrap() = Some(snapshot());
        *shared.apply_frames.lock().unwrap() = true;
        // A registry holds `'static` factories: one small fake for each run of a test.
        let factory: &'static Factory = Box::leak(Box::new(Factory(Arc::clone(&shared))));
        let desk = Self {
            registry: BackendRegistry::new().register(factory),
            rules: String::new(),
        };
        let frames = move || {
            let inventory = shared.inventory.lock().unwrap();
            Some(
                inventory
                    .as_ref()?
                    .windows
                    .iter()
                    .map(|w| w.frame)
                    .collect(),
            )
        };
        (desk, frames)
    }
}

/// Runs the scenario on `runtime` over the windows of `desk`, and returns when it ended.
///
/// `frames` reads the places of the windows from the window system, in a fixed order, not from
/// the session.
pub fn undo_moves_the_windows_back<R, P, F>(
    runtime: Rc<R>,
    desk: &Desk,
    page: P,
    frames: F,
) -> Result<(), String>
where
    R: PreferencesHost + AppLifecycle + Timers + ActionBus + 'static,
    P: GapPage + 'static,
    F: Fn() -> Option<Vec<Rect>> + 'static,
{
    let settings = format!(
        "tiling-enabled: true\nfloat-small-windows: false\nwindow-margins: true\n\
         window-margin-size: {GAP}\nlayouts:\n  - tall\n"
    );
    run_scenario(
        runtime,
        desk,
        &settings,
        SectionId::Spacing,
        move |opened| Scenario {
            session: opened.session,
            config: opened.config,
            page,
            frames,
            step: Step::Tiled,
            since: Instant::now(),
            last: Vec::new(),
            equal: 0,
            before: Vec::new(),
        },
    )
}

/// The session a scenario looks at, its file and the change path of its window.
pub(crate) struct Opened {
    pub(crate) session: Rc<RefCell<App>>,
    pub(crate) config: PathBuf,
    pub(crate) change: Change,
}

pub(crate) type Change = Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>;

/// Opens the page `section` over a session with `settings` and the rules of `desk`, and runs the
/// scenario that `start` gives until it ends.
pub(crate) fn run_scenario<R, S>(
    runtime: Rc<R>,
    desk: &Desk,
    settings: &str,
    section: SectionId,
    start: impl FnOnce(Opened) -> S + 'static,
) -> Result<(), String>
where
    R: PreferencesHost + AppLifecycle + Timers + ActionBus + 'static,
    S: Look + 'static,
{
    let dir = tempfile::tempdir().map_err(|error| error.to_string())?;
    let config = dir.path().join("tessera.yml");
    let text = format!("{settings}{}", desk.rules);
    std::fs::write(&config, text).map_err(|error| error.to_string())?;
    let (session, _) = App::load_with_registry(config.clone(), "en", &desk.registry)
        .map_err(|error| format!("the session: {error}"))?;
    let session = Rc::new(RefCell::new(session));

    let silent: Rc<dyn NotificationStrategy> = Rc::new(Silent);
    let notifier = Notifier::with_strategies(
        tessera_settings::NotificationStyle::Hud,
        Rc::clone(&silent),
        silent,
    );
    let change: Change = Rc::new(preferences_on_change(
        Rc::clone(&session),
        Rc::default(),
        Rc::new(RefCell::new(notifier)),
        Rc::new(Cell::new("en")),
        tessera_i18n::LocaleEnv::new(Some("en"), &[]),
    ));
    let read = Rc::clone(&session);
    let snapshot = Rc::new(move || preferences_model(&read.borrow()));
    let model = snapshot();
    runtime
        .register()
        .map_err(|error| format!("the application registers: {error}"))?;
    if runtime.is_remote() {
        return Err("another Tessera owns the application of this desktop".to_owned());
    }
    runtime.configure_preferences(
        model,
        snapshot,
        Rc::new(|| OpenWindows::Unsupported),
        None,
        change.clone(),
    );
    runtime.connect_activate(Rc::new(|| {}));
    let _hold = runtime.hold();

    let outcome: Outcome = Rc::default();
    let opener = Rc::clone(&runtime);
    let ended = Rc::clone(&outcome);
    runtime.once_after(
        POLL,
        Box::new(move || {
            opener.activate_action(&preferences_page_action(section));
            let scenario = start(Opened {
                session,
                config,
                change,
            });
            poll(opener, scenario, ended);
        }),
    );
    runtime.run(&[]);
    outcome
        .borrow_mut()
        .take()
        .unwrap_or_else(|| Err("the loop of the toolkit ended before the scenario".to_owned()))
}

/// Two X11 windows of another program and the reader of their places (Xfce, and KDE Plasma through
/// XWayland). The session of the test tiles no window of its own process.
#[cfg(target_os = "linux")]
pub fn x11_windows() -> Result<impl Fn() -> Option<Vec<Rect>> + 'static, String> {
    use crate::harness::x11_session::{ProgramWindow, read_visible_frame};
    use x11rb::connection::Connection;

    let display = std::env::var("DISPLAY").map_err(|_| "DISPLAY is not set".to_owned())?;
    crate::test_env::assert_not_user_display(&display);
    let (conn, screen) = x11rb::connect(Some(&display)).map_err(|error| error.to_string())?;
    let root = conn.setup().roots[screen].root;
    let mut windows = Vec::new();
    for title in TITLES {
        windows.push(
            ProgramWindow::open(&display, title)
                .ok_or_else(|| format!("{title} was not mapped"))?,
        );
    }
    Ok(move || {
        windows
            .iter()
            .map(|window| read_visible_frame(&conn, root, window.id()))
            .collect()
    })
}

#[cfg(target_os = "macos")]
pub(crate) fn mac_window_diagnostics(
    windows: &mut tessera_backend_test_support::own_windows::OwnWindows,
    client: &tessera_backend_macos::client::SystemAxClient,
    pid: u32,
) -> String {
    use tessera_backend_macos::client::AxClient;
    let child = windows.mac_status(pid);
    let onscreen = client.screen_windows().map(|windows| {
        windows
            .into_iter()
            .filter(|window| window.pid == pid)
            .count()
    });
    let ax = client.windows().map(|windows| {
        windows
            .into_iter()
            .filter(|window| window.pid == Some(pid))
            .count()
    });
    let details = client.owned_window_diagnostics(pid);
    format!(
        "owned pid={pid}; helper={child}; on-screen CG windows={onscreen:?}; backend AX windows={ax:?}; {details}"
    )
}
#[cfg(target_os = "macos")]
pub(crate) fn mac_poll(duration: Duration) {
    // NSWorkspace refreshes runningApplications on the main run loop.
    objc2_foundation::NSRunLoop::currentRunLoop().runUntilDate(
        &objc2_foundation::NSDate::dateWithTimeIntervalSinceNow(duration.as_secs_f64()),
    );
}

/// Two windows of an application that the test starts, and the reader of their places. Dropping the
/// first value closes them. The process needs the Accessibility permission.
#[cfg(target_os = "macos")]
pub fn mac_windows() -> Result<
    (
        tessera_backend_test_support::own_windows::OwnWindows,
        impl Fn() -> Option<Vec<Rect>> + 'static,
    ),
    String,
> {
    use tessera_backend_macos::client::{AxClient, SystemAxClient};

    let client = SystemAxClient::new();
    if !client.is_process_trusted() {
        return Err("no Accessibility permission".to_owned());
    }
    let mut own = tessera_backend_test_support::own_windows::OwnWindows::default();
    let pid = own.open(&TITLES);
    let end = Instant::now() + STEP;
    let windows = loop {
        let windows: Vec<_> = client
            .windows()
            .map_err(|error| format!("{error:?}"))?
            .into_iter()
            .filter(|window| window.pid == Some(pid))
            .map(|window| window.window_id)
            .collect();
        if windows.len() == TITLES.len() {
            break windows;
        }
        if Instant::now() > end {
            let diagnostics = mac_window_diagnostics(&mut own, &client, pid);
            return Err(format!(
                "{} of the two windows opened; {diagnostics}",
                windows.len()
            ));
        }
        mac_poll(Duration::from_millis(200));
    };
    let frames = move || {
        windows
            .iter()
            .map(|window| client.window(*window).ok().map(|window| window.frame))
            .collect()
    };
    Ok((own, frames))
}

#[cfg(test)]
mod tests {
    use super::{App, Desk, Input, Rect, apart, rules, saved_gap};
    use crate::harness::fixture;

    #[test]
    fn a_session_beside_a_person_takes_no_shortcut_and_returns_no_window() {
        let taken = |settings: &str| {
            let mut fx = fixture(settings);
            fx.session.handle(Input::Start).result.unwrap();
            let keys = fx.shared.shortcut_registrations.lock().unwrap().concat();
            let returns = fx.session.state().policy.return_windows_with_monitor;
            let (_, problems) =
                App::load_with_registry(fx.config.clone(), "en", &Desk::fake().0.registry).unwrap();
            assert!(problems.is_empty(), "{problems:?}");
            (keys.len(), returns)
        };
        assert_eq!(taken(&rules()), (0, false));
        let (keys, returns) = taken("layouts: [tall]\n");
        assert!(keys > 0 && returns, "the defaults: {keys} shortcuts");
    }

    #[test]
    fn tiled_windows_do_not_lie_on_each_other() {
        let at = |x, y| Rect::new(x, y, 320, 268).unwrap();
        assert!(!apart(&[at(800, 379), at(840, 400)]));
        assert!(apart(&[at(0, 0), at(306, 0)]));
        assert!(apart(&[at(0, 0), at(328, 0)]));
    }

    #[test]
    fn the_saved_gap_is_the_one_of_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("tessera.yml");
        assert_eq!(saved_gap(&file), None);
        std::fs::write(&file, "window-margins: true\nwindow-margin-size: 40\n").unwrap();
        assert_eq!(saved_gap(&file), Some(40));
    }
}
