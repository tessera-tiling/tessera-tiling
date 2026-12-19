// SPDX-License-Identifier: GPL-3.0-or-later
//! The system clipboard, for a copy asked where no window of the provider is at hand.

use super::lifecycle::UiRuntimeFailure;

/// How often a copy asks for the clipboard before it gives up: another process (a clipboard
/// manager, remote desktop) may hold it open briefly.
pub const OPEN_ATTEMPTS: u32 = 10;

/// The wait between two attempts to open the clipboard.
pub const OPEN_RETRY_DELAY: std::time::Duration = std::time::Duration::from_millis(10);

/// Puts text on the system clipboard.
pub trait Clipboard {
    /// Puts `text` on the clipboard and calls `done` once, on the main context, with whether
    /// the text is on it, before returning if the system may lose the text after the call.
    /// A provider reports success only after it knows the system retained the text.
    fn copy_to_clipboard(&self, text: &str, done: Box<dyn FnOnce(Result<(), UiRuntimeFailure>)>);
}

/// Why a copy did not put its text on the clipboard: the one classification every runtime
/// shares, so the message a reader sees is decided here and each runtime reports only its cause.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClipboardFailure {
    /// The system refused the write, or the runtime was built without a clipboard.
    Refused,
    /// The session has no display to ask for a clipboard.
    NoDisplay,
    /// The compositor dropped the text the copy offered.
    NotKept,
}

impl ClipboardFailure {
    /// The catalog message this kind of failure shows.
    pub const fn message_id(self) -> tessera_i18n::Message {
        match self {
            Self::Refused => tessera_i18n::ids::ERROR_UI_CLIPBOARD_FAILED,
            Self::NoDisplay => tessera_i18n::ids::ERROR_UI_CLIPBOARD_NO_DISPLAY,
            Self::NotKept => tessera_i18n::ids::ERROR_UI_CLIPBOARD_NOT_KEPT,
        }
    }

    /// The failure of this kind, with the cause the runtime reported.
    pub fn failure(self, reason: impl Into<String>) -> UiRuntimeFailure {
        UiRuntimeFailure {
            message_id: self.message_id(),
            reason: reason.into(),
        }
    }
}

/// The failure of a copy asked from a runtime built without a [`Clipboard`].
pub(super) fn refused() -> UiRuntimeFailure {
    ClipboardFailure::Refused.failure(String::new())
}
