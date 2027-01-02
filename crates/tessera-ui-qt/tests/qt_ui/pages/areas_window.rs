// SPDX-License-Identifier: GPL-3.0-or-later
//! The Areas page in the Preferences window, where `PanelLayout.qml` places its parts: two
//! monitors and a list longer than the view, in the wide and in the compact form. The other tests
//! of the page load `AreasPanel.qml` alone, where the QML containers place the parts.

use crate::support;
use crate::support::fixtures::{OpenWindow, PANEL, Probe, wait_until_still};
use tessera_ui::SectionId;
use tessera_ui::preferences::OpenWindows;
use tessera_ui_test_support::conformance::SWEPT_WIDTHS;

use super::areas_common::{model, placed, select};

/// How many windows the list holds.
const LISTED: u64 = 40;

/// The page at `width` with two monitors; every third window has a title longer than a line.
fn long_page(width: u32) -> OpenWindow {
    let mut model = model();
    model.monitor_move_targets = vec![(7, "Left".into()), (9, "Right".into())];
    model.monitor_sizes.insert(7, (2560, 1440));
    model.monitor_sizes.insert(9, (1920, 1080));
    let windows = (1..=LISTED)
        .map(|id| {
            let title = if id % 3 == 0 {
                "A title of a document that is much too long to stand on one line of this list"
            } else {
                "Docs"
            };
            let mut row = placed("Firefox", Some(title), id, 0, false);
            row.placement.as_mut().expect("the window is placed").output = Some(7);
            row
        })
        .collect();
    let window = OpenWindow::builder()
        .locale("en")
        .model(model)
        .windows(OpenWindows::Listed(windows))
        .open();
    assert!(
        window
            .root
            .set_text("preferences", "fixedWidth", &width.to_string())
    );
    window.show(SectionId::Session);
    support::settle();
    window
}

/// The top and the bottom of `name` in the window.
fn span(window: &OpenWindow, name: &str) -> (f64, f64) {
    let [_, top, _, height] = window
        .root
        .item_rect(name)
        .unwrap_or_else(|| panic!("{name} is in the window"));
    (top, top + height)
}

/// Every one of `names` that starts above the end of the one before it.
fn covered(window: &OpenWindow, names: &[String]) -> Vec<String> {
    names
        .windows(2)
        .filter_map(|pair| {
            let (above, below) = (span(window, &pair[0]), span(window, &pair[1]));
            (below.0 < above.1 - 1.0).then(|| {
                format!(
                    "{} starts at {}, {} ends at {}",
                    pair[1], below.0, pair[0], above.1
                )
            })
        })
        .collect()
}

crate::support::qt_tests! {
    fn no_part_of_the_page_covers_the_next_one_in_the_preferences_window() {
        let mut wrong = Vec::new();
        for width in SWEPT_WIDTHS {
            let window = long_page(width);
            select(window.root, 1);
            wait_until_still(window.root);
            let parts = [
                "areas-monitor-map", "areas-monitor-band", "areas-board", "areas-list-head",
                "areas-list", "areas-selection-slot", "areas-on-move",
            ].map(str::to_owned);
            let rows: Vec<_> = (1..=LISTED).map(|id| format!("areas-row-bg-{id}")).collect();
            let mut found = covered(&window, &parts);
            found.extend(covered(&window, &rows));
            for id in 1..=LISTED {
                let row = span(&window, &format!("areas-row-bg-{id}"));
                for part in ["areas-window-title", "areas-move", "areas-rule"] {
                    let (top, bottom) = span(&window, &format!("{part}-{id}"));
                    if top < row.0 - 1.0 || bottom > row.1 + 1.0 {
                        found.push(format!("{part}-{id} at {top}..{bottom} leaves its row at {row:?}"));
                    }
                }
            }
            let (last, list) = (span(&window, &format!("areas-row-bg-{LISTED}")), span(&window, "areas-list"));
            if last.1 > list.1 + 1.0 {
                found.push(format!("the last row ends at {}, its card at {}", last.1, list.1));
            }
            wrong.extend(found.into_iter().map(|line| format!("at {width}: {line}")));
        }
        assert!(wrong.is_empty(), "{} parts are covered:\n{}", wrong.len(), wrong.join("\n"));
    }

    fn the_selection_bar_stays_at_the_foot_of_the_view_in_the_preferences_window() {
        let mut wrong = Vec::new();
        for width in SWEPT_WIDTHS {
            let window = long_page(width);
            let root = window.root;
            select(root, 1);
            select(root, 2);
            wait_until_still(root);
            let foot = span(&window, PANEL).1 - root.number("areas-selection-bar", "footGap");
            for scrolled in [0, 300, 1000] {
                assert!(root.set_text("areas-view", "contentY", &scrolled.to_string()));
                support::settle();
                let bottom = span(&window, "areas-selection-bar").1;
                if (bottom - foot).abs() > 1.0 {
                    wrong.push(format!("at {width}, scrolled by {scrolled}: the bar ends at {bottom}, not {foot}"));
                }
            }
            // At the end of the page the bar stands in the room the page keeps for it.
            let end = root.number("areas-view", "contentHeight") - root.number("areas-view", "height");
            assert!(end > 1000.0, "the list must be longer than the view");
            assert!(root.set_text("areas-view", "contentY", &end.to_string()));
            support::settle();
            let (bar, slot) = (
                root.item_rect("areas-selection-bar").expect("the bar"),
                root.item_rect("areas-selection-slot").expect("its room"),
            );
            if bar.iter().zip(slot).any(|(bar, slot)| (bar - slot).abs() > 1.0) {
                wrong.push(format!("at {width}: the bar is at {bar:?}, its room at {slot:?}"));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
