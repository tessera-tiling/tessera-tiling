// SPDX-License-Identifier: GPL-3.0-or-later
//! Typed failures of the Windows platform shell and native OS mechanisms.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_i18n::Localizer;

/// A surface the shell failed to open. The detail is the OS error text; a
/// notification-area refusal carries the typed native failure instead.
/// `Display` is the catalog id plus that data; [`Self::text`] words it.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum Win32UiError {
    #[error("{}: {}", self.message_id().as_str(), .0)]
    HudOpen(String),
}

impl Win32UiError {
    /// The catalog id of this failure.
    pub fn message_id(&self) -> tessera_i18n::Message {
        match self {
            Self::HudOpen(_) => tessera_i18n::ids::ERROR_UI_WIN32_HUD_OPEN,
        }
    }

    /// The OS error text, or the catalog id of the native failure that refused a
    /// notification-area operation.
    pub fn reason(&self) -> &str {
        match self {
            Self::HudOpen(reason) => reason,
        }
    }

    /// Renders the failure in the localizer's locale.
    pub fn text(&self, localizer: &Localizer) -> String {
        let Self::HudOpen(reason) = self;
        let mut args = tessera_i18n::FluentArgs::new();
        args.set("reason", reason.clone());
        localizer.text_with(self.message_id().as_str(), &args)
    }
}

/// A WinUI callback panicked instead of completing normally.
/// `Display` is the catalog id and its site and detail with no translation.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error(
    "{}: {site}: {detail}",
    tessera_i18n::ids::ERROR_UI_WINUI_CALLBACK_PANICKED.as_str()
)]
pub struct WinUiCallbackFailure {
    pub(crate) site: String,
    pub(crate) detail: String,
}

impl WinUiCallbackFailure {
    /// The catalog id of this failure.
    pub fn message_id(&self) -> tessera_i18n::Message {
        tessera_i18n::ids::ERROR_UI_WINUI_CALLBACK_PANICKED
    }

    /// The site and panic payload.
    pub fn reason(&self) -> String {
        format!("{}: {}", self.site, self.detail)
    }
}

/// A Win32 call of the native layer that failed with no OS error to report.
/// `Display` is the catalog id; `Self::text` words it in a locale.
#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
#[error("{}", self.message_id().as_str())]
pub enum NativeFailure {
    /// `GlobalLock` returned no pointer for the clipboard block.
    ClipboardBlockLock,
    /// The hidden runtime window could not be created.
    RuntimeWindowCreate,
    /// No runtime window exists to post a wake to.
    NoRuntimeWindow,
}

impl NativeFailure {
    /// The catalog id of this failure.
    pub fn message_id(self) -> tessera_i18n::Message {
        match self {
            Self::ClipboardBlockLock => tessera_i18n::ids::ERROR_UI_WIN32_CLIPBOARD_LOCK,
            Self::RuntimeWindowCreate => tessera_i18n::ids::ERROR_UI_WIN32_RUNTIME_WINDOW_CREATE,
            Self::NoRuntimeWindow => tessera_i18n::ids::ERROR_UI_WIN32_NO_RUNTIME_WINDOW,
        }
    }

    /// Renders the failure in the localizer's locale.
    pub fn text(self, localizer: &Localizer) -> String {
        self.message_id().text(localizer)
    }
}

/// A native mechanism failure, retained as a type until a presentation boundary.
#[derive(Clone, Debug, thiserror::Error)]
pub enum Win32NativeError {
    #[cfg(windows)]
    #[error(transparent)]
    Os(#[from] windows::core::Error),
    #[error(transparent)]
    Native(#[from] NativeFailure),
    #[error(transparent)]
    ThreadSpawn(#[from] std::sync::Arc<std::io::Error>),
    #[error(transparent)]
    StartupChannel(#[from] std::sync::mpsc::RecvError),
}

impl Win32NativeError {
    /// Renders the failure in the localizer's locale; an OS error keeps its OS text.
    pub fn text(&self, localizer: &Localizer) -> String {
        match self {
            Self::Native(failure) => failure.text(localizer),
            other => other.to_string(),
        }
    }
}

/// A shell bootstrap that failed before the WinUI reactor could run.
/// `Display` is the catalog id plus the detail; [`Self::text`] words it.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
#[error("{}: {}", self.message_id(), .0)]
pub enum WinUiBootstrapError {
    /// The start refused to run; the detail is its own report.
    Run(String),
}

impl WinUiBootstrapError {
    /// The catalog id of this failure.
    pub fn message_id(&self) -> tessera_i18n::Message {
        match self {
            Self::Run(_) => tessera_i18n::ids::ERROR_UI_WINUI_RUN,
        }
    }

    /// The detail the reactor reported.
    pub fn reason(&self) -> &str {
        match self {
            Self::Run(reason) => reason,
        }
    }

    /// Renders the failure in the localizer's locale.
    pub fn text(&self, localizer: &Localizer) -> String {
        let mut args = tessera_i18n::FluentArgs::new();
        args.set("reason", self.reason());
        localizer.text_with(self.message_id(), &args)
    }
}

/// Failures recorded by the HUD and shell of one adapter,
/// drained by the composition root through `AppLifecycle::take_failures`.
#[derive(Clone, Debug, Default)]
pub struct ErrorLog(Rc<RefCell<Vec<Win32UiError>>>);

impl ErrorLog {
    /// Logs the failure at `error` level and keeps it for the next drain.
    pub fn record(&self, error: Win32UiError) {
        tracing::error!(code = error.message_id().as_str(), "{error}");
        self.0.borrow_mut().push(error);
    }

    /// Drains all recorded failures.
    pub fn take(&self) -> Vec<Win32UiError> {
        std::mem::take(&mut self.0.borrow_mut())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FAILURES: [NativeFailure; 3] = [
        NativeFailure::ClipboardBlockLock,
        NativeFailure::RuntimeWindowCreate,
        NativeFailure::NoRuntimeWindow,
    ];

    /// `Display` words nothing: it is the catalog id plus the data, whatever the locale.
    #[test]
    fn display_is_the_message_id_and_the_data_with_no_translation() {
        assert_eq!(
            Win32UiError::HudOpen("access denied".into()).to_string(),
            "error-ui-win32-hud-open: access denied"
        );
        for failure in FAILURES {
            assert_eq!(failure.to_string(), failure.message_id().as_str());
            assert_eq!(
                Win32NativeError::from(failure).to_string(),
                failure.message_id().as_str()
            );
        }
        assert_eq!(
            WinUiBootstrapError::Run("missing runtime".into()).to_string(),
            "error-ui-winui-run: missing runtime"
        );
    }

    #[test]
    fn a_native_error_is_worded_in_the_locale_and_an_os_text_is_kept() {
        let localizer = Localizer::with_locale("pt-BR");
        let native = Win32NativeError::from(NativeFailure::ClipboardBlockLock);
        assert_eq!(
            native.text(&localizer),
            NativeFailure::ClipboardBlockLock.text(&localizer)
        );
        assert_ne!(
            native.text(&localizer),
            NativeFailure::ClipboardBlockLock.message_id().as_str()
        );
        let io =
            Win32NativeError::ThreadSpawn(std::sync::Arc::new(std::io::Error::other("disk gone")));
        assert_eq!(io.text(&localizer), "disk gone");
    }

    #[test]
    fn each_failure_has_a_localized_message_naming_the_reason() {
        for locale in ["en", "pt-BR"] {
            let localizer = Localizer::with_locale(locale);
            let error = Win32UiError::HudOpen("access denied".into());
            let text = error.text(&localizer);
            assert!(text.contains("access denied"), "{locale}: {text}");
            assert_ne!(text, error.message_id().as_str());
        }
    }

    #[test]
    fn each_native_failure_is_in_every_catalog() {
        for locale in tessera_i18n::shipped_locales() {
            let localizer = Localizer::with_locale(locale);
            for failure in [
                NativeFailure::ClipboardBlockLock,
                NativeFailure::RuntimeWindowCreate,
                NativeFailure::NoRuntimeWindow,
            ] {
                assert_ne!(
                    failure.text(&localizer),
                    failure.message_id().as_str(),
                    "{locale}"
                );
            }
        }
    }

    #[test]
    fn no_runtime_window_error_has_a_catalog_message_in_every_locale() {
        for locale in tessera_i18n::shipped_locales() {
            let text = NativeFailure::NoRuntimeWindow.text(&Localizer::with_locale(locale));
            assert_ne!(
                text,
                NativeFailure::NoRuntimeWindow.message_id().as_str(),
                "{locale}"
            );
        }
    }

    #[test]
    fn the_log_hands_over_what_was_recorded_once() {
        let log = ErrorLog::default();
        log.record(Win32UiError::HudOpen("x".into()));
        assert_eq!(log.take(), vec![Win32UiError::HudOpen("x".into())]);
        assert!(log.take().is_empty());
    }
}
