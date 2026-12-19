// SPDX-License-Identifier: GPL-3.0-or-later
//! The Accessibility permission (macOS TCC): the host's own `AXIsProcessTrusted*` calls behind
//! the UI-owned [`PermissionProbe`]. It decides nothing about when to ask or what the page shows.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use tessera_ui::preferences::pages::permission::PermissionProbe;

/// `AXIsProcessTrusted`: whether the user granted the Accessibility permission.
#[cfg(target_os = "macos")]
pub fn accessibility_trusted() -> bool {
    // SAFETY: `AXIsProcessTrusted` takes no argument and only reads the process's TCC grant.
    unsafe { objc2_application_services::AXIsProcessTrusted() }
}

/// Off macOS there is no grant to withhold.
#[cfg(not(target_os = "macos"))]
pub fn accessibility_trusted() -> bool {
    true
}

/// `AXIsProcessTrusted*`: the only OS call behind the permission model.
pub struct SystemProbe;

impl PermissionProbe for SystemProbe {
    fn is_trusted(&self) -> bool {
        accessibility_trusted()
    }

    #[cfg(target_os = "macos")]
    fn is_trusted_prompting(&self) -> bool {
        use objc2_application_services::{
            AXIsProcessTrustedWithOptions, kAXTrustedCheckOptionPrompt,
        };
        use objc2_core_foundation::{CFBoolean, CFDictionary, CFString};
        // SAFETY: reading the `kAXTrustedCheckOptionPrompt` constant, which is initialised
        // for the process lifetime.
        let options = CFDictionary::<CFString, CFBoolean>::from_slices(
            &[unsafe { kAXTrustedCheckOptionPrompt }],
            &[CFBoolean::new(true)],
        );
        // SAFETY: the dictionary maps a CFString key to a CFBoolean, as the API expects.
        unsafe { AXIsProcessTrustedWithOptions(Some(options.as_opaque())) }
    }

    #[cfg(not(target_os = "macos"))]
    fn is_trusted_prompting(&self) -> bool {
        true
    }
}
