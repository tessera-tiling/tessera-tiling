// SPDX-License-Identifier: GPL-3.0-or-later
//! A toast, a sheet and a question draw the outline, the radius and the fill the token tables
//! name, in the light and the dark scheme.

use crate::support::colour::read_contrast;
use crate::support::fixtures::{OpenWindow, PinnedScheme, Probe, QmlProbe};
use tessera_ui_qt::platform::shim;

/// The probe window over the scheme pinned now, once it has settled.
fn open(dark: bool) -> (QmlProbe, OpenWindow) {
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
    (probe, open)
}

fn check(dark: bool) {
    let _theme = PinnedScheme::new(dark);
    let (_probe, open) = open(dark);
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

/// The window face and the ink of a colour scheme, published as the desktop publishes them.
fn publish(face: (u8, u8, u8), ink: (u8, u8, u8)) {
    shim::set_window_background(face);
    shim::set_window_text(ink);
    crate::support::settle();
}

/// An open window goes to a scheme of high contrast and back.
fn check_high_contrast(dark: bool) {
    const BLACK: (u8, u8, u8) = (0, 0, 0);
    const WHITE: (u8, u8, u8) = (255, 255, 255);
    let _theme = PinnedScheme::new(dark);
    let (_probe, open) = open(dark);
    let ordinary = (shim::window_background(), shim::window_text());
    let read = |property: &str| open.text("report", property);
    let looks = || [read("sheetBorder"), read("cardShare")];
    let before = looks();

    let (face, ink) = if dark { (BLACK, WHITE) } else { (WHITE, BLACK) };
    publish(face, ink);
    let ground = if dark { "#000000" } else { "#ffffff" };
    let contrast = |property: &str| read_contrast(&read(property), ground, [0.0; 3]);
    let (outline, frame) = (contrast("sheetBorder"), contrast("nativeFrame"));
    assert!(
        frame > 1.0,
        "the desktop frames its groups on {ground}: {frame:.2}"
    );
    assert!(
        outline >= frame,
        "a sheet has {outline:.2}:1 where the frame of the desktop has {frame:.2}:1, dark = {dark}"
    );
    let (card, share) = (
        open.number("report", "cardShare"),
        open.number("report", "frameShare"),
    );
    assert!(
        card >= share,
        "a card has {card} of the text, a frame {share}"
    );

    publish(ordinary.0, ordinary.1);
    assert_eq!(
        looks(),
        before,
        "the ordinary look comes back, dark = {dark}"
    );
}

crate::support::qt_tests! {
    fn outlines_are_as_strong_as_native_frames_in_a_light_high_contrast_scheme() {
        check_high_contrast(false);
    }

    fn outlines_are_as_strong_as_native_frames_in_a_dark_high_contrast_scheme() {
        check_high_contrast(true);
    }

    fn surfaces_draw_the_token_outline_radius_and_fill_in_the_light_scheme() {
        check(false);
    }

    fn surfaces_draw_the_token_outline_radius_and_fill_in_the_dark_scheme() {
        check(true);
    }
}
