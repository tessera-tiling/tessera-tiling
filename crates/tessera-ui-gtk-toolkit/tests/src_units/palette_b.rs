// SPDX-License-Identifier: GPL-3.0-or-later
// moved from style/palette.rs: mod theme_role_tests {
use crate::support::test_helpers::{StyleProviderGuard, display_test};
use tessera_ui::toolkit::names::{
    Color, ColorScheme, ColorSpec, DefaultThemePalette, ThemePalette,
};
use tessera_ui_gtk_toolkit::preferences::style::GtkThemePalette;

const THEME: &str = "\
@define-color theme_bg_color #112233;
@define-color theme_fg_color #ffeedd;
@define-color theme_selected_bg_color #00aa55;
";

#[test]
fn hud_overlay_roles_are_not_theme_colours() {
    assert_eq!(
        GtkThemePalette::native_css(ColorSpec::role(Color::Overlay).alpha(90)),
        None
    );
    assert_eq!(
        GtkThemePalette::native_css(ColorSpec::role(Color::OnOverlay)),
        None
    );
    assert_eq!(
        GtkThemePalette::native_css(ColorSpec::role(Color::Accent).alpha(20)).as_deref(),
        Some("alpha(@theme_selected_bg_color, 0.20)")
    );
    // A mix needs two roles: it is resolved as a value, never written as one name.
    assert_eq!(
        GtkThemePalette::native_css(ColorSpec::role(Color::Text).mixed(Color::Accent, 40)),
        None
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_widget_context_resolves_the_live_theme_and_falls_back_per_role() {
    display_test(
        "a_widget_context_resolves_the_live_theme_and_falls_back_per_role",
        || {
            let _theme = StyleProviderGuard::install_with_theme("", Some(THEME));

            let accent = GtkThemePalette::resolve_live(
                ColorSpec::role(Color::Accent).alpha(90),
                ColorScheme::Dark,
            );
            assert_eq!(
                [accent.red, accent.green, accent.blue, accent.alpha_percent],
                [0x00, 0xaa, 0x55, 90]
            );

            // A role the theme does not name keeps the core's value.
            let unnamed = GtkThemePalette::resolve_live(
                ColorSpec::role(Color::SecondaryText),
                ColorScheme::Dark,
            );
            let core = DefaultThemePalette.color(Color::SecondaryText, ColorScheme::Dark);
            assert_eq!(
                [unnamed.red, unnamed.green, unnamed.blue],
                [core.red, core.green, core.blue]
            );
        },
    );
}
#[test]
fn resolved_roles_meet_wcag_in_light_dark_and_high_contrast() {
    use tessera_ui::wcag::role_contrast;

    let palette = GtkThemePalette;
    // No display harness: without GTK initialized the palette falls back to
    // the core table, so this pins the fallback; a live theme is acceptance 5.2.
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
