// SPDX-License-Identifier: GPL-3.0-or-later
//! An idle Preferences page does no layout work: once its initial placement settles, draining the
//! Qt event loop runs neither `measure()` nor `place()` again until the window or content changes.

use crate::support;
use crate::support::fixtures::{OpenWindow, Probe, wait_until_still};
use tessera_ui::preferences::OpenWindows;
use tessera_ui::{Platform, SectionId};
use tessera_ui_test_support::conformance::{SessionState, swept_session};

fn assert_rests(open: &OpenWindow, label: &str) {
    assert!(open.root.emit("panel-layout", "beginTrace"));
    let measure_before = open.number("panel-layout", "measurePasses");
    let place_before = open.number("panel-layout", "placePasses");
    support::settle();
    let measure_after = open.number("panel-layout", "measurePasses");
    let place_after = open.number("panel-layout", "placePasses");
    let changes = open.text("panel-layout", "recordedChanges");
    assert!(
        measure_after == measure_before && place_after == place_before,
        "{label}: PanelLayout kept running while idle (measure {measure_before}->{measure_after}, place {place_before}->{place_after}):\n{changes}"
    );
}

crate::support::qt_tests! {
    fn an_idle_page_is_not_placed_again() {
        let open = OpenWindow::builder().locale("en").open();
        open.show(SectionId::Session);
        wait_until_still(open.root);
        assert_rests(&open, "empty Areas wide");

        let place_before_narrow = open.number("panel-layout", "placePasses");
        assert!(open.root.set_text("preferences", "fixedWidth", "430"));
        wait_until_still(open.root);
        let place_after_narrow = open.number("panel-layout", "placePasses");
        assert!(
            place_after_narrow > place_before_narrow,
            "narrowing the window should place the page again ({place_before_narrow}->{place_after_narrow})"
        );
        assert_rests(&open, "empty Areas narrow");

        let (model, windows) = swept_session(SessionState::Populated, Platform::Linux);
        let populated = OpenWindow::builder()
            .locale("en")
            .model(model)
            .windows(OpenWindows::Listed(windows))
            .open();
        populated.show(SectionId::Session);
        wait_until_still(populated.root);
        assert_rests(&populated, "populated Areas wide");
    }

}
