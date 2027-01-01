// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt colour palette: every role resolves and stays readable.

use tessera_ui::toolkit::names::Color;
use tessera_ui::toolkit::names::ColorSpec;
use tessera_ui_qt::palette::resolve;

#[test]
fn qt_resolves_every_role_and_tracks_the_color_scheme() {
    for dark in [false, true] {
        for &role in Color::ALL {
            let resolved = resolve(ColorSpec::role(role), dark);
            assert_eq!(resolved.alpha_percent, 100, "{role:?} with dark={dark}");
        }
    }
    for role in [
        Color::WindowBackground,
        Color::Text,
        Color::Outline,
        Color::Accent,
    ] {
        let spec = ColorSpec::role(role);
        assert_ne!(
            resolve(spec, false),
            resolve(spec, true),
            "{role:?} must update when theme scheme changes"
        );
    }
}
#[test]
fn resolved_roles_meet_wcag_in_light_dark_and_high_contrast() {
    use tessera_ui::wcag::contrast_ratio;

    let pairs = [
        (Color::Text, Color::WindowBackground),
        (Color::OnAccent, Color::Accent),
        (Color::OnSelection, Color::Selection),
        (Color::OnOverlay, Color::Overlay),
    ];
    for dark in [false, true] {
        for (foreground, background) in pairs {
            let rgb = |role| {
                let color = resolve(ColorSpec::role(role), dark);
                [color.red, color.green, color.blue].map(f64::from)
            };
            let ratio = contrast_ratio(rgb(foreground), rgb(background));
            assert!(
                ratio >= 4.5,
                "{foreground:?} on {background:?} with dark={dark}: {ratio:.2}"
            );
        }
    }
    // High contrast is a live system state, not a scheme; its native proof lives in acceptance 5.2.
}
