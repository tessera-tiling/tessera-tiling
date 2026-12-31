// SPDX-License-Identifier: GPL-3.0-or-later
//! A real pointer click on the swatch of a colour row opens the colour dialog: the swatch is
//! found by its `objectName`, its window geometry is read through the test API and the click is an
//! X button press (`xdotool`), so the QML hit test and the button run as for a mouse.

use crate::support;
use crate::support::fixtures::{OpenWindow, Probe, QmlProbe};
use std::process::Command;

pub fn xdotool(args: &[&str]) {
    let status = Command::new("xdotool")
        .args(args)
        .status()
        .expect("xdotool runs");
    assert!(status.success(), "xdotool {args:?}: {status}");
}

crate::support::qt_tests! {
    /// Without the real click reaching the swatch (a covered, zero-size or inert swatch), the
    /// dialog stays closed.
    fn a_real_click_on_the_colour_swatch_opens_the_dialog() {
        let probe = QmlProbe::write_file(
            "ColorRowClick.qml",
            include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/qml/ColorRowClick.qml")),
        );
        let open = OpenWindow::builder().locale("en").open_at(&probe.url);
        support::settle();
        assert_eq!(open.text("wrapper", "dialogOpen"), "false");
        let [x, y, width, height] = open.root.item_rect("color-swatch").expect("the swatch is in the window");
        assert!(width > 0.0 && height > 0.0, "the swatch has a size: {width}x{height}");
        let id = open.root.window_id().to_string();
        xdotool(&["windowfocus", "--sync", &id]);
        xdotool(&[
            "mousemove",
            "--window",
            &id,
            &((x + width / 2.0) as i32).to_string(),
            &((y + height / 2.0) as i32).to_string(),
        ]);
        xdotool(&["click", "1"]);
        assert!(
            support::until(|| open.text("wrapper", "dialogOpen") == "true"),
            "the click at ({x}, {y}) {width}x{height} did not open the colour dialog"
        );
    }
}
