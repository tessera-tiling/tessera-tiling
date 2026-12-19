// SPDX-License-Identifier: GPL-3.0-or-later
//! What the binary checks of a plugin's header before it uses the factories behind it.

use std::ffi::{CStr, c_char};
use std::ptr;

use super::{ABI_VERSION, PluginHeader, RUSTC_VERSION, TESSERA_UI_VERSION, sanitize_report};
use crate::extension::{IconBundle, IconRegistryError};
use crate::provider::{UiProviderFactory, UiUnavailableReason};
use crate::redact::redact_paths;
use crate::{SectionDescriptor, SectionRegistryError};

use tessera_i18n::{
    UI_PLUGIN_ENTRY_INVALID_FACTORIES, UI_PLUGIN_ENTRY_NO_HEADER, UI_PLUGIN_ENTRY_UNALIGNED_HEADER,
};

/// A string of the header, as a pasted refusal may show it: it is the plugin's own text, so
/// any path in it is redacted like in the debug report.
fn text_of(pointer: *const c_char) -> Option<String> {
    if pointer.is_null() {
        return None;
    }
    // SAFETY: the contract of `check_header`: a non-null string pointer of a header is
    // NUL-terminated and stays valid for the call.
    let text = unsafe { CStr::from_ptr(pointer) }.to_string_lossy();
    Some(redact_paths(&sanitize_report(&text)))
}

fn abi_mismatch(found: u32, path: &str) -> UiUnavailableReason {
    UiUnavailableReason::PluginMismatch {
        path: path.to_owned(),
        expected: format!("abi {ABI_VERSION}"),
        found: format!("abi {found}"),
    }
}

/// Compares the C-stable fields of `header` with this build's.
///
/// `path` names the library in the refusal. The ABI version is compared first and the
/// compiler second, so a header of another layout is never read past what is stable.
///
/// # Errors
///
/// [`UiUnavailableReason::PluginMismatch`], naming what the plugin reports and what this
/// build needs.
///
/// # Safety
///
/// `header.rustc_version` and `header.tessera_ui_version` are null or point to NUL-terminated
/// strings valid for the call.
pub unsafe fn check_header(header: &PluginHeader, path: &str) -> Result<(), UiUnavailableReason> {
    let mismatch = |expected: String, found: String| UiUnavailableReason::PluginMismatch {
        path: path.to_owned(),
        expected,
        found,
    };
    if header.abi_version != ABI_VERSION {
        return Err(abi_mismatch(header.abi_version, path));
    }

    for (label, own, found) in [
        ("rustc", RUSTC_VERSION, text_of(header.rustc_version)),
        (
            "tessera-ui",
            TESSERA_UI_VERSION,
            text_of(header.tessera_ui_version),
        ),
    ] {
        if found.as_deref() != Some(own) {
            return Err(mismatch(
                format!("{label} {own}"),
                format!("{label} {}", found.as_deref().unwrap_or("(none)")),
            ));
        }
    }
    Ok(())
}

/// A plugin header the binary accepted: from here its factories are used without further
/// checks.
#[derive(Clone, Copy)]
pub struct ValidatedPlugin {
    header: &'static PluginHeader,
}

impl ValidatedPlugin {
    /// Validates the header `pointer` names (what [`ENTRY_SYMBOL`](super::ENTRY_SYMBOL) returned).
    ///
    /// # Errors
    ///
    /// [`UiUnavailableReason::PluginCannotLoad`] for a null pointer, otherwise what
    /// [`check_header`] refuses.
    ///
    /// # Safety
    ///
    /// `pointer` is null or points to a [`PluginHeader`] that stays valid for the life of the
    /// process, whose library is never unloaded, and at least the first three fields of which
    /// follow this ABI (a header of another [`ABI_VERSION`] is read only as far as those).
    pub unsafe fn validate(
        pointer: *const PluginHeader,
        path: &str,
    ) -> Result<Self, UiUnavailableReason> {
        if pointer.is_null() {
            return Err(UiUnavailableReason::PluginCannotLoad {
                path: path.to_owned(),
                error: UI_PLUGIN_ENTRY_NO_HEADER.to_owned(),
            });
        }
        if !(pointer as usize).is_multiple_of(std::mem::align_of::<PluginHeader>()) {
            return Err(UiUnavailableReason::PluginCannotLoad {
                path: path.to_owned(),
                error: UI_PLUGIN_ENTRY_UNALIGNED_HEADER.to_owned(),
            });
        }
        // SAFETY: by the contract above `pointer` is valid for reads of the leading `u32`.
        // Read through the raw pointer: a header of another ABI may be shorter than this
        // build's `PluginHeader`, so no reference to the whole struct exists yet.
        let abi_version = unsafe { ptr::addr_of!((*pointer).abi_version).read() };
        if abi_version != ABI_VERSION {
            return Err(abi_mismatch(abi_version, path));
        }
        // SAFETY: the version matches, so the header has this build's layout and, by the
        // contract above, is valid and immortal.
        let header = unsafe { &*pointer };
        // SAFETY: the same contract covers the two strings of the header.
        unsafe { check_header(header, path) }?;

        if header.factories_len > 0
            && (header.factories.is_null()
                || !(header.factories as usize)
                    .is_multiple_of(std::mem::align_of::<&'static dyn UiProviderFactory>()))
        {
            return Err(UiUnavailableReason::PluginCannotLoad {
                path: path.to_owned(),
                error: UI_PLUGIN_ENTRY_INVALID_FACTORIES.to_owned(),
            });
        }

        Ok(Self { header })
    }

    /// The factories the plugin carries.
    pub fn factories(&self) -> &'static [&'static dyn UiProviderFactory] {
        if self.header.factories_len == 0 {
            return &[];
        }
        // SAFETY: `validate` accepted the header, so it has this build's layout and its
        // `factories` and `factories_len` describe the plugin's leaked, immortal slice.
        unsafe { std::slice::from_raw_parts(self.header.factories, self.header.factories_len) }
    }

    /// Registers `descriptors` in the plugin's copy of the section registry, so its windows
    /// list the sections the binary registered.
    ///
    /// # Errors
    ///
    /// What the plugin's [`crate::register_sections`] refuses.
    pub fn register_sections(
        &self,
        descriptors: &'static [&'static SectionDescriptor],
    ) -> Result<(), SectionRegistryError> {
        (self.header.register_sections)(descriptors)
    }

    /// Registers `bundle` in the plugin's copy of the icon registry, so its windows load the
    /// icons the binary registered.
    ///
    /// # Errors
    ///
    /// What the plugin's [`crate::extension::register_icons`] refuses.
    pub fn register_icons(&self, bundle: IconBundle) -> Result<(), IconRegistryError> {
        (self.header.register_icons)(bundle)
    }

    /// Registers `bundles` in the plugin's copy of the catalog registry, so its localizers
    /// resolve the messages of the extensions the binary registered.
    ///
    /// # Errors
    ///
    /// What the plugin's `tessera_i18n::register_bundles` refuses.
    pub fn register_bundles(
        &self,
        bundles: Vec<tessera_i18n::CatalogBundle>,
    ) -> Result<(), tessera_i18n::CatalogError> {
        (self.header.register_bundles)(bundles)
    }
}
