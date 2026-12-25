// SPDX-License-Identifier: GPL-3.0-or-later
//! Live checks of pointer hold (Linux) and keyboard history (Linux and macOS). Each run owns a
//! fresh session.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use tessera_app::wiring::{App, Input};
use tessera_core::geometry::Rect;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::notices::TOAST_ACTION_LIFETIME;
use tessera_ui::{ActionBus, AppLifecycle, PreferencesHost, Timers};

use crate::undo_live::{
    Desk, GAP, GapPage, Look, STEP, STILL, WIDER, apart, origin, run_scenario, saved_gap,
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
}

impl<P: InputPage, F: Fn() -> Option<Vec<Rect>>> Look for Scenario<P, F> {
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
            check,
            moved: false,
            step: Step::Start,
            since: Instant::now(),
            last: Vec::new(),
            equal: 0,
            before: Vec::new(),
            middle: Vec::new(),
        },
    )
}
