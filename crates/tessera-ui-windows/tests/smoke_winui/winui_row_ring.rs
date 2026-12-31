// SPDX-License-Identifier: GPL-3.0-or-later
//! The focus ring of a row of the layout cycle, read from the pixels of the live window.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::TextRef;
use tessera_ui_test_support::conformance::{RowRing, assert_row_ring_conforms};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::Accessibility::UIA_ListItemControlTypeId;
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_DOWN, VK_UP};

use super::winui_reorder_live::{open_cycle, seek_items};
use crate::common::keys::{focus_when, focused, press, tab_to};
use crate::common::scheme::{SystemColors, show_scheme};
use crate::common::uia::{Printed, click_at, live_window, process_window, pump_for};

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

    fn scale(&self) -> f64 {
        f64::from(self.shot.dpi) / 96.0
    }
}

impl RowRing for Cycle {
    fn show(&mut self, dark: bool) {
        show_scheme(self.window, dark);
        self.look();
    }

    fn rows(&self) -> usize {
        self.rows.len()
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
            at.kind == UIA_ListItemControlTypeId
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

    fn size(&self, row: usize) -> (f64, f64) {
        let at = self.rows[row].1;
        (
            f64::from(at.right - at.left) / self.scale(),
            f64::from(at.bottom - at.top) / self.scale(),
        )
    }

    fn pixel(&self, row: usize, x: f64, y: f64) -> [u8; 3] {
        let at = self.rows[row].1;
        let device = |points: f64| (points * self.scale()) as i32;
        self.shot
            .at(at.left + device(x), at.top + device(y))
            .map(|channel| channel as u8)
    }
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
    assert_row_ring_conforms(&mut Cycle {
        window,
        list,
        rows,
        shot: Printed::of(window),
    });
}
