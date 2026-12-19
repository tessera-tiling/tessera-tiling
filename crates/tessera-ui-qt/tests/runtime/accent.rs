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
}
