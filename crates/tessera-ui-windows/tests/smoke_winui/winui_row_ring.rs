// SPDX-License-Identifier: GPL-3.0-or-later
//! The focus frame of a row of the layout cycle, read from the pixels of the live window. WinUI
//! draws the frame and decides its place, width and colours; the ring of the core is for the
//! toolkits that draw their own.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::plugin::notify_accent;
use tessera_ui::toolkit::component::TextRef;
use tessera_ui::toolkit::names::Color;
use tessera_ui::wcag::{contrast_ratio, minimum_contrast};
use tessera_ui_test_support::conformance::RING_ACCENT;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_UP};

use super::winui_reorder_live::{open_cycle, seek_items};
use crate::common::keys::{focus_when, focused, press, tab_to};
use crate::common::scheme::{SystemColors, show_scheme};
use crate::common::uia::{Printed, click_at, live_window, process_window, pump_for};

/// How far outside and inside the edge of a row its frame is looked for, in points.
const OUTSIDE: f64 = 3.0;
const INSIDE: f64 = 5.0;

struct Cycle {
    window: HWND,
    /// The accessible name of the list.
    list: String,
    rows: Vec<(String, RECT)>,
    shot: Printed,
}

impl Cycle {
    /// Reads the rows and the pixels again after an input.
    fn look(&mut self) {
        // The fill of a row fades; no event says that it is done.
        pump_for(Duration::from_millis(400));
        self.rows = seek_items(self.window, &self.list).expect("the rows stay on the page");
        self.shot = Printed::of(self.window);
    }

    fn click(&mut self, row: usize) {
        let (name, at) = self.rows[row].clone();
        assert!(
            click_at((at.left + at.right) / 2, (at.top + at.bottom) / 2),
            "the click on {name:?} is sent"
        );
        focus_when(self.window, &name, |at| at.name == name);
        self.look();
    }

    fn key(&mut self, row: usize) {
        let (away, back) = if row == 0 {
            (VK_DOWN, VK_UP)
        } else {
            (VK_UP, VK_DOWN)
        };
        tab_to(self.window, "a row of the cycle", |at| {
            self.rows.iter().any(|(name, _)| *name == at.name)
        });
        press(self.window, away);
        let name = self.rows[row].0.clone();
        for _ in 0..self.rows.len() {
            if focused(self.window).is_none_or(|at| at.name != name) {
                press(self.window, back);
            }
        }
        focus_when(self.window, &name, |at| at.name == name);
        self.look();
    }

    /// The pixels across the edge of row `row`, from outside to inside: top, right, bottom and
    /// left, each at a quarter, the middle and three quarters of the side.
    fn edges(&self, row: usize) -> Vec<Vec<[f64; 3]>> {
        let at = self.rows[row].1;
        let device = |points: f64| (points * f64::from(self.shot.dpi) / 96.0).round() as i32;
        let across = -device(OUTSIDE)..device(INSIDE);
        let line = |pixel: &dyn Fn(i32) -> (i32, i32)| {
            across
                .clone()
                .map(|step| {
                    let (x, y) = pixel(step);
                    self.shot.at(x, y).map(f64::from)
                })
                .collect()
        };
        let mut lines = Vec::new();
        for part in 1..4 {
            let x = at.left + (at.right - at.left) * part / 4;
            let y = at.top + (at.bottom - at.top) * part / 4;
            lines.push(line(&|step| (x, at.top + step)));
            lines.push(line(&|step| (at.right - 1 - step, y)));
            lines.push(line(&|step| (x, at.bottom - 1 - step)));
            lines.push(line(&|step| (at.left + step, y)));
        }
        lines
    }
}

/// How many pixels of each line stand out from the same line of the row without the frame.
fn frame(with: &[Vec<[f64; 3]>], without: &[Vec<[f64; 3]>]) -> Vec<usize> {
    let least = minimum_contrast(Color::Focus, false).expect("a focus mark has a contrast");
    with.iter()
        .zip(without)
        .map(|(with, without)| {
            with.iter()
                .zip(without)
                .filter(|(with, without)| contrast_ratio(**with, **without) >= least)
                .count()
        })
        .collect()
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_ring_of_a_cycle_row_is_whole_and_belongs_to_the_keyboard() {
    let _live = live_window();
    let _colors = SystemColors;
    let (_adapter, rows) = open_cycle(&Rc::new(RefCell::new(Vec::new())));
    let window = process_window().expect("the window is open");
    let list = TextRef::new(tessera_i18n::ids::UI_SECTION_LAYOUTS_CYCLE)
        .resolve(&Localizer::with_locale("en"));
    let mut cycle = Cycle {
        window,
        list,
        rows,
        shot: Printed::of(window),
    };
    notify_accent(Some(RING_ACCENT));
    for dark in [false, true] {
        show_scheme(window, dark);
        cycle.look();
        let last = cycle.rows.len() - 1;
        assert!(last > 0, "the list has a first and a last row");
        for row in [0, last] {
            cycle.click(row);
            let clicked = cycle.edges(row);
            cycle.key(row);
            let widths = frame(&cycle.edges(row), &clicked);
            let (least, most) = (widths.iter().min().unwrap(), widths.iter().max().unwrap());
            assert!(
                *least > 0 && most - least <= 1,
                "row {row}, dark {dark}: the frame that a key adds is cut, weak or missing; \
                 pixels at top, right, bottom, left, three times: {widths:?}"
            );
        }
    }
}
