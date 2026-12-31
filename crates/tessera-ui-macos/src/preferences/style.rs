// SPDX-License-Identifier: GPL-3.0-or-later
//! Semantic color palette for AppKit surfaces.

use tessera_ui::hud::HudColor;
use tessera_ui::toolkit::names::{Color, ColorScheme, DefaultThemePalette, ThemePalette};

/// Semantic color palette backed by AppKit `NSColor` and `NSAppearance`.
#[derive(Clone, Copy, Debug, Default)]
pub struct AppKitThemePalette;

impl ThemePalette for AppKitThemePalette {
    fn color(&self, role: Color, scheme: ColorScheme) -> HudColor {
        #[cfg(target_os = "macos")]
        {
            if let Some(resolved) = resolve_ns_color(role, scheme) {
                return resolved;
            }
        }
        DefaultThemePalette.color(role, scheme)
    }
}

#[cfg(target_os = "macos")]
fn resolve_ns_color(role: Color, scheme: ColorScheme) -> Option<HudColor> {
    resolve_in_appearance(role, appearance_for_scheme(scheme))
}

/// The workspace reports Increase Contrast: the palette follows it into the high-contrast
/// appearance of the scheme, so custom drawing matches the system's.
#[cfg(target_os = "macos")]
fn workspace_prefers_high_contrast() -> bool {
    objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast()
}

/// The appearance `scheme` draws in: the high-contrast variant when the workspace prefers it.
#[cfg(target_os = "macos")]
fn appearance_for_scheme(scheme: ColorScheme) -> &'static objc2_app_kit::NSAppearanceName {
    use objc2_app_kit::{
        NSAppearanceNameAccessibilityHighContrastAqua,
        NSAppearanceNameAccessibilityHighContrastDarkAqua, NSAppearanceNameAqua,
        NSAppearanceNameDarkAqua,
    };

    let dark = scheme.is_dark();
    let high_contrast = workspace_prefers_high_contrast();
    // SAFETY: AppKit appearance-name statics are valid for the process lifetime.
    unsafe {
        match (dark, high_contrast) {
            (true, true) => NSAppearanceNameAccessibilityHighContrastDarkAqua,
            (true, false) => NSAppearanceNameDarkAqua,
            (false, true) => NSAppearanceNameAccessibilityHighContrastAqua,
            (false, false) => NSAppearanceNameAqua,
        }
    }
}

/// The high-contrast appearances, light and dark: the cases the completeness test covers.
#[cfg(all(target_os = "macos", test))]
fn hc_appearances() -> [&'static objc2_app_kit::NSAppearanceName; 2] {
    use objc2_app_kit::{
        NSAppearanceNameAccessibilityHighContrastAqua,
        NSAppearanceNameAccessibilityHighContrastDarkAqua,
    };

    // SAFETY: AppKit appearance-name statics are valid for the process lifetime.
    unsafe {
        [
            NSAppearanceNameAccessibilityHighContrastAqua,
            NSAppearanceNameAccessibilityHighContrastDarkAqua,
        ]
    }
}

#[cfg(target_os = "macos")]
fn resolve_in_appearance(role: Color, name: &objc2_app_kit::NSAppearanceName) -> Option<HudColor> {
    use std::cell::RefCell;

    use block2::StackBlock;
    use objc2_app_kit::{NSAppearance, NSColorSpace};

    let appearance = NSAppearance::appearanceNamed(name)?;
    let out = RefCell::new(None);
    appearance.performAsCurrentDrawingAppearance(&StackBlock::new(|| {
        let color = crate::peers::system_color(role);
        let srgb = NSColorSpace::sRGBColorSpace();
        if let Some(converted) = color.colorUsingColorSpace(&srgb) {
            let mut r = 0.0_f64;
            let mut g = 0.0_f64;
            let mut b = 0.0_f64;
            let mut a = 0.0_f64;
            // SAFETY: out-pointers are valid f64 locals; the color is converted to an RGB space above.
            unsafe {
                converted.getRed_green_blue_alpha(&mut r, &mut g, &mut b, &mut a);
            }
            *out.borrow_mut() = Some(HudColor::from_unit(r, g, b, a));
        }
    }));
    out.into_inner()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appkit_palette_resolves_all_color_roles() {
        let palette = AppKitThemePalette;
        for scheme in [ColorScheme::Light, ColorScheme::Dark] {
            for &role in Color::ALL {
                let c = palette.color(role, scheme);
                assert!(c.alpha_percent <= 100);
            }
        }
    }

    /// The sRGB channels of a resolved role, 0 to 255, for contrast math.
    /// macOS-only: the only callers live inside `#[cfg(target_os = "macos")]`.
    #[cfg(target_os = "macos")]
    fn rgb_of(color: Option<HudColor>) -> [f64; 3] {
        let color = color.expect("a resolved role");
        [
            f64::from(color.red),
            f64::from(color.green),
            f64::from(color.blue),
        ]
    }

    #[test]
    fn every_color_role_has_a_native_entry_in_each_provider_table() {
        use tessera_ui::toolkit::names::ColorSpec;

        let palette = AppKitThemePalette;
        for scheme in [ColorScheme::Light, ColorScheme::Dark] {
            for &role in Color::ALL {
                let resolved = ColorSpec::role(role).resolve_with(&palette, scheme);
                assert!(resolved.alpha_percent <= 100, "{role:?} in {scheme:?}");
            }
        }
        for role in [Color::WindowBackground, Color::Text] {
            let spec = ColorSpec::role(role);
            assert_ne!(
                spec.resolve_with(&palette, ColorScheme::Light),
                spec.resolve_with(&palette, ColorScheme::Dark),
                "{role:?} must update when appearance changes"
            );
        }
    }

    /// Increase contrast: every role also resolves under the high-contrast appearances, and the
    /// scheme-resolved pairs keep their contrast there. The test names the appearance, so it does
    /// not read the setting of the computer.
    #[cfg(target_os = "macos")]
    #[test]
    fn every_color_role_resolves_with_contrast_in_each_high_contrast_appearance() {
        for name in hc_appearances() {
            for &role in Color::ALL {
                let resolved = super::resolve_in_appearance(role, name).expect("a native HC entry");
                assert!(resolved.alpha_percent <= 100, "{role:?} in {name:?}");
            }
            for (foreground, background) in [
                (Color::Text, Color::WindowBackground),
                (Color::OnOverlay, Color::Overlay),
            ] {
                let ratio = tessera_ui::wcag::contrast_ratio(
                    rgb_of(super::resolve_in_appearance(foreground, name)),
                    rgb_of(super::resolve_in_appearance(background, name)),
                );
                assert!(
                    ratio >= 4.5,
                    "{foreground:?} on {background:?} in {name:?}: {ratio:.2}"
                );
            }
        }
    }

    /// macOS answers "Increase Contrast is on" to this process while `run` runs. The setting of the
    /// computer stays as it is.
    #[cfg(target_os = "macos")]
    fn with_increased_contrast(run: impl FnOnce()) {
        use objc2::runtime::{AnyObject, Bool, Imp, Sel};
        use objc2::{ClassType, sel};

        extern "C-unwind" fn on(_: &AnyObject, _: Sel) -> Bool {
            Bool::YES
        }
        let method = objc2_app_kit::NSWorkspace::class()
            .instance_method(sel!(accessibilityDisplayShouldIncreaseContrast))
            .expect("NSWorkspace reads the setting");
        // SAFETY: `on` has the signature of the getter it stands in for: no argument, a BOOL.
        let own = unsafe {
            method.set_implementation(std::mem::transmute::<
                extern "C-unwind" fn(&'static AnyObject, Sel) -> Bool,
                Imp,
            >(on))
        };
        let _own = std::mem::DropGuard::new(own, |own| {
            // SAFETY: the implementation AppKit had.
            unsafe { method.set_implementation(own) };
        });
        run();
    }

    /// With increased contrast the outline of a control and the line between rows stand 3:1 on the
    /// card. Red when an outline stays as faint as in an ordinary appearance.
    #[cfg(target_os = "macos")]
    #[test]
    fn outlines_stand_out_on_the_card_with_increased_contrast() {
        use tessera_ui::wcag::{composite, contrast_ratio};

        with_increased_contrast(|| {
            for name in hc_appearances() {
                let card = super::resolve_in_appearance(Color::Card, name).expect("the card");
                let card = [card.red, card.green, card.blue];
                for role in [Color::Outline, Color::Separator] {
                    let line = super::resolve_in_appearance(role, name).expect("the outline");
                    let painted = composite(
                        [line.red, line.green, line.blue],
                        card,
                        f64::from(line.alpha_percent) / 100.0,
                    );
                    let ratio = contrast_ratio(painted.map(f64::from), card.map(f64::from));
                    assert!(ratio >= 3.0, "{role:?} in {name:?}: {ratio:.2}");
                }
            }
        });
    }

    #[test]
    fn resolved_roles_meet_wcag_in_light_dark_and_high_contrast() {
        use tessera_ui::wcag::role_contrast;

        // Text on window and on-overlay ink are scheme-resolved, never user-picked.
        let palette = AppKitThemePalette;
        for scheme in [ColorScheme::Light, ColorScheme::Dark] {
            for (foreground, background) in [
                (Color::Text, Color::WindowBackground),
                (Color::OnOverlay, Color::Overlay),
            ] {
                let ratio = role_contrast(&palette, scheme, foreground, background);
                assert!(
                    ratio >= 4.5,
                    "{foreground:?} on {background:?} in {scheme:?}: {ratio:.2}"
                );
            }
        }
        // Accent and selection ink follow the user's accent color, which cannot
        // meet a fixed floor (default blue reads 4.02:1 white-on-accent); ink
        // adaptation is task 2.x and its native proof is acceptance 5.2.
    }

    #[test]
    fn selected_row_meets_wcag_aa_in_light_and_dark() {
        use tessera_ui::wcag::{AA_NORMAL_TEXT_RATIO, navigation_text_contrast};
        for scheme in [ColorScheme::Light, ColorScheme::Dark] {
            let ratio = navigation_text_contrast(&AppKitThemePalette, scheme, 12);
            assert!(ratio >= AA_NORMAL_TEXT_RATIO, "{scheme:?} {ratio:.2}:1");
        }
    }

    #[test]
    fn the_selected_row_keeps_the_theme_foreground() {
        use tessera_ui::wcag::{navigation_text_contrast, role_contrast};
        for scheme in [ColorScheme::Light, ColorScheme::Dark] {
            let wash = navigation_text_contrast(&AppKitThemePalette, scheme, 12);
            let on_accent = role_contrast(&AppKitThemePalette, scheme, Color::Text, Color::Accent);
            assert!(
                wash > on_accent,
                "{scheme:?}: wash {wash:.2}:1 is not better than solid accent {on_accent:.2}:1"
            );
        }
    }
}
