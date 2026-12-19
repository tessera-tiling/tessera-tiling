// SPDX-License-Identifier: GPL-3.0-or-later
//! A toast, a sheet and a question draw the outline, the radius and the fill the token tables
//! name, in the light and the dark scheme.

use crate::support::fixtures::{OpenWindow, PinnedScheme, Probe, QmlProbe};

fn check(dark: bool) {
    let _theme = PinnedScheme::new(dark);
    let source = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/qml/SurfaceTokens.qml"
    ))
    .replace(
        "property bool dark: false",
        &format!("property bool dark: {dark}"),
    );
    let probe = QmlProbe::write_file("SurfaceTokens.qml", &source);
    let open = OpenWindow::builder().locale("en").open_at(&probe.url);
    assert!(
        crate::support::until(|| open.text("report", "done") == "true"),
        "the probe settles"
    );
    for property in [
        "sheetOutline",
        "sheetRadius",
        "sheetFill",
        "promptOutline",
        "promptRadius",
        "promptFill",
    ] {
        assert_eq!(
            open.text("report", property),
            "true",
            "{property}, dark = {dark}: {}",
            open.text("report", "sheetOutlineSeen")
        );
    }
}

crate::support::qt_tests! {
    fn surfaces_draw_the_token_outline_radius_and_fill_in_the_light_scheme() {
        check(false);
    }

    fn surfaces_draw_the_token_outline_radius_and_fill_in_the_dark_scheme() {
        check(true);
    }
}
