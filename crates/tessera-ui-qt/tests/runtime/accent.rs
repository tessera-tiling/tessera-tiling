// SPDX-License-Identifier: GPL-3.0-or-later
//! The platform theme publishing another accent, seen through the application's own runtime: the
//! core follows the platform palette, resolves the accent in force again, and the window already
//! open is rebuilt with it, so its pictures paint that accent. (The accent published is
//! synthetic, non-teal and non-Breeze: no colour of the theme in force is named here, and following
//! it is accent-following evidence, not a palette constant.)

use super::reload::{open_on, open_on_mouse};
use crate::support;
use tessera_ui::SectionId;
use tessera_ui::accent::accent_in_force;
use tessera_ui::preferences::diagram::stroke_color;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_qt::platform::shim;

/// Whether `window` draws the dark scheme.
fn dark(window: shim::Root) -> bool {
    window.text_of("preferences", "dark").as_deref() == Some("true")
}

/// The accent in force the core resolved for the scheme `window` draws.
fn in_force(window: shim::Root) -> [u8; 3] {
    accent_in_force(dark(window)).expect("the runtime follows the platform accent")
}

crate::support::qt_tests! {
fn an_open_window_repaints_its_diagrams_in_the_accent_the_theme_publishes() {
    let theme = shim::native_highlight();
    // Synthetic non-teal, non-Breeze highlight (rust orange), never the theme's own.
    let synthetic = (0xc2, 0x41, 0x0f);
    assert_ne!(theme, synthetic, "the theme accent must differ");
    let window = open_on_mouse();
    let diagram = "settings-row-mouse.swaps-windows-diagram";
    let strokes = || {
        let drawn = DrawnValues::DEFAULT.with_accent_in_force();
        let stroke = stroke_color(&drawn, dark(window));
        let rgba = format!("rgba({},{},{},", stroke.0, stroke.1, stroke.2);
        support::until(|| {
            let Some(text) = window.text_of(diagram, "shapes") else { return false };
            let model: serde_json::Value = serde_json::from_str(&text).expect("the picture is JSON");
            let scheme = if dark(window) { "dark" } else { "light" };
            model[scheme].as_array().is_some_and(|ops| {
                ops.iter().any(|op| {
                    op["o"] == "stroke" && op["c"].as_str().is_some_and(|c| c.starts_with(&rgba))
                })
            })
        })
    };
    assert!(strokes(), "the diagram strokes the accent in force");
    let before = in_force(window);
    shim::set_highlight(synthetic);
    support::settle();
    let after = in_force(window);
    let followed = strokes();
    shim::set_highlight(theme);
    support::settle();
    assert_ne!(before, after, "the core did not follow the published accent");
    assert!(followed, "the open window did not follow the published accent");
    assert_eq!(in_force(window), before, "the core did not return to the theme's accent");
    assert!(strokes(), "the diagram did not return to the accent");
}

    /// The spacing preview of the Appearance page draws the accent in force, not a fixed colour:
    /// its gradient starts in that accent and the open window follows a new one the theme
    /// publishes.
    fn an_open_window_repaints_the_spacing_preview_in_the_accent_the_theme_publishes() {
        let theme = shim::native_highlight();
        let (red, green, blue) = theme;
        let rotated = (green, blue, red);
        assert_ne!(theme, rotated, "the theme accent is not grey");
        let window = open_on(SectionId::Spacing);
        let gradient = "appearance-spacing-gradient";
        // A QML colour text ends in the `rrggbb` of the colour whatever its alpha.
        let rgb = |property: &str| {
            let text = support::wait_for(property, || window.text_of(gradient, property));
            text[text.len() - 6..].to_owned()
        };
        let hex = |[r, g, b]: [u8; 3]| format!("{r:02x}{g:02x}{b:02x}");
        let start = rgb("startColor");
        assert_eq!(start, hex(in_force(window)), "the fill starts in the accent in force");
        let before = in_force(window);
        shim::set_highlight(rotated);
        support::settle();
        let after = in_force(window);
        let followed = rgb("startColor");
        shim::set_highlight(theme);
        support::settle();
        assert_ne!(before, after, "the core did not follow the published accent");
        assert_eq!(followed, hex(after), "the fill did not start in the accent in force");
    }

    /// The live change the theme publishes: a window open already re-reads the roles its QML
    /// draws from, with no rebuild.
    fn an_open_window_rereads_the_theme_roles_without_a_rebuild() {
        let window = open_on_mouse();
        let (face, ink) = (shim::window_background(), shim::window_text());
        // The window is dark when the background role it reads is dark (HSL lightness below
        // one half, as Kirigami reports it).
        let dark = |(r, g, b): (u8, u8, u8)| {
            u16::from(r.max(g).max(b)) + u16::from(r.min(g).min(b)) < 255
        };
        assert_ne!(dark(face), dark(ink), "the theme's ink contrasts with its face");
        assert_eq!(
            window.text_of("preferences", "dark"),
            Some(dark(face).to_string()),
            "the window reads the background the theme published"
        );
        // Swapping the two roles flips the scheme the window draws.
        shim::set_window_background(ink);
        shim::set_window_text(face);
        support::settle();
        assert_eq!(
            window.text_of("preferences", "dark"),
            Some(dark(ink).to_string()),
            "the window did not re-read the roles the theme published"
        );
        shim::set_window_background(face);
        shim::set_window_text(ink);
        support::settle();
        assert_eq!(
            window.text_of("preferences", "dark"),
            Some(dark(face).to_string()),
            "the window did not return to the theme's roles"
        );
    }

    fn a_held_number_slider_repaints_both_parts_without_the_button_fill() {
        use tessera_ui::accent::{AccentPaint, parse_hex_rgb};
        use tessera_ui::color_scheme::SchemeChoice;
        use tessera_ui::plugin::{notify_accent, notify_scheme};

        let _window = open_on_mouse();
        notify_scheme(SchemeChoice::Dark);
        let directory = tempfile::tempdir().expect("the slider probe directory");
        let file = directory.path().join("HeldNumber.qml");
        std::fs::write(&file, r#"
import QtQuick
import QtQuick.Controls as QQC2
import app.tesseratiling.tessera
QQC2.ApplicationWindow {
    id: window
    objectName: "slider-probe"
    width: 550; height: 120; visible: true
    readonly property bool dark: true
    readonly property color card: Ui.surfaceBackground
    Component.onCompleted: { Ui.host = window; Bus.attach(); }
    NumberRow { objectName: "probe-number"; width: parent.width; label: "Spacing"; from: 0; to: 10; value: 5 }
}"#).expect("the slider probe is written");
        let probe = shim::load(&format!("file://{}", file.display())).expect("the slider probe loaded");
        let slider = "probe-number-slider";
        let read = |property: &str| probe.text_of(slider, property).expect(property);
        let ratio = |part: &str| read(part).parse::<f64>().expect(part);
        let painted = || {
            let y = ratio("height") / 2.0;
            let track = probe.item_pixel(slider, ratio("background.x") + 6.0, y).expect("track pixel");
            let knob = probe.item_pixel(slider, ratio("handle.x") + ratio("handle.width") / 2.0, y).expect("handle pixel");
            [track, knob]
        };
        support::settle();
        assert!(probe.point_at(slider, true));
        assert_eq!(read("pressed"), "true");
        let ground = parse_hex_rgb(&probe.text_of("slider-probe", "card").expect("card face")).expect("card RGB");
        let mut previous = None;
        for pick in [[0x35, 0x84, 0xe4], [0xaf, 0xff, 0x00]] {
            notify_accent(Some(pick));
            support::settle();
            assert_eq!(read("pressed"), "true", "the new palette ended the drag");
            let paint = AccentPaint::new(pick, true, ground);
            let [r, g, b] = paint.mark();
            assert_ne!(previous, Some([r, g, b]));
            assert_eq!(painted(), [[255, r, g, b]; 2], "track and knob must both redraw");
            previous = Some([r, g, b]);
            if pick[0] == 0x35 {
                assert_ne!(paint.mark(), paint.action(true).0, "the blue must distinguish the mark from the action");
            }
        }
        notify_accent(None);
        probe.invoke("close");
    }
    fn system_and_free_accents_keep_the_appropriate_native_palette_roles() {
        use std::fs;
        use tessera_ui::accent::{AccentPaint, to_hex};
        use tessera_ui::color_scheme::SchemeChoice;
        use tessera_ui::plugin::{notify_accent, notify_scheme};

        let _window = open_on_mouse();
        let directory = tempfile::tempdir().expect("the palette probe directory");
        let qml = directory.path().join("PaletteProbe.qml");
        fs::write(&qml, r#"
import QtQuick
import QtQuick.Controls as QQC2
QQC2.ApplicationWindow {
    objectName: "sample"
    readonly property color selection: palette.active.highlight
    readonly property color selectionText: palette.active.highlightedText
    readonly property color buttonFace: palette.active.button
    readonly property color buttonInk: palette.active.buttonText
}"#).expect("the palette probe is written");
        let sample = shim::load(&format!("file://{}", qml.display())).expect("the palette probe loaded");
        let read = || ["selection", "selectionText", "buttonFace", "buttonInk"]
            .map(|role| sample.text_of("sample", role).expect(role));
        let free = [0xaf, 0xff, 0x00];
        for (scheme, dark) in [(SchemeChoice::Light, false), (SchemeChoice::Dark, true)] {
            notify_scheme(scheme);
            support::settle();
            shim::restore_native_accent();
            support::settle();
            let mut native = read();

            // This blue is distinct from its labelled action fill.
            let blue = [0x35, 0x84, 0xe4];
            shim::set_highlight((blue[0], blue[1], blue[2]));
            support::settle();
            native[0] = to_hex(blue);
            assert_eq!(read(), native, "{scheme:?}: changing the native accent");

            notify_accent(Some(free));
            support::settle();
            let (r, g, b) = shim::window_background();
            let (fill, ink) = AccentPaint::new(free, dark, [r, g, b]).action(true);
            assert_eq!(read(), [to_hex(fill), to_hex(ink), native[2].clone(), native[3].clone()], "{scheme:?}: free colour");

            notify_accent(None);
            support::settle();
            assert_eq!(read(), native, "{scheme:?}: return to system");
        }
    }
}
