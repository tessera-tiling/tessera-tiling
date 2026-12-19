// SPDX-License-Identifier: GPL-3.0-or-later
//! Failures of the AppKit and Core Foundation layer that carry no OS error text. They keep
//! their cause as a value. `Display` is the catalog id plus the data, never a translation; the
//! words come from the catalog through `text`/`message` with the caller's localizer.

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use tessera_i18n::Localizer;

/// A native call that failed or is unavailable on this platform. `Display` is the catalog id
/// (and the symbol name for a missing status symbol).
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum NativeError {
    /// `NSPasteboard` refused the text.
    #[error("{}", self.message_id())]
    PasteboardRefused,
    /// The pasteboard exists only on macOS.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    #[error("{}", self.message_id())]
    PasteboardUnavailable,
    /// The AppKit preferences window exists only on macOS.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    #[error("{}", self.message_id())]
    PreferencesUnavailable,
    /// The preferences window can only open on the main thread.
    #[error("{}", self.message_id())]
    PreferencesMainThread,
    /// The permission preview can only render on the main thread.
    #[error("{}", self.message_id())]
    PreviewMainThread,
    /// The preview bitmap could not be allocated.
    #[error("{}", self.message_id())]
    PreviewBitmap,
    /// The preview bitmap could not be encoded as a PNG.
    #[error("{}", self.message_id())]
    PreviewPng,
    /// `CFFileDescriptorCreate` returned no descriptor.
    #[error("{}", self.message_id())]
    RunLoopDescriptor,
    /// `CFFileDescriptorCreateRunLoopSource` returned no source.
    #[error("{}", self.message_id())]
    RunLoopSource,
    /// The thread has no current `CFRunLoop`.
    #[error("{}", self.message_id())]
    NoRunLoop,
    /// `NSStatusItem` can only be created on the main thread.
    #[error("{}", self.message_id())]
    StatusItemMainThread,
    /// The image of a status icon could not be read.
    #[error("{}: {name}", self.message_id())]
    StatusSymbolMissing { name: &'static str },
    /// The status item exposes no button to carry the image.
    #[error("{}", self.message_id())]
    StatusItemNoButton,
}

impl NativeError {
    /// Every failure, for the catalog coverage test.
    #[cfg(test)]
    const ALL: [Self; 13] = [
        Self::PasteboardRefused,
        Self::PasteboardUnavailable,
        Self::PreferencesUnavailable,
        Self::PreferencesMainThread,
        Self::PreviewMainThread,
        Self::PreviewBitmap,
        Self::PreviewPng,
        Self::RunLoopDescriptor,
        Self::RunLoopSource,
        Self::NoRunLoop,
        Self::StatusItemMainThread,
        Self::StatusSymbolMissing { name: "gearshape" },
        Self::StatusItemNoButton,
    ];

    /// The typed catalog id of this failure.
    pub(crate) fn message(self) -> tessera_i18n::Message {
        match self {
            Self::PasteboardRefused => tessera_i18n::ids::ERROR_UI_MACOS_PASTEBOARD_REFUSED,
            Self::PasteboardUnavailable => tessera_i18n::ids::ERROR_UI_MACOS_PASTEBOARD_UNAVAILABLE,
            Self::PreferencesUnavailable => {
                tessera_i18n::ids::ERROR_UI_MACOS_PREFERENCES_UNAVAILABLE
            }
            Self::PreferencesMainThread => {
                tessera_i18n::ids::ERROR_UI_MACOS_PREFERENCES_MAIN_THREAD
            }
            Self::PreviewMainThread => tessera_i18n::ids::ERROR_UI_MACOS_PREVIEW_MAIN_THREAD,
            Self::PreviewBitmap => tessera_i18n::ids::ERROR_UI_MACOS_PREVIEW_BITMAP,
            Self::PreviewPng => tessera_i18n::ids::ERROR_UI_MACOS_PREVIEW_PNG,
            Self::RunLoopDescriptor => tessera_i18n::ids::ERROR_UI_MACOS_RUN_LOOP_DESCRIPTOR,
            Self::RunLoopSource => tessera_i18n::ids::ERROR_UI_MACOS_RUN_LOOP_SOURCE,
            Self::NoRunLoop => tessera_i18n::ids::ERROR_UI_MACOS_NO_RUN_LOOP,
            Self::StatusItemMainThread => tessera_i18n::ids::ERROR_UI_MACOS_STATUS_ITEM_MAIN_THREAD,
            Self::StatusSymbolMissing { .. } => {
                tessera_i18n::ids::ERROR_UI_MACOS_STATUS_SYMBOL_MISSING
            }
            Self::StatusItemNoButton => tessera_i18n::ids::ERROR_UI_MACOS_STATUS_ITEM_NO_BUTTON,
        }
    }

    /// Named catalog arguments for this failure, when any.
    pub(crate) fn args(self) -> Vec<(&'static str, String)> {
        match self {
            Self::StatusSymbolMissing { name } => vec![("name", name.to_owned())],
            _ => Vec::new(),
        }
    }

    /// The catalog id of this failure.
    pub(crate) fn message_id(self) -> &'static str {
        self.message().as_str()
    }

    /// Renders the failure in the localizer's locale.
    pub fn text(self, localizer: &Localizer) -> String {
        match self {
            Self::StatusSymbolMissing { name } => {
                localizer.text_with_pairs(self.message_id(), &[("name", name.to_owned())])
            }
            _ => localizer.text(self.message_id()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_native_error_displays_its_catalog_id_and_data_untranslated() {
        for error in NativeError::ALL {
            let shown = error.to_string();
            match error {
                NativeError::StatusSymbolMissing { name } => {
                    assert_eq!(shown, format!("{}: {name}", error.message_id()));
                }
                _ => assert_eq!(shown, error.message_id()),
            }
        }
    }
}
