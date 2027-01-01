// SPDX-License-Identifier: GPL-3.0-or-later
//! The dump of a page waits until its layout stands still.

use std::time::Duration;

use crate::support::fixtures::QmlProbe;
use crate::support::track;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui_qt::QtRuntime;
use tessera_ui_qt::platform::shim::{self, Root};
use tessera_ui_test_support::assert_eq;

/// Three rows at the top of the window. A timer runs `step` every `wait` milliseconds, `turns` times.
fn rows(wait: u32, turns: u32, step: &str) -> (QmlProbe, Root) {
    let probe = QmlProbe::write_file(
        "LateRows.qml",
        &format!(
            "import QtQuick\nimport QtQuick.Window\nWindow {{\n visible: true\n width: 200\n height: 200\n \
             property int turn: 0\n \
             Repeater {{ id: rows; model: 3; Rectangle {{ objectName: 'row-' + index; width: 100; height: 20 }} }}\n \
             Timer {{ interval: {wait}; repeat: true; running: turn < {turns}; onTriggered: {{ {step}; turn += 1 }} }}\n}}\n"
        ),
    );
    let root = track(shim::load_with(&probe.url, &[]).ok()).expect("the rows load");
    (probe, root)
}

/// The y of each row in `dump`.
fn tops(dump: &str) -> Vec<String> {
    dump.lines()
        .map(|line| line.split('\t').collect::<Vec<_>>())
        .filter(|cell| cell.len() > 4 && cell[2].starts_with("row-"))
        .map(|cell| cell[4].to_owned())
        .collect()
}

crate::support::qt_tests! {
    fn a_settled_tree_has_the_final_places_of_late_rows() {
        let Ok(_runtime) = QtRuntime::new("en", SchemeChoice::System) else {
            crate::support::skip_test("settled_tree", "Qt could not start offscreen");
            return;
        };
        let (_probe, root) = rows(600, 3, "rows.itemAt(turn).y = 40 * (turn + 1)");
        let early = root.tree_dump().expect("the window has a tree");
        assert_eq!(tops(&early), ["0", "0", "0"], "the rows wait at the top");
        let dump = root.settled_tree(Duration::from_secs(10)).expect("the rows come to rest");
        assert_eq!(tops(&dump), ["40", "80", "120"]);
    }

    fn a_page_that_never_rests_has_no_settled_tree() {
        let Ok(_runtime) = QtRuntime::new("en", SchemeChoice::System) else {
            crate::support::skip_test("settled_tree", "Qt could not start offscreen");
            return;
        };
        let (_probe, root) = rows(120, 1000, "rows.itemAt(0).y = turn + 1");
        assert_eq!(root.settled_tree(Duration::from_millis(600)), None);
    }

    fn a_color_that_changes_does_not_hold_the_tree_back() {
        let Ok(_runtime) = QtRuntime::new("en", SchemeChoice::System) else {
            crate::support::skip_test("settled_tree", "Qt could not start offscreen");
            return;
        };
        let (_probe, root) = rows(120, 1000, "rows.itemAt(0).color = turn % 2 ? 'red' : 'blue'");
        assert!(root.settled_tree(Duration::from_secs(2)).is_some());
    }
}
