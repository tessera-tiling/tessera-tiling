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
mod tests;
