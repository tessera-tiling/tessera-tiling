// SPDX-License-Identifier: GPL-3.0-or-later
//! The loop of a picture follows whether its window can be seen, not whether it has the focus.

use crate::support;
use crate::support::fixtures::{OpenWindow, Probe, QmlProbe};

/// A layout picture that plays its loop.
const PICTURE: &str = "layout-detail-preview";

/// The picture reaches the asked state and keeps it over many frames of its loop.
#[track_caller]
fn assert_plays(open: &OpenWindow, plays: bool, when: &str) {
    let ready = || open.text(PICTURE, "ready") == "true";
    let armed = || open.text(PICTURE, "wakePending") == "true";
    assert!(
        support::until(|| ready() && armed() == plays),
        "{when}: a timer is armed: {}",
        armed()
    );
    if !plays {
        for _ in 0..8 {
            support::settle();
            assert!(ready() && !armed(), "{when}: the picture stands still");
        }
        return;
    }
    let side = |name| open.number(PICTURE, name).round() as u32;
    let frame = || open.root.item_rgba(PICTURE, side("width"), side("height"));
    let first = frame().expect("the picture paints");
    assert!(
        support::until(|| frame().is_some_and(|next| next != first)),
        "{when}: the loop goes on"
    );
}

crate::support::qt_tests! {
    fn a_minimized_window_holds_its_picture_still_until_it_is_restored() {
        let open = OpenWindow::open();
        open.show(tessera_ui::SectionId::Layouts);
        assert!(open.root.set_text(PICTURE, "reducedMotion", "false"));
        assert_plays(&open, true, "open");
        assert!(open.root.invoke("showMinimized"));
        assert_plays(&open, false, "minimized");
        assert!(open.root.invoke("showNormal"));
        assert_plays(&open, true, "restored");
    }

    fn a_visible_window_without_the_focus_keeps_its_picture_playing() {
        let open = OpenWindow::open();
        open.show(tessera_ui::SectionId::Layouts);
        assert!(open.root.set_text(PICTURE, "reducedMotion", "false"));
        let probe = QmlProbe::write_file(
            "OtherWindow.qml",
            "import QtQuick\nWindow {\n width: 40\n height: 40\n visible: true\n}\n",
        );
        let other = support::load(&probe.url).expect("the other window loads");
        assert!(
            support::until(|| other.is_active() == Some(true) && open.root.is_active() == Some(false)),
            "the other window takes the focus"
        );
        assert_plays(&open, true, "visible without the focus");
    }
}
