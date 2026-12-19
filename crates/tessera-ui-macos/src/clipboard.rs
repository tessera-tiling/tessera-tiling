// SPDX-License-Identifier: GPL-3.0-or-later
//! Puts text on the requested pasteboard.

use crate::error::NativeError;
use objc2_app_kit::{NSPasteboard, NSPasteboardTypeString};
use objc2_foundation::NSString;

/// Replaces the destination pasteboard content with `text`.
pub(crate) fn copy_text(target: &crate::PasteboardTarget, text: &str) -> Result<(), NativeError> {
    let pasteboard = match target {
        crate::PasteboardTarget::General => NSPasteboard::generalPasteboard(),
        crate::PasteboardTarget::Named(name) => {
            NSPasteboard::pasteboardWithName(&NSString::from_str(name))
        }
    };
    pasteboard.clearContents();
    // SAFETY: `NSPasteboardTypeString` is an AppKit constant, set before any code runs.
    let kind = unsafe { NSPasteboardTypeString };
    if pasteboard.setString_forType(&NSString::from_str(text), kind) {
        Ok(())
    } else {
        Err(NativeError::PasteboardRefused)
    }
}
