// SPDX-License-Identifier: GPL-3.0-or-later
//! The rows of the contributed pages in the sidebar of a live window: the page on screen is the
//! one selected row, and its symbol is drawn for the scale of the display.

use std::process::Command;
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::SectionId;
use tessera_ui::toolkit::layout::TranslationTable as _;
use tessera_ui::toolkit::names::Measure;
use tessera_ui_gtk_toolkit::preferences::GtkLook;
use tessera_ui_tables::gtk::{DARK_CLASS, GnomeHig};
use tessera_ui_test_support::assert_eq;
use tessera_ui_test_support::conformance::assert_only_selected;
use tessera_ui_test_support::test_support::extension::{FAKE_ICON, navigation_fixture};

use super::super::{sidebar, sidebar_rows, wait_until};
use super::cycle_list::PaintScheme;
use super::pixels::Pixels;
use super::{OpenPreferences, pump_frames};
use crate::hud::child;

/// The scale a child process checks. GTK reads `GDK_SCALE` once, when it starts.
const SCALE: &str = "TESSERA_SELECTED_PAGE_SCALE";

/// Runs `test` of `module` again at the scales 1 and 2, or runs `check` in those processes.
/// `GDK_SCALE` counts on an X11 display only.
pub fn assert_selected_page_at_both_scales(module: &str, test: &str, check: impl FnOnce(i32)) {
    if let Ok(scale) = std::env::var(SCALE) {
        return check(scale.parse().expect("a whole scale"));
    }
    for scale in ["1", "2"] {
        let output = Command::new(std::env::current_exe().expect("test binary path"))
            .args(["--exact", "--include-ignored", "--nocapture"])
            .arg(child::exact_name(module, test))
            .env(SCALE, scale)
            .env("GDK_SCALE", scale)
            .output()
            .expect("the scaled child runs");
        child::assert_ran_one_test(&output, &format!("the child at scale {scale}"));
    }
}

/// Opens the pages Activate and AI Agents of the navigation fixture with `look` and checks the
/// sidebar for each, in both schemes, on a display at `scale`.
pub fn check_selected_pages(look: Rc<dyn GtkLook>, scheme: PaintScheme, scale: i32) {
    let pages = navigation_fixture::register();
    // The icon theme learns the directory of the icons registered before it.
    tessera_ui_gtk_toolkit::platform::ensure_icon_resources();
    let open = OpenPreferences::builder(look)
        .id("selectedPage")
        .size(1120, 780)
        .model(|model| {
            navigation_fixture::update(model, true);
        })
        .sections(pages)
        .open();
    assert_eq!(open.window.scale_factor(), scale, "the scale of the window");
    for dark in [false, true] {
        scheme(dark);
        assert!(
            wait_until(|| open.window.has_css_class(DARK_CLASS) == dark),
            "the window follows the scheme, dark {dark}"
        );
        for slug in ["pro", "agents"] {
            let section = SectionId::from_id(slug).expect("a page of the fixture");
            open.page(section);
            pump_frames(&open.window, 30);
            let rows = sidebar_rows(&sidebar(open.window.upcast_ref()));
            let row_of = |row: &gtk4::ListBoxRow| SectionId::from_id(row.widget_name().as_str());
            assert_only_selected(
                section,
                rows.iter()
                    .filter_map(|row| Some((row_of(row)?, row.is_selected()))),
            );
            let icon = rows
                .iter()
                .find(|row| row_of(row) == Some(section))
                .and_then(|row| row.child()?.first_child())
                .and_downcast::<gtk4::Image>()
                .expect("the row starts with its symbol");
            assert_eq!(icon.icon_name().as_deref(), Some(FAKE_ICON));
            assert_quarter_disc(&icon, scale, &format!("{slug}, dark {dark}"));
        }
    }
}

/// Checks that `icon` paints the quarter disc of the fixture, whose centre is the corner of its
/// square, in the colour of the text. A symbol drawn for a smaller scale and enlarged has a soft
/// edge, which this refuses.
fn assert_quarter_disc(icon: &gtk4::Image, scale: i32, at: &str) {
    let side = GnomeHig.metric(Measure::NavIconSize) as i32;
    let (left, top) = ((icon.width() - side) / 2, (icon.height() - side) / 2);
    let pixels = Pixels::of(icon.upcast_ref(), [left, top, side, side], scale);
    let ink = icon.color();
    let ink = [ink.blue(), ink.green(), ink.red(), 1.0]
        .map(|channel| (channel * ink.alpha() * 255.0).round() as u8);
    let radius = f64::from(side * scale);
    for y in 0..side * scale {
        for x in 0..side * scale {
            let edge = (f64::from(x) + 0.5).hypot(f64::from(y) + 0.5) - radius;
            if edge.abs() <= 1.0 {
                continue;
            }
            let wanted = if edge < 0.0 { ink } else { [0; 4] };
            let got = pixels.at((left * scale + x, top * scale + y));
            assert!(
                got.iter().zip(wanted).all(|(a, b)| a.abs_diff(b) <= 6),
                "{at}, scale {scale}: pixel {x}, {y} is {got:?}, not {wanted:?}"
            );
        }
    }
}
