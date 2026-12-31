// SPDX-License-Identifier: GPL-3.0-or-later
//! The focus ring of a row of the layout cycle, read from the pixels of the whole window, so a
//! ring that its list cuts is not whole. The accent and the scheme come through the runtime, as a
//! choice of the person does.

use super::reload::open_on;
use crate::support;
use tessera_ui::SectionId;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::plugin::{notify_accent, notify_scheme};
use tessera_ui::view_model::UiModel;
use tessera_ui_qt::platform::shim::Root;
use tessera_ui_test_support::conformance::{RowRing, assert_row_ring_conforms};

const KEY_TAB: i32 = 0x0100_0001;
const KEY_BACKTAB: i32 = 0x0100_0002;
const SHIFT: i32 = 0x0200_0000;

/// The rendered window.
struct Picture {
    stride: usize,
    samples: usize,
    /// Picture pixels in one point of the window.
    scale: f64,
    pixels: Vec<u8>,
}

impl Picture {
    fn of(window: Root) -> Self {
        let scratch = tempfile::tempdir().expect("a capture directory");
        let path = scratch.path().join("window.png");
        assert!(window.grab_png(&path), "the window renders");
        let file = std::fs::File::open(&path).expect("a capture");
        let mut reader = png::Decoder::new(std::io::BufReader::new(file))
            .read_info()
            .expect("a PNG");
        let mut pixels = vec![0; reader.output_buffer_size().expect("PNG dimensions")];
        let info = reader.next_frame(&mut pixels).expect("capture pixels");
        let width: f64 = window
            .text_of("preferences", "width")
            .and_then(|width| width.parse().ok())
            .expect("the width of the window");
        Self {
            stride: info.line_size,
            samples: info.color_type.samples(),
            scale: f64::from(info.width) / width,
            pixels,
        }
    }
}

/// The Layouts page of the runtime. The accent and the scheme of the system return with it.
struct CycleRows {
    window: Root,
    rows: Vec<String>,
    picture: Picture,
}

impl CycleRows {
    fn open() -> Self {
        let window = open_on(SectionId::Layouts);
        let cycle = UiModel::for_locale("en").preferences.layouts.active_cycle;
        Self {
            window,
            rows: cycle
                .iter()
                .map(|layout| format!("layout-card-{}", layout.key()))
                .collect(),
            picture: Picture::of(window),
        }
    }

    fn rect(&self, row: usize) -> [f64; 4] {
        self.window
            .item_rect(&self.rows[row])
            .unwrap_or_else(|| panic!("{} is on the page", self.rows[row]))
    }

    /// Waits until row `row` has the keyboard and keeps the picture of the window then.
    fn paint(&mut self, row: usize, by: &str) {
        let focused = || {
            self.window
                .text_of(&self.rows[row], "activeFocus")
                .as_deref()
                == Some("true")
        };
        assert!(support::until(focused), "{by} gives row {row} the keyboard");
        support::settle();
        self.picture = Picture::of(self.window);
    }
}

impl Drop for CycleRows {
    fn drop(&mut self) {
        notify_accent(None);
        notify_scheme(SchemeChoice::System);
    }
}

impl RowRing for CycleRows {
    fn show(&mut self, dark: bool) {
        notify_scheme(if dark {
            SchemeChoice::Dark
        } else {
            SchemeChoice::Light
        });
        let follows = || {
            self.window.text_of("preferences", "dark").as_deref()
                == Some(if dark { "true" } else { "false" })
        };
        assert!(
            support::until(follows),
            "the window follows the scheme, dark {dark}"
        );
        support::settle();
    }

    fn rows(&self) -> usize {
        self.rows.len()
    }

    fn click(&mut self, row: usize) {
        self.window.scroll_to_item(&self.rows[row]);
        support::settle();
        assert!(
            self.window.click_item(&self.rows[row]),
            "the pointer reaches row {row}"
        );
        self.paint(row, "a click");
    }

    fn key(&mut self, row: usize) {
        let (from, key, modifiers) = if row == 0 {
            (1, KEY_BACKTAB, SHIFT)
        } else {
            (row - 1, KEY_TAB, 0)
        };
        assert!(self.window.emit(&self.rows[from], "forceActiveFocus"));
        support::settle();
        self.window.press_key("", key, modifiers, "");
        self.paint(row, "Tab");
    }

    fn size(&self, row: usize) -> (f64, f64) {
        let [_, _, width, height] = self.rect(row);
        (width, height)
    }

    fn pixel(&self, row: usize, x: f64, y: f64) -> [u8; 3] {
        let [left, top, ..] = self.rect(row);
        let at = |origin: f64, inside: f64| ((origin + inside) * self.picture.scale) as usize;
        let start = at(top, y) * self.picture.stride + at(left, x) * self.picture.samples;
        self.picture.pixels[start..start + 3]
            .try_into()
            .expect("three channels")
    }
}

crate::support::qt_tests! {
    /// Red when a side of the ring is cut or in another colour than the core gives the accent, and
    /// when a click draws a ring.
    fn the_ring_of_a_cycle_row_is_whole_and_belongs_to_the_keyboard() {
        assert_row_ring_conforms(&mut CycleRows::open());
    }
}
