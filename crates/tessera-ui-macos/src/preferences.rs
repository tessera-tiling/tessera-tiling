// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences window of the AppKit provider: the native views of the window and the host
//! that carries out what the core window controller asks.

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
pub(crate) mod navigation;
pub mod pages;
pub mod permission;
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
pub mod pictures;
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
pub(crate) mod render;
#[allow(unsafe_code)]
pub mod style;
#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
pub(crate) mod toast;
#[cfg(target_os = "macos")]
mod welcome;
#[allow(unsafe_code)]
pub mod widgets;
#[allow(unsafe_code)]
pub(crate) mod window;

use std::cell::RefCell;
use std::rc::Rc;

use crate::PrefsError;
use tessera_ui::stacking::Presentation;
use window::PrefsHost;

/// What the preferences actions share: the application of the window, which runs the core
/// controller, and the failures a window that cannot be built leaves for `take_failures`. One
/// of it is cloned (as an `Rc`) into every registered action.
pub(crate) struct PrefsController {
    #[cfg(target_os = "macos")]
    welcome: RefCell<Option<welcome::Surface>>,
    #[cfg(target_os = "macos")]
    app: Rc<window::App>,
    failures: Rc<RefCell<Vec<tessera_ui::UiRuntimeFailure>>>,
    host: PrefsHost,
}

impl PrefsController {
    pub(crate) fn new(
        failures: Rc<RefCell<Vec<tessera_ui::UiRuntimeFailure>>>,
        host: PrefsHost,
    ) -> Self {
        #[cfg(target_os = "macos")]
        let app = window::App::new(
            host.clone(),
            &tessera_i18n::Localizer::with_locale((host.snapshot)().locale),
        );
        Self {
            #[cfg(target_os = "macos")]
            welcome: RefCell::new(None),
            #[cfg(target_os = "macos")]
            app,
            failures,
            host,
        }
    }

    /// Shows the window, on `page` when given, built from a fresh snapshot (the controls show
    /// what the application holds now).
    pub(crate) fn open(&self, page: Option<&str>, presentation: Presentation) {
        #[cfg(target_os = "macos")]
        {
            if objc2::MainThreadMarker::new().is_none() {
                self.report(&crate::error::NativeError::PreferencesMainThread.into());
                return;
            }
            self.app.open(page, presentation);
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = (page, presentation);
            self.report(&crate::error::NativeError::PreferencesUnavailable.into());
        }
    }

    /// The reload of the configuration replaced what an open window shows: the controller
    /// reads the session again, in the language the snapshot speaks. No window opens otherwise.
    pub(crate) fn reloaded(&self) {
        #[cfg(target_os = "macos")]
        {
            self.app.follow_language();
            self.app.hide_hits();
            self.app
                .post(tessera_ui::preferences::window_controller::WindowInput::ModelChanged);
        }
    }

    /// The accent in force changed (a saved user accent, or the system accent the core heard):
    /// an open window realizes its pages again, so its pictures take the accent the core resolved.
    /// No window opens otherwise.
    pub(crate) fn accent_changed(&self) {
        #[cfg(target_os = "macos")]
        if self.app.is_open() {
            self.app
                .post(tessera_ui::preferences::window_controller::WindowInput::ModelChanged);
        }
    }

    /// The language of the model changed under the window: when one is visible it keeps its
    /// window and its peers and words its texts again; no window opens otherwise.
    pub(crate) fn language_changed(&self) {
        #[cfg(target_os = "macos")]
        self.app.follow_language();
    }

    /// A named window action fired: the controller hears what it means.
    pub(crate) fn act(
        &self,
        action: tessera_ui::preferences::window_chrome::WindowAction,
        parameter: Option<&str>,
    ) {
        #[cfg(target_os = "macos")]
        if self.app.is_open()
            && let Some(input) = action.input(parameter)
        {
            self.app.post(input);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = (action, parameter);
    }

    /// The actions have no result to return, so a window that cannot be built is recorded for
    /// the composition root (`AppLifecycle::take_failures`), never swallowed.
    fn report(&self, reason: &PrefsError) {
        let words = tessera_i18n::Localizer::with_locale((self.host.snapshot)().locale);
        self.failures
            .borrow_mut()
            .push(tessera_ui::UiRuntimeFailure {
                message_id: tessera_i18n::ids::ERROR_UI_MACOS_PREFERENCES_OPEN,
                reason: reason.text(&words),
            });
    }
}
