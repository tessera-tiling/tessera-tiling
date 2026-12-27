// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::Design;

#[test]
fn desktop_scheme_keeps_portal_then_dark_name_then_background() {
    assert_eq!(
        desktop_color_scheme(
            Some(ColorScheme::Light),
            || panic!("theme read"),
            || panic!("background read")
        ),
        ColorScheme::Light
    );
    assert_eq!(
        desktop_color_scheme(
            None,
            || "adw-gtk3-dark".to_owned(),
            || panic!("background read")
        ),
        ColorScheme::Dark
    );
    assert_eq!(
        desktop_color_scheme(None, || "Adwaita".to_owned(), || Some([0.0; 3])),
        ColorScheme::Dark
    );
    assert_eq!(
        adwaita_system_scheme(Some(ColorScheme::Light), || panic!("theme read")),
        SchemeChoice::System
    );
    assert_eq!(
        adwaita_system_scheme(None, || ColorScheme::Dark),
        SchemeChoice::Dark
    );
    assert_eq!(
        adwaita_system_scheme(None, || ColorScheme::Light),
        SchemeChoice::System
    );
    assert_eq!(
        composite_theme_background([0.0, 0.0, 0.0, 0.5], None),
        [0.5; 3]
    );
}

#[test]
fn palette_luma_and_panel_lightness_keep_their_distinct_half_thresholds() {
    assert!(palette_dark([0.5; 3]));
    assert!(!palette_dark([0.51; 3]));
    assert!(!panel_dark(false, 0.5));
    assert!(panel_dark(false, 0.49));
    assert!(panel_dark(true, 0.51));
    assert!(keeps_native_palette(SchemeChoice::Light, true, true));
    assert!(keeps_native_palette(SchemeChoice::System, true, false));
    assert!(!keeps_native_palette(SchemeChoice::Dark, false, false));
}

#[test]
fn the_design_follows_the_session_desktop() {
    assert_eq!(gtk_preview_design("XFCE"), Design::Xfce);
    assert_eq!(gtk_preview_design("X-Cinnamon:xfce"), Design::Xfce);
    assert_eq!(gtk_preview_design("ubuntu:GNOME"), Design::Gnome);
    assert_eq!(gtk_preview_design(""), Design::Gnome);
}

#[test]
fn theme_background_alpha_is_composited_over_window_background() {
    assert_eq!(
        composite_theme_background([0.0, 0.0, 0.0, 0.5], Some([1.0, 1.0, 1.0])),
        [0.5, 0.5, 0.5]
    );
}
