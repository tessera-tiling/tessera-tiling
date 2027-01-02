// SPDX-License-Identifier: GPL-3.0-or-later
//! The setting rows of the Layouts page move to their groups in one step for the page's layout.

use crate::support;
use crate::support::fixtures::{OpenWindow, Probe, QmlProbe};

crate::support::qt_tests! {
    /// The layout reads the page when the rows start to move and after the last one, not once for
    /// each row: the pictures of the page wait for it.
    fn the_page_is_read_once_after_its_rows_moved() {
        let probe = QmlProbe::write_file(
            "LayoutsAttach.qml",
            include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/qml/LayoutsAttach.qml")),
        );
        let open = OpenWindow::builder().open_at(&probe.url);
        support::settle();
        assert!(open.root.invoke("fillRows"));
        assert!(
            support::until(|| open.number("layouts-rows", "count") > 2.0),
            "the page has no rows"
        );
        support::settle();

        assert!(open.root.invoke("attachRows"));
        let moved = open.number("wrapper", "moved");
        assert!(moved > 2.0, "only {moved} rows moved");
        assert_eq!(open.number("wrapper", "leftApart"), 0.0, "rows left in the holder");
        let reads = open.number("wrapper", "reads");
        assert_eq!(reads, 2.0, "the page was read {reads} times for {moved} rows");
    }
}
