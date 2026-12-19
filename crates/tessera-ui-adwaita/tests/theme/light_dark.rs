// SPDX-License-Identifier: GPL-3.0-or-later
//! Light and dark XFCE themes under libadwaita, without the XDG portal.
//!
//! XFCE publishes no portal `color-scheme` outside its Appearance dialog, so
//! the provider resolves the scheme from the GTK theme before `adw_init` and
//! forces it on the `AdwStyleManager`. A fixed source with no portal
//! preference stands for that session; the scheme is checked on the style
//! manager and on the open preferences window (virtual X11/Xvfb), and, in the
//! ignored screen test, on the pixels the X server shows of that window.

use crate::support;
use crate::support::open_preferences;

use std::ops::RangeInclusive;
use std::path::Path;
use std::process::Command;

use gtk4::prelude::*;
use tessera_ui_adwaita::platform::color_scheme::ColorScheme;
use tessera_ui_adwaita::platform::loader::Adw;

use crate::support::session::{apply_and_check, style_session};
use crate::support::wait_until;

/// The preferences window stays open and the window/display style manager
/// reports the expected dark/light state.
fn assert_window_scheme(window: &gtk4::ApplicationWindow, theme: &str, dark: bool, adw: &Adw) {
    let manager = adw.style_manager().expect("a style manager");
    assert!(
        wait_until(|| manager.property::<bool>("dark") == dark),
        "{theme}: the style manager is {}",
        if dark { "dark" } else { "light" }
    );
    assert!(window.is_visible(), "{theme}: the window stays open");
}

/// An XFCE theme applies its own scheme without the portal: the light theme is light, the dark
/// theme is dark, and the window opens under it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_xfce_theme_applies_its_scheme_without_portal() {
    if !support::require_adwaita_display("an_xfce_theme_applies_its_scheme_without_portal") {
        return;
    }

    crate::support::synced(|| {
        for (theme, scheme) in [
            ("Greybird", ColorScheme::Light),
            ("Greybird-dark", ColorScheme::Dark),
        ] {
            let (adw, look, app) = style_session("AdwTheme", "Scheme");
            apply_and_check(&adw, theme, scheme);
            let window = open_preferences(&app, look).open();
            assert_window_scheme(&window, theme, scheme == ColorScheme::Dark, &adw);
        }
    });
}

/// Switching the theme moves the style manager to the scheme of the new theme, every time:
/// the same theme twice gives the same scheme.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn switching_the_theme_updates_the_style_manager_deterministically() {
    if !support::require_adwaita_display(
        "switching_the_theme_updates_the_style_manager_deterministically",
    ) {
        return;
    }

    crate::support::synced(|| {
        let (adw, look, app) = style_session("AdwTheme", "Switch");
        apply_and_check(&adw, "Greybird", ColorScheme::Light);
        let window = open_preferences(&app, look).open();
        for (theme, scheme) in [
            ("Greybird-dark", ColorScheme::Dark),
            ("Greybird", ColorScheme::Light),
            ("Greybird-dark", ColorScheme::Dark),
            ("Greybird-dark", ColorScheme::Dark),
        ] {
            apply_and_check(&adw, theme, scheme);
            assert_window_scheme(&window, theme, scheme == ColorScheme::Dark, &adw);
        }
    });
}

/// The window on the screen: absolute origin and size, from `xwininfo`. The origin can be negative:
/// a window manager may place the client-side shadow past the screen edge.
fn screen_rect(window: &gtk4::ApplicationWindow) -> (i32, i32, i32, i32) {
    let id = support::x11_window_id(window.upcast_ref());
    let out = Command::new("xwininfo")
        .args(["-id", &id])
        .output()
        .expect("xwininfo runs");
    let text = String::from_utf8_lossy(&out.stdout);
    let field = |name: &str| -> i32 {
        text.lines()
            .find_map(|line| line.trim().strip_prefix(name))
            .and_then(|value| value.trim().parse().ok())
            .unwrap_or_else(|| panic!("xwininfo reports {name}: {text}"))
    };
    (
        field("Absolute upper-left X:"),
        field("Absolute upper-left Y:"),
        field("Width:"),
        field("Height:"),
    )
}

/// What `import` takes of `crop` (`WxH+X+Y`) on the root window: raw RGB on stdout for `rgb:-`, a
/// file for `png:FILE`.
fn import(crop: &str, target: &str) -> Vec<u8> {
    let out = Command::new("import")
        .args([
            "-window", "root", "-crop", crop, "+repage", "-depth", "8", target,
        ])
        .output()
        .expect("import (ImageMagick) runs");
    assert!(out.status.success(), "import failed: {out:?}");
    out.stdout
}

/// The mean grey, 0 black to 1 white, of the middle of the window as the X server shows it: clear
/// of the window edge and of any shadow around it.
fn screen_grey(window: &gtk4::ApplicationWindow) -> f64 {
    let (x, y, width, height) = screen_rect(window);
    let crop = format!(
        "{}x{}{:+}{:+}",
        width * 8 / 10,
        height * 8 / 10,
        x + width / 10,
        y + height / 10
    );
    let rgb = import(&crop, "rgb:-");
    let grey: f64 = rgb
        .as_chunks::<3>()
        .0
        .iter()
        .map(|pixel| {
            0.2126 * f64::from(pixel[0])
                + 0.7152 * f64::from(pixel[1])
                + 0.0722 * f64::from(pixel[2])
        })
        .sum();
    grey / (255.0 * (rgb.len() / 3) as f64)
}

/// Waits for the X server to show `window` with a mean grey within `bounds`, a frame after GTK
/// paints it, and returns that grey. Under `TESSERA_CAPTURE_DIR` it also keeps the whole window as
/// `adwaita-{what}.png`.
fn screen_shows(window: &gtk4::ApplicationWindow, what: &str, bounds: RangeInclusive<f64>) -> f64 {
    let mut grey = 0.0;
    assert!(
        wait_until(|| {
            grey = screen_grey(window);
            bounds.contains(&grey)
        }),
        "the screen shows a {what} window: its mean grey is {grey:.3}, outside {bounds:?}"
    );
    if let Some(dir) = std::env::var_os("TESSERA_CAPTURE_DIR") {
        std::fs::create_dir_all(&dir).expect("the capture directory is created");
        let (x, y, width, height) = screen_rect(window);
        let file = Path::new(&dir).join(format!("adwaita-{what}.png"));
        import(
            &format!("{width}x{height}{x:+}{y:+}"),
            &format!("png:{}", file.display()),
        );
    }
    grey
}

/// The pixels on the screen, not the style manager: a window is light under a light theme and dark
/// under a dark one. The bounds also rule out the bare root window (the X weave, mid grey) and a
/// window that never painted.
#[test]
#[ignore = "needs the all profile: Xvfb with xfwm4, ImageMagick (import) and libadwaita"]
fn the_screen_shows_the_window_light_then_dark_without_portal() {
    // The screen is read through the X11 root window: a Wayland session has none to read.
    const TEST: &str = "the_screen_shows_the_window_light_then_dark_without_portal";
    if !support::test_env::require_profile(TEST, &["x11-bare", "x11", "all"])
        || !support::libadwaita_or_unrun(TEST)
    {
        return;
    }

    crate::support::synced(|| {
        let (adw, look, app) = style_session("AdwTheme", "Screen");
        apply_and_check(&adw, "Greybird", ColorScheme::Light);
        let window = open_preferences(&app, look).open();
        screen_shows(&window, "light", 0.75..=1.0);
        apply_and_check(&adw, "Greybird-dark", ColorScheme::Dark);
        screen_shows(&window, "dark", 0.08..=0.35);
    });
}
