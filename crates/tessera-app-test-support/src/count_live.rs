// SPDX-License-Identifier: GPL-3.0-or-later
//! The number of windows in the main pane on a real desktop, one scenario for every toolkit: the
//! reader clicks plus and minus and types a number, and after each action the control, the file
//! and two real windows are read again. The layouts are kept for each area and each monitor, and
//! the monitor in use has a main pane size of its own in the file.
//!
//! Every action prints one line, so a run is a table; an action that fails does not end the run.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use tessera_app::wiring::{App, Input, preferences_model};
use tessera_core::geometry::Rect;
use tessera_core::layout::LayoutId;
use tessera_core::model::WorkspaceId;
use tessera_ui::preferences::PreferencesChange;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::{ActionBus, AppLifecycle, PreferencesHost, Timers};

use crate::undo_live::{
    Change, Desk, Look, Opened, STEP, STILL, apart, origin, run_scenario, session_state,
};

/// How long one action may take to reach the control, the file and the windows.
const ACTION: Duration = Duration::from_secs(15);
/// The main pane size the file holds for the monitor in use.
const SIZE: u32 = 40;
const SETTINGS: &str = "tiling-enabled: true\nfloat-small-windows: false\nwindow-margins: true\n\
    window-margin-size: 8\nlayouts:\n  - tall\n  - wide\nactive-layout: tall\n\
    independent-layouts-per-output: true\nper-workspace-layouts: true\n\
    tessera-workspace-layouts:\n  \"0\":\n    layout: tall\n  \"1\":\n    layout: wide\n";

/// How the reader ends a typed number.
#[derive(Clone, Copy, Debug)]
pub enum End {
    Return,
    /// The focus goes to another control.
    Leave,
    /// Nothing: the text stays in the box, not confirmed.
    Open,
}

/// The number of main windows in one toolkit's window. `origin` is the place of that window on
/// the desktop, where the window system tells it. A call answers `false` while the control is not
/// on screen, and the scenario then asks again.
pub trait CountPage {
    /// The number the control shows.
    fn shown_count(&self) -> Option<u32>;
    /// Clicks plus (`more`) or minus with the pointer of the desktop.
    fn press(&mut self, more: bool, origin: Option<(i32, i32)>) -> bool;
    /// Whether the control has a box to type in.
    fn has_box(&self) -> bool;
    /// Types `count` into the box with the keyboard of the desktop and ends it.
    fn type_in(&mut self, count: u32, end: End, origin: Option<(i32, i32)>) -> bool;
}

#[derive(Clone, Copy, Debug)]
enum Act {
    Press(bool),
    Type(End),
    /// Types this number, leaves the box open and clicks minus: the step starts from it.
    TypeThenMinus(u32),
}

/// Each action and the number it gives; every one starts from another number. The step after a
/// typed number starts above the minimum, where the minus button takes a click.
const ACTS: [(&str, Act, u32); 8] = [
    ("plus", Act::Press(true), 2),
    ("minus", Act::Press(false), 1),
    ("2 and Return", Act::Type(End::Return), 2),
    ("minus again", Act::Press(false), 1),
    ("2 and leave", Act::Type(End::Leave), 2),
    ("minus once more", Act::Press(false), 1),
    ("3 and Return", Act::Type(End::Return), 3),
    ("2, then minus", Act::TypeThenMinus(2), 1),
];

#[derive(Clone, Copy, Debug)]
enum Step {
    /// The windows are tiled with one main window.
    Tiled,
    /// The monitor in use got its own main pane size.
    Sized,
    Do(usize),
    Answer(usize),
}

struct Scenario<P, F> {
    system: &'static str,
    session: Rc<RefCell<App>>,
    config: PathBuf,
    change: Change,
    page: P,
    frames: F,
    step: Step,
    since: Instant,
    last: Vec<Rect>,
    /// The workspace and the layout in force before the first action; every action keeps them.
    arranged: Option<(WorkspaceId, LayoutId)>,
    equal: u32,
    before: Vec<Rect>,
    /// The number of [`Act::TypeThenMinus`] stands in the box.
    typed: bool,
    failed: bool,
}

/// The keys above each line `key: value` of a block-style YAML text, with the value.
fn places(text: &str, key: &str) -> Vec<(String, String)> {
    let mut above: Vec<(usize, &str)> = Vec::new();
    let mut found = Vec::new();
    for line in text.lines() {
        let Some((name, value)) = line.trim().split_once(':') else {
            continue;
        };
        let indent = line.len() - line.trim_start().len();
        above.retain(|(at, _)| *at < indent);
        if name == key {
            let path: Vec<&str> = above.iter().map(|(_, name)| *name).collect();
            found.push((path.join("/"), value.trim().to_owned()));
        }
        above.push((indent, name.trim_matches('"')));
    }
    found
}

impl<P: CountPage, F: Fn() -> Option<Vec<Rect>>> Scenario<P, F> {
    fn enter(&mut self, step: Step) {
        self.step = step;
        self.since = Instant::now();
        self.equal = 0;
    }

    fn still(&self) -> bool {
        self.last.len() == 2 && self.equal >= STILL && apart(&self.last)
    }

    /// The workspace and the layout in force on the monitor in use.
    fn in_force(&self) -> Option<(WorkspaceId, LayoutId)> {
        let session = self.session.borrow();
        let output = preferences_model(&session)
            .layout_output
            .map(tessera_core::model::OutputId::new)?;
        let state = session.state();
        Some((
            state.live_workspace(Some(output)),
            state.effective(Some(output)).layout(),
        ))
    }

    /// Whether the active layout places two windows one under the other for `count` main windows.
    fn expects_stacked(&self, count: u32) -> Option<bool> {
        let session = self.session.borrow();
        let output = preferences_model(&session)
            .layout_output
            .map(tessera_core::model::OutputId::new)?;
        let layout = session.state().effective(Some(output));
        let area = session.state().output_work_area(output)?;
        let options = tessera_core::layout::LayoutOptions {
            main_pane_count: count as usize,
            ..layout.user().options
        };
        let placed = tessera_core::layout::compute_layout(
            layout.layout(),
            area,
            &[
                tessera_core::layout::WindowTile {
                    window: tessera_core::layout::WindowId::new(1),
                },
                tessera_core::layout::WindowTile {
                    window: tessera_core::layout::WindowId::new(2),
                },
            ],
            &options,
        )
        .ok()?;
        Some(matches!(
            placed.as_slice(),
            [one, other] if one.frame.x() == other.frame.x() && one.frame.y() != other.frame.y()
        ))
    }

    /// Whether both windows lie one under the other, not side by side.
    fn stacked(&self) -> bool {
        matches!(self.last[..], [one, other] if one.x() == other.x() && one.y() != other.y())
    }

    /// Where the file holds the size of the monitor in use, and the count at the same place.
    fn saved(&self) -> (Option<String>, Option<u32>) {
        let text = std::fs::read_to_string(&self.config).unwrap_or_default();
        let size = f64::from(SIZE) / 100.0;
        let place = places(&text, "main-pane-ratio")
            .into_iter()
            .find(|(place, value)| {
                place.starts_with("tessera-workspace-layouts/")
                    && value
                        .parse::<f64>()
                        .is_ok_and(|value| (value - size).abs() < 1e-6)
            })
            .map(|(place, _)| place);
        // One main window is the default, which the file leaves out.
        let count = place.as_ref().and_then(|place| {
            places(&text, "main-pane-count")
                .into_iter()
                .find(|(at, _)| at == place)
                .map_or(Some(1), |(_, value)| value.parse().ok())
        });
        (place, count)
    }

    fn line(&self, action: &str, result: &str) {
        println!("COUNT | {} | {action} | {result}", self.system);
    }

    fn next(&mut self, act: usize) -> bool {
        self.enter(Step::Do(act + 1));
        act + 1 == ACTS.len()
    }

    fn act(&mut self, at: usize) -> Result<bool, String> {
        let (name, act, wanted) = ACTS[at];
        if !matches!(act, Act::Press(_)) && !self.page.has_box() {
            self.line(name, "no field");
            return Ok(self.next(at));
        }
        if self.page.shown_count() == Some(wanted) {
            self.line(
                name,
                &format!("not run: the control shows {wanted} already"),
            );
            return Ok(self.next(at));
        }
        self.before.clone_from(&self.last);
        // The borrow ends here: a click calls back into the session.
        let origin = origin(&self.session.borrow());
        let done = match act {
            Act::Press(more) => self.page.press(more, origin),
            Act::Type(end) => self.page.type_in(wanted, end, origin),
            Act::TypeThenMinus(count) if !self.typed => {
                self.typed = self.page.type_in(count, End::Open, origin);
                false
            }
            Act::TypeThenMinus(_) => self.page.press(false, origin),
        };
        if done {
            self.enter(Step::Answer(at));
        } else if self.since.elapsed() > STEP {
            return Err(format!("{name}: the control never came on screen"));
        }
        Ok(false)
    }

    fn answer(&mut self, at: usize) -> bool {
        let (name, _, wanted) = ACTS[at];
        let shown = self.page.shown_count();
        let (place, saved) = self.saved();
        let moved =
            self.last != self.before && self.expects_stacked(wanted) == Some(self.stacked());
        let in_force = self.in_force();
        let good = shown == Some(wanted)
            && saved == Some(wanted)
            && moved
            && in_force == self.arranged
            && self.still();
        if !good && self.since.elapsed() <= ACTION {
            return false;
        }
        self.failed |= !good;
        self.line(
            name,
            &format!(
                "{} | wanted {wanted}, shown {shown:?} | saved {saved:?} at {} | windows moved: {moved}, {:?} | in force {in_force:?}",
                if good { "PASS" } else { "FAIL" },
                place.as_deref().unwrap_or("no place"),
                self.last
            ),
        );
        self.next(at)
    }
}

impl<P: CountPage, F: Fn() -> Option<Vec<Rect>>> Look for Scenario<P, F> {
    fn look(&mut self) -> Result<bool, String> {
        let ticked = self.session.borrow_mut().handle(Input::Tick).result;
        ticked.map_err(|error| format!("{:?}: the session failed: {error}", self.step))?;
        let now = (self.frames)().unwrap_or_default();
        self.equal = if now == self.last { self.equal + 1 } else { 0 };
        self.last = now;
        let ended = match self.step {
            Step::Tiled => {
                let monitor = preferences_model(&self.session.borrow()).layout_output;
                if let Some(output) = monitor
                    && self.still()
                    && self.page.shown_count() == Some(1)
                {
                    self.before.clone_from(&self.last);
                    (self.change)(PreferencesChange::OnOutput {
                        output,
                        change: Box::new(PreferencesChange::SetMainPaneRatio(SIZE)),
                    })
                    .map_err(|error| format!("the size of the monitor: {error:?}"))?;
                    self.enter(Step::Sized);
                }
                false
            }
            Step::Sized => {
                if self.still() && self.last != self.before && self.saved().0.is_some() {
                    self.arranged = self.in_force();
                    self.line("start", &format!("in force {:?}", self.arranged));
                    self.enter(Step::Do(0));
                }
                false
            }
            Step::Do(at) => self.act(at)?,
            Step::Answer(at) => self.answer(at),
        };
        if ended {
            return if self.failed {
                Err("an action of the table failed".to_owned())
            } else {
                Ok(true)
            };
        }
        if self.since.elapsed() > STEP {
            return Err(format!(
                "{:?} timed out: the control shows {:?}, the file holds {:?}, the windows are at {:?}; {}",
                self.step,
                self.page.shown_count(),
                self.saved(),
                self.last,
                session_state(&self.session.borrow())
            ));
        }
        Ok(false)
    }
}

/// Runs the scenario for `system` on `runtime` over the two windows of `desk`; `frames` reads
/// their places from the window system.
pub fn count_moves_the_windows<R, P, F>(
    system: &'static str,
    runtime: Rc<R>,
    desk: &Desk,
    page: P,
    frames: F,
) -> Result<(), String>
where
    R: PreferencesHost + AppLifecycle + Timers + ActionBus + 'static,
    P: CountPage + 'static,
    F: Fn() -> Option<Vec<Rect>> + 'static,
{
    run_scenario(
        runtime,
        desk,
        SETTINGS,
        SectionId::Layouts,
        move |opened: Opened| Scenario {
            system,
            session: opened.session,
            config: opened.config,
            change: opened.change,
            page,
            frames,
            step: Step::Tiled,
            since: Instant::now(),
            last: Vec::new(),
            arranged: None,
            equal: 0,
            before: Vec::new(),
            typed: false,
            failed: false,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::places;
    use crate::assert_eq;

    #[test]
    fn a_value_is_found_with_the_keys_above_it() {
        let text = "main-pane-count: 3\ntessera-workspace-layouts:\n  \"0\":\n    layout: tall\n    \
                    outputs:\n      A:\n        main-pane-count: 2\n      B: wide\n";
        assert_eq!(
            places(text, "main-pane-count"),
            [
                (String::new(), "3".to_owned()),
                (
                    "tessera-workspace-layouts/0/outputs/A".to_owned(),
                    "2".to_owned()
                ),
            ]
        );
    }
}
