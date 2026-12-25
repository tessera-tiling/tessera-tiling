// SPDX-License-Identifier: GPL-3.0-or-later
//! Live checks of pointer hold (Linux) and keyboard history (Linux and macOS). Each run owns a
//! fresh session.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use tessera_app::wiring::{App, Input, preferences_model, preferences_on_change};
use tessera_backend::{InspectionRequest, InspectionScope, TitleVisibility};
use tessera_core::geometry::Rect;
use tessera_core::rules::WindowRuleSet;
use tessera_ui::preferences::OpenWindows;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::pages::notices::TOAST_ACTION_LIFETIME;
use tessera_ui::{
    ActionBus, AppLifecycle, NotificationStrategy, Notifier, PreferencesHost, Timers,
};

use crate::harness::Silent;
use crate::undo_live::{
    Desk, GAP, GapPage, Outcome, POLL, STEP, STILL, TITLES, WIDER, apart, end, saved_gap,
    session_state,
};

pub use tessera_backend_test_support::pointer::Pointer as KwinPointer;

const MIDDLE: u32 = 24;

#[derive(Clone, Copy, Debug)]
pub enum Check<T> {
    Hover(T),
    Keys,
}

/// The toolkit reports actual hover without keyboard focus, independently of pointer injection.
pub trait InputPage: GapPage {
    type Pointer: 'static;
    fn move_to_undo(&self, pointer: &mut Self::Pointer, origin: Option<(i32, i32)>) -> bool;
    fn hovering_without_focus(&self) -> bool;
    /// Gives the undo key of the platform to the window.
    fn undo_key(&self);
}

/// Wayland clients lack global coordinates. Ask the compositor for the client origin of
/// Preferences; the two test windows can belong to this process too.
fn origin(app: &App) -> Option<(i32, i32)> {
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

#[derive(Debug, Clone, Copy)]
enum Step {
    Start,
    Point,
    Hold,
    First,
    Second,
    Once,
    Twice,
}

struct Scenario<P: InputPage, F> {
    check: Check<P::Pointer>,
    moved: bool,
    session: Rc<RefCell<App>>,
    config: PathBuf,
    page: P,
    frames: F,
    step: Step,
    since: Instant,
    last: Vec<Rect>,
    equal: u32,
    before: Vec<Rect>,
    middle: Vec<Rect>,
}

impl<P: InputPage, F: Fn() -> Option<Vec<Rect>>> Scenario<P, F> {
    fn enter(&mut self, step: Step) {
        self.step = step;
        self.since = Instant::now();
        self.equal = 0;
    }

    fn look(&mut self) -> Result<bool, String> {
        self.session
            .borrow_mut()
            .handle(Input::Tick)
            .result
            .map_err(|e| e.to_string())?;
        let frames = (self.frames)().unwrap_or_default();
        self.equal = if frames.len() >= 2 && frames == self.last {
            self.equal + 1
        } else {
            0
        };
        self.last = frames;
        let shown = self.page.shown_gap();
        let saved = saved_gap(&self.config);
        let settled = |gap| {
            self.equal >= STILL && shown == Some(gap) && saved == Some(gap) && apart(&self.last)
        };
        let elapsed = self.since.elapsed();
        if elapsed > STEP {
            return Err(format!(
                "{:?} timed out: shown {shown:?}, saved {saved:?}, frames {:?}, original {:?}, intermediate {:?}; {}",
                self.step,
                self.last,
                self.before,
                self.middle,
                session_state(&self.session.borrow())
            ));
        }
        match self.step {
            Step::Start if settled(GAP) => {
                let (gap, next) = match &self.check {
                    Check::Hover(_) => (WIDER, Step::Point),
                    Check::Keys => (MIDDLE, Step::First),
                };
                if self.page.set_gap(gap) {
                    self.before.clone_from(&self.last);
                    self.enter(next);
                }
            }
            Step::Point if self.page.offers_undo() => {
                if self.moved && self.page.hovering_without_focus() {
                    self.enter(Step::Hold);
                } else if let Check::Hover(pointer) = &mut self.check {
                    let at = origin(&self.session.borrow());
                    self.moved = self.page.move_to_undo(pointer, at);
                }
            }
            Step::Hold => {
                if !self.page.offers_undo() || !self.page.hovering_without_focus() {
                    return Err(format!("lost Undo or unfocused hover after {elapsed:?}"));
                }
                return Ok(elapsed >= TOAST_ACTION_LIFETIME + Duration::from_secs(2)
                    && settled(WIDER)
                    && self.last != self.before);
            }
            // Leave the one-second slider coalescing interval before the second edit.
            Step::First
                if settled(MIDDLE)
                    && self.last != self.before
                    && elapsed >= Duration::from_secs(2)
                    && self.page.set_gap(WIDER) =>
            {
                self.middle.clone_from(&self.last);
                self.enter(Step::Second);
            }
            Step::Second
                if settled(WIDER) && self.last != self.middle && self.last != self.before =>
            {
                self.page.undo_key();
                self.enter(Step::Once);
            }
            Step::Once if settled(MIDDLE) && self.last == self.middle => {
                self.page.undo_key();
                self.enter(Step::Twice);
            }
            Step::Twice if settled(GAP) && self.last == self.before => return Ok(true),
            _ => {}
        }
        Ok(false)
    }
}

/// Looks every [`POLL`], one look after the other: a look may turn the loop itself.
fn poll<R, P, F>(runtime: Rc<R>, mut scenario: Scenario<P, F>, outcome: Outcome)
where
    R: AppLifecycle + Timers + 'static,
    P: InputPage + 'static,
    F: Fn() -> Option<Vec<Rect>> + 'static,
{
    let next = Rc::clone(&runtime);
    runtime.once_after(
        POLL,
        Box::new(move || {
            let failures = next.take_failures();
            let looked = if failures.is_empty() {
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| scenario.look()))
                    .unwrap_or_else(|_| {
                        Err(format!(
                            "{:?}: live input or observation panicked",
                            scenario.step
                        ))
                    })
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

pub fn check_input<R, P, F>(
    runtime: Rc<R>,
    desk: &Desk,
    page: P,
    check: Check<P::Pointer>,
    frames: F,
) -> Result<(), String>
where
    R: PreferencesHost + AppLifecycle + Timers + ActionBus + 'static,
    P: InputPage + 'static,
    F: Fn() -> Option<Vec<Rect>> + 'static,
{
    let dir = tempfile::tempdir().map_err(|error| error.to_string())?;
    let config = dir.path().join("tessera.yml");
    let text = format!(
        "tiling-enabled: true\nfloat-small-windows: false\nwindow-margins: true\n\
         window-margin-size: {GAP}\nlayouts:\n  - tall\n{}",
        desk.rules
    );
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
    let on_change = preferences_on_change(
        Rc::clone(&session),
        Rc::default(),
        Rc::new(RefCell::new(notifier)),
        Rc::new(Cell::new("en")),
        tessera_i18n::LocaleEnv::new(Some("en"), &[]),
    );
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
        Rc::new(on_change),
    );
    runtime.connect_activate(Rc::new(|| {}));
    let _hold = runtime.hold();

    let outcome: Outcome = Rc::default();
    let opener = Rc::clone(&runtime);
    let ended = Rc::clone(&outcome);
    runtime.once_after(
        POLL,
        Box::new(move || {
            opener.activate_action(&preferences_page_action(SectionId::Spacing));
            let scenario = Scenario {
                session,
                config,
                page,
                frames,
                check,
                moved: false,
                step: Step::Start,
                since: Instant::now(),
                last: Vec::new(),
                equal: 0,
                before: Vec::new(),
                middle: Vec::new(),
            };
            poll(opener, scenario, ended);
        }),
    );
    runtime.run(&[]);
    outcome
        .borrow_mut()
        .take()
        .unwrap_or_else(|| Err("the loop of the toolkit ended before the scenario".to_owned()))
}
