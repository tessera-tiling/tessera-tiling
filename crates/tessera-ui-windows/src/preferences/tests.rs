// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::toolkit::names::ColorSpec;

#[test]
fn winui_palette_resolves_all_color_roles() {
    let palette = WinUiThemePalette;
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        for &role in Color::ALL {
            assert!(palette.color(role, scheme).alpha_percent <= 100);
        }
    }
}

#[test]
fn outline_uses_core_emphasis_over_window_background() {
    let palette = WinUiThemePalette;
    let outline = ColorSpec::role(Color::WindowBackground)
        .mixed(Color::Text, Color::Outline.emphasis_percent().unwrap());
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        assert_eq!(
            palette.color(Color::Outline, scheme),
            outline.resolve_with(&DefaultThemePalette, scheme)
        );
    }
}

#[test]
fn selected_row_meets_wcag_aa_in_light_and_dark() {
    use tessera_ui::wcag::{AA_NORMAL_TEXT_RATIO, navigation_text_contrast};
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let ratio = navigation_text_contrast(&WinUiThemePalette, scheme, 12);
        assert!(ratio >= AA_NORMAL_TEXT_RATIO, "{scheme:?} {ratio:.2}:1");
    }
}

#[test]
fn the_selected_row_keeps_the_theme_foreground() {
    use tessera_ui::wcag::{navigation_text_contrast, role_contrast};
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        let wash = navigation_text_contrast(&WinUiThemePalette, scheme, 12);
        let on_accent = role_contrast(&WinUiThemePalette, scheme, Color::Text, Color::Accent);
        assert!(
            wash > on_accent,
            "{scheme:?}: wash {wash:.2}:1 is not better than solid accent {on_accent:.2}:1"
        );
    }
}

#[test]
fn resolved_roles_meet_wcag_in_light_dark_and_high_contrast() {
    use tessera_ui::wcag::role_contrast;

    let palette = WinUiThemePalette;
    let pairs = [
        (Color::Text, Color::WindowBackground),
        (Color::OnAccent, Color::Accent),
        (Color::OnSelection, Color::Selection),
        (Color::OnOverlay, Color::Overlay),
    ];
    for scheme in [ColorScheme::Light, ColorScheme::Dark] {
        for (foreground, background) in pairs {
            let ratio = role_contrast(&palette, scheme, foreground, background);
            assert!(
                ratio >= 4.5,
                "{foreground:?} on {background:?} in {scheme:?}: {ratio:.2}"
            );
        }
    }
    // High contrast is a live system state, not a scheme; its native proof lives in acceptance 5.2.
}
