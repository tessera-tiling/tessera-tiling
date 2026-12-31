// SPDX-License-Identifier: GPL-3.0-or-later
//! The rows of the contributed pages in the sidebar: the page on screen is the one selected row,
//! and its icon is drawn for the scale of the display.
//!
//! The sections are registered for the whole process and Qt reads its scale once, so each scale
//! runs in a child of its own.

use crate::support::fixtures::{OpenWindow, PinnedScheme, Probe};
use crate::support::{self, rerun};
use tessera_ui::SectionId;
use tessera_ui_test_support::conformance::assert_only_selected;
use tessera_ui_test_support::test_support::extension::navigation_fixture;

const SCALE: &str = "QT_SCALE_FACTOR";
const CHILD: &str = "TESSERA_QT_SELECTED_PAGE_CHILD";

/// Checks that `icon` paints the quarter disc of the fixture, whose centre is the corner of its
/// square, in one ink. An icon drawn for a smaller scale and enlarged has a soft edge.
fn assert_quarter_disc(open: &OpenWindow, icon: &str, scale: u32, at: &str) {
    let side = open.number(icon, "width").round() as u32 * scale;
    let pixels = support::wait_for(&format!("{icon} of {side} px"), || {
        open.root
            .item_rgba(icon, side, side)
            .filter(|pixels| pixels.iter().any(|channel| *channel != 0))
    });
    let pixels = pixels.as_chunks::<4>().0;
    let ink = pixels[0];
    assert_ne!(ink[3], 0, "{at}: the disc is painted to its centre");
    for (index, got) in pixels.iter().enumerate() {
        let (x, y) = (index as u32 % side, index as u32 / side);
        let edge = (f64::from(x) + 0.5).hypot(f64::from(y) + 0.5) - f64::from(side);
        if edge.abs() <= 1.0 {
            continue;
        }
        let wanted = if edge < 0.0 { ink } else { [0; 4] };
        assert!(
            got.iter()
                .zip(wanted)
                .all(|(got, wanted)| got.abs_diff(wanted) <= 6),
            "{at}, scale {scale}: pixel {x}, {y} is {got:?}, not {wanted:?}"
        );
    }
}

fn check(scale: u32) {
    let open = OpenWindow::builder()
        .locale("en")
        .sections(navigation_fixture::register())
        .edit(|model| {
            navigation_fixture::update(model, true);
        })
        .open();
    for dark in [false, true] {
        let _scheme = PinnedScheme::new(dark);
        for slug in ["pro", "agents"] {
            let section = SectionId::from_id(slug).expect("a page of the fixture");
            open.choose(section);
            let sections = open.app().sections();
            let selected = |row: usize| {
                open.root
                    .accessible_selected(&format!("section-{row}"))
                    .expect("a row of the sidebar")
            };
            assert_only_selected(
                section,
                sections
                    .iter()
                    .enumerate()
                    .map(|(row, id)| (*id, selected(row))),
            );
            let icon = format!("section-{}-icon", open.page_of(section));
            assert_quarter_disc(&open, &icon, scale, &format!("{slug}, dark {dark}"));
        }
    }
}

crate::support::qt_tests! {
    /// Red when no row, another row or two rows are selected, and when an icon of the pages
    /// Activate and AI Agents is missing, another picture or enlarged from a smaller scale.
    fn the_page_on_screen_is_the_one_selected_row_with_its_icon_at_both_scales() {
        if std::env::var_os(CHILD).is_some() {
            let scale = std::env::var(SCALE).expect("the scale of the child");
            return check(scale.parse().expect("a whole scale"));
        }
        let name = concat!(
            module_path!(),
            "::the_page_on_screen_is_the_one_selected_row_with_its_icon_at_both_scales"
        );
        for scale in ["1", "2"] {
            let envs = [
                (CHILD, "1".as_ref()),
                (SCALE, scale.as_ref()),
                // The style of KDE draws an icon through the loader of KDE.
                ("QT_QUICK_CONTROLS_STYLE", "org.kde.desktop".as_ref()),
            ];
            let status = rerun::rerun_with_env(&["--exact", name], &envs, &[]);
            assert!(status.success(), "the child at scale {scale} failed: {status}");
        }
    }
}
