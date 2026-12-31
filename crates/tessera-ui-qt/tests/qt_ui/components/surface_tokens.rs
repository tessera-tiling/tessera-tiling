// SPDX-License-Identifier: GPL-3.0-or-later
//! A toast, a sheet and a question draw the outline, the radius and the fill the token tables
//! name, in the light and the dark scheme.

use crate::support::colour::read_contrast;
use crate::support::fixtures::{AppliedScheme, OpenWindow, PinnedScheme, Probe, QmlProbe, painted};
use tessera_ui::wcag;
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

/// Secondary text takes the secondary ink of the theme, as the core makes it readable on the
/// window and on a selected row, and a muted icon is as strong; `ratio` is the least contrast.
fn check_secondary_ink(open: &OpenWindow, ratio: f64) {
    let read = |name: &str| {
        let color = open.text("report", name);
        tessera_ui::accent::parse_hex_rgb(&color)
            .unwrap_or_else(|| panic!("{name} is opaque: {color}"))
    };
    let [source, text, window, selected] = [
        "secondarySource",
        "secondaryText",
        "secondaryGround",
        "secondarySelected",
    ]
    .map(read);
    let asked = open.text("report", "secondaryAsked") == "true";
    let ink = read("secondaryInk");
    assert_eq!(
        ink,
        wcag::secondary_text_ink(source, text, window, &[window, selected], asked)
    );
    for ground in [window, selected] {
        let seen = wcag::contrast_ratio(ink.map(f64::from), ground.map(f64::from));
        assert!(seen >= ratio, "{ink:?} on {ground:?} is {seen:.2}:1");
    }
    let icon = open.number("report", "mutedIcon");
    assert!((icon - wcag::secondary_text_share(ink, text, window)).abs() < 1e-6);
}

crate::support::qt_tests! {
    /// A card of a list is painted in the role that the other cards take.
    fn cards_and_the_sidebar_have_surfaces_of_their_own() {
        for dark in [false, true] {
            let _scheme = AppliedScheme::new(dark);
            let (_probe, open) = open(dark);
            let read = |name: &str| open.text("report", name);
            let (window, card) = (read("windowSurface"), read("cardSurface"));
            assert_ne!(card, window, "card, dark = {dark}");
            assert_ne!(read("sidebarSurface"), window, "sidebar, dark = {dark}");
            assert_eq!(painted(&open, "plain-card"), card, "a card of a list, dark = {dark}");
        }
    }

    fn secondary_text_follows_the_native_ink_with_readable_contrast() {
        for dark in [false, true] {
            let _theme = PinnedScheme::new(dark);
            let (_probe, open) = open(dark);
            check_secondary_ink(&open, wcag::AA_NORMAL_TEXT_RATIO);
            let (black, white) = ((0, 0, 0), (255, 255, 255));
            let (face, ink) = if dark { (black, white) } else { (white, black) };
            publish(face, ink);
            check_secondary_ink(&open, 7.0);
        }
    }

    fn the_colour_table_takes_the_fills_of_a_notice_from_the_core() {
        use tessera_ui::toolkit::names::Color;
        let probe = QmlProbe::write_file(
            "NoticeFills.qml",
            "import QtQuick\nimport app.tesseratiling.tessera\n\
             Window {\n objectName: \"wrapper\"\n visible: true\n \
             property color toast: Translation.colorToastFill\n \
             property color error: Translation.colorToastErrorFill\n \
             property color osd: Translation.colorToastOsdFill\n}\n",
        );
        let root = shim::load_with(&probe.url, &[])
            .unwrap_or_else(|error| panic!("{} does not load: {error}", probe.url));
        for (name, role) in [
            ("toast", Color::ToastFill),
            ("error", Color::ToastErrorFill),
            ("osd", Color::ToastOsdFill),
        ] {
            assert_eq!(root.text("wrapper", name), tessera_ui::accent::to_hex(role.srgb(false)), "{name}");
        }
    }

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
