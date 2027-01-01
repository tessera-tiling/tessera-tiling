// SPDX-License-Identifier: GPL-3.0-or-later
//! The list of the layout cycle in a live window, read from the pixels it paints: the focus ring
//! of its rows and the one border around it.

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::SectionId;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_gtk_toolkit::preferences::GtkLook;
use tessera_ui_tables::gtk::DARK_CLASS;
use tessera_ui_test_support::assert_eq;
use tessera_ui_test_support::conformance::{RowRing, SWEPT_WIDTHS, assert_row_ring_conforms};

use super::super::{KeyboardInput, ancestors, click_widget, focus_is_inside, wait_until};
use super::pixels::Pixels;
use super::{OpenPreferences, descendants, pump_frames};

/// Puts the session of a look in the dark or the light scheme.
pub type PaintScheme = fn(bool);

/// Pixels read on each side of an edge. A shorter run of one colour is a line.
const REACH: i32 = 5;

/// What a page paints, with [`REACH`] pixels around it.
fn page_pixels(page: &gtk4::Widget) -> Pixels {
    let area = [
        -REACH,
        -REACH,
        page.width() + 2 * REACH,
        page.height() + 2 * REACH,
    ];
    Pixels::of(page, area, 1)
}

fn alike(pixels: &Pixels, one: (i32, i32), other: (i32, i32)) -> bool {
    let mut channels = pixels.at(one).into_iter().zip(pixels.at(other));
    channels.all(|(one, other)| one.abs_diff(other) <= 2)
}

/// Where the one line over `points`, `wide` pixels wide, starts.
fn line(pixels: &Pixels, points: &[(i32, i32)], wide: u32, side: &str) -> (i32, i32) {
    let lines: Vec<_> = points
        .chunk_by(|one, other| alike(pixels, *one, *other))
        .filter(|run| run.len() < REACH as usize - 1)
        .collect();
    let widths: Vec<_> = lines.iter().map(|line| line.len()).collect();
    assert_eq!(widths, [wide as usize], "the widths of the lines, {side}");
    lines[0][0]
}

/// The page Layouts of a look with two layouts in the cycle, the first one in use.
struct CycleList {
    open: OpenPreferences,
    page: gtk4::Widget,
    scheme: PaintScheme,
    pixels: Pixels,
}

impl CycleList {
    fn open(look: Rc<dyn GtkLook>, scheme: PaintScheme, width: i32) -> Self {
        gtk4::Settings::default()
            .expect("GTK settings")
            .set_gtk_enable_animations(false);
        let open = OpenPreferences::builder(look)
            .id("cycleList")
            .size(width, 900)
            .model(|model| {
                model.layouts.active_cycle = model
                    .layouts
                    .available()
                    .iter()
                    .take(2)
                    .map(|layout| layout.id)
                    .collect();
                model.selected_layout = model.layouts.active_cycle[0];
                model.active_tab = SectionId::Layouts;
            })
            .open();
        let page = open.page(SectionId::Layouts);
        pump_frames(&open.window, 3);
        let pixels = page_pixels(&page);
        Self {
            open,
            page,
            scheme,
            pixels,
        }
    }

    fn cycle(&self) -> Vec<gtk4::Widget> {
        descendants(&self.page)
            .into_iter()
            .filter(|row| row.is_mapped() && row.has_css_class("tessera-cycle-row"))
            .collect()
    }

    /// The left, top, right and bottom edge of `widget` in the page.
    fn edges(&self, widget: &gtk4::Widget) -> [i32; 4] {
        let bounds = widget.compute_bounds(&self.page).expect("it is laid out");
        [
            bounds.x(),
            bounds.y(),
            bounds.x() + bounds.width(),
            bounds.y() + bounds.height(),
        ]
        .map(|edge| edge.round() as i32)
    }

    fn paint(&mut self) {
        pump_frames(&self.open.window, 30);
        self.pixels = page_pixels(&self.page);
    }

    fn wait_for_focus(&self, row: usize, by: &str) {
        assert!(
            wait_until(|| focus_is_inside(&self.open.window, &self.cycle()[row])),
            "{by} gives row {row} the keyboard"
        );
    }
}

impl RowRing for CycleList {
    fn show(&mut self, dark: bool) {
        (self.scheme)(dark);
        assert!(
            wait_until(|| self.open.window.has_css_class(DARK_CLASS) == dark),
            "the window follows the scheme, dark {dark}"
        );
        self.paint();
    }

    fn rows(&self) -> usize {
        self.cycle().len()
    }

    fn click(&mut self, row: usize) {
        let widget = self.cycle().swap_remove(row);
        for viewport in ancestors(&widget).filter_map(|at| at.downcast::<gtk4::Viewport>().ok()) {
            viewport.scroll_to(&widget, None);
        }
        click_widget(&self.open.window, &widget);
        self.wait_for_focus(row, "a click");
        self.paint();
    }

    fn key(&mut self, row: usize) {
        let (from, key) = if row == 0 {
            (1, "Up")
        } else {
            (row - 1, "Down")
        };
        assert!(
            self.cycle()[from].grab_focus(),
            "row {from} takes the keyboard"
        );
        KeyboardInput::new(&self.open.window).press(key);
        self.wait_for_focus(row, key);
        self.paint();
    }

    fn size(&self, row: usize) -> (f64, f64) {
        let [left, top, right, bottom] = self.edges(&self.cycle()[row]);
        (f64::from(right - left), f64::from(bottom - top))
    }

    fn pixel(&self, row: usize, x: f64, y: f64) -> [u8; 3] {
        let [left, top, ..] = self.edges(&self.cycle()[row]);
        let [blue, green, red, _] = self
            .pixels
            .at((left + x.floor() as i32, top + y.floor() as i32));
        [red, green, blue]
    }
}

/// Checks the ring of the cycle rows of `look`. Needs an X11 display for the real click.
pub fn assert_cycle_row_ring(look: Rc<dyn GtkLook>, scheme: PaintScheme) {
    assert_row_ring_conforms(&mut CycleList::open(look, scheme, SWEPT_WIDTHS[1] as i32));
}

/// Checks that the cycle list of `look` has the one border of a card of its design: a line over
/// the middle of each side, and corners as round as the design says.
pub fn assert_one_cycle_border(look: Rc<dyn GtkLook>, scheme: PaintScheme) {
    let card = DrawnValues::for_design(look.design()).card;
    // Where a diagonal from the square corner meets the arc.
    let arc = f64::from(card.radius) * (1.0 - std::f64::consts::FRAC_1_SQRT_2);
    for width in SWEPT_WIDTHS {
        let mut shown = CycleList::open(Rc::clone(&look), scheme, width as i32);
        for dark in [false, true] {
            shown.show(dark);
            let at = format!("{width} px, dark {dark}");
            let rows = shown.cycle();
            let list = rows[0].parent().expect("the rows are in a list");
            let scroller = rows[0]
                .ancestor(gtk4::ScrolledWindow::static_type())
                .expect("the list scrolls");
            let [left, top, right, bottom] = shown.edges(&scroller);
            let inner = shown.edges(&list);
            assert!(inner[3] <= bottom, "{at}: the list ends in its room");
            let [_, second_top, _, second_bottom] = shown.edges(&rows[1]);
            let (across, down) = ((inner[0] + inner[2]) / 2, (second_top + second_bottom) / 2);
            let line_of = |side: &str, points: Vec<(i32, i32)>| {
                let side = format!("{side} side, {at}");
                line(&shown.pixels, &points, card.border_width, &side)
            };
            let from_left = (left - REACH..inner[0] + REACH).map(|x| (x, down));
            let from_top = (top - REACH..inner[1] + REACH).map(|y| (across, y));
            let from_right = (inner[2] - REACH..right + REACH).rev().map(|x| (x, down));
            let from_bottom = (inner[3] - REACH..bottom + REACH)
                .rev()
                .map(|y| (across, y));
            let (left, _) = line_of("left", from_left.collect());
            let (_, top) = line_of("top", from_top.collect());
            let (right, _) = line_of("right", from_right.collect());
            let (_, bottom) = line_of("bottom", from_bottom.collect());
            for (corner, inward) in [
                ((left, top), (1, 1)),
                ((right, top), (-1, 1)),
                ((right, bottom), (-1, -1)),
                ((left, bottom), (1, -1)),
            ] {
                let ground = (corner.0 - inward.0, corner.1 - inward.1);
                let bare = (0..=card.radius as i32)
                    .take_while(|step| {
                        let point = (corner.0 + step * inward.0, corner.1 + step * inward.1);
                        alike(&shown.pixels, ground, point)
                    })
                    .count();
                assert!(
                    (bare as f64 - arc).abs() <= 1.5,
                    "{at}: {bare} bare pixels in the corner {corner:?}, the arc is {arc:.1} away"
                );
            }
        }
    }
}
