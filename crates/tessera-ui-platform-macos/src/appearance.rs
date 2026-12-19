// SPDX-License-Identifier: GPL-3.0-or-later
//! Application-wide AppKit appearance for the user's theme choice.
//!
//! The core decides the choice; this module only reproduces it on `NSApplication`, which every
//! window without its own explicit appearance inherits. `System` clears the override so windows
//! follow the host appearance.

use std::sync::Once;

use objc2::MainThreadMarker;
use objc2_app_kit::{
    NSAppearance, NSAppearanceName, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication,
};
use tessera_ui::color_scheme::SchemeChoice;

/// The AppKit appearance name for `choice`; `None` follows the system appearance.
pub(crate) fn appearance_name(choice: SchemeChoice) -> Option<&'static NSAppearanceName> {
    match choice {
        SchemeChoice::System => None,
        // SAFETY: AppKit exports these constants for the process lifetime.
        SchemeChoice::Light => Some(unsafe { NSAppearanceNameAqua }),
        // SAFETY: AppKit exports these constants for the process lifetime.
        SchemeChoice::Dark => Some(unsafe { NSAppearanceNameDarkAqua }),
    }
}

/// Makes `choice` the application appearance and follows every later change the host forwards.
/// Call once on the main thread before the run loop starts.
pub fn install(choice: SchemeChoice) {
    static FOLLOWING: Once = Once::new();
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    apply(choice, mtm);
    FOLLOWING.call_once(|| {
        tessera_ui::plugin::connect_scheme_changed(|choice| {
            if let Some(mtm) = MainThreadMarker::new() {
                apply(choice, mtm);
            }
        });
    });
}

fn apply(choice: SchemeChoice, mtm: MainThreadMarker) {
    let appearance = appearance_name(choice).and_then(NSAppearance::appearanceNamed);
    NSApplication::sharedApplication(mtm).setAppearance(appearance.as_deref());
}

#[cfg(test)]
mod theme_tests {
    use super::appearance_name;
    use objc2_app_kit::{NSAppearanceNameAqua, NSAppearanceNameDarkAqua};
    use tessera_ui::color_scheme::SchemeChoice;

    #[test]
    fn theme_maps_light_and_dark_to_aqua_and_follow_system_to_nil() {
        // SAFETY: AppKit exports these constants for the process lifetime.
        let (aqua, dark) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
        assert!(appearance_name(SchemeChoice::System).is_none());
        assert!(std::ptr::eq(
            appearance_name(SchemeChoice::Light).expect("light maps to Aqua"),
            aqua
        ));
        assert!(std::ptr::eq(
            appearance_name(SchemeChoice::Dark).expect("dark maps to DarkAqua"),
            dark
        ));
    }
}
