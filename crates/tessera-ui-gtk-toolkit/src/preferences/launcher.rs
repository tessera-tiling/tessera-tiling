// SPDX-License-Identifier: GPL-3.0-or-later
//! The one preferences window of the application: what opens it, what it follows and what it
//! asks. Everything the window does once open belongs to the core controller; the launcher only
//! hands the application's actions to it as inputs.

use std::rc::Rc;

use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::dialogs::DialogRequest;
use tessera_ui::preferences::window_controller::WindowInput;

use super::window::App;
use super::{GtkLook, PreferencesServices};

/// The one preferences window of the application, and what every presentation of it is built
/// from.
#[derive(Clone)]
pub(crate) struct PreferencesLauncher {
    look: Rc<dyn GtkLook>,
    services: PreferencesServices,
    window: Rc<App>,
    welcome: Rc<super::welcome::Host>,
}

impl PreferencesLauncher {
    /// The launcher of `app`: no window yet, every presentation drawn with `look` and fed by
    /// `services`.
    pub(crate) fn new(
        app: &gtk4::Application,
        look: Rc<dyn GtkLook>,
        services: PreferencesServices,
    ) -> Self {
        let window = App::new(app, &services);
        window.keep_look(Rc::clone(&look));
        Self {
            welcome: Rc::new(super::welcome::Host::new(app)),
            look,
            services,
            window,
        }
    }

    /// What the window is built from and reports to.
    pub(crate) fn services(&self) -> &PreferencesServices {
        &self.services
    }

    /// A window on screen reads the session again; a closed or absent one is left alone.
    pub(crate) fn follow_session(&self) {
        self.welcome.show(&self.services, &self.look, false);
        self.window.follow_session();
    }

    /// Presents the window on `page`. A window on screen comes forward as it is, on `page` when
    /// one is given, keeping its drafts and an open question; a closed one opens fresh from a
    /// new snapshot.
    pub(crate) fn open(&self, page: Option<SectionId>) {
        if page.is_none() && self.welcome.show(&self.services, &self.look, true) {
            return;
        }
        self.window
            .open(self.look.as_ref(), page.as_ref().map(|page| page.id()));
    }

    /// An applied reload or a monitor plugged in or out: a window on screen reads the session
    /// again, in the language it now speaks. A closed window is left alone and nothing opens by
    /// itself.
    pub(crate) fn reloaded(&self) {
        self.welcome.show(&self.services, &self.look, false);
        self.window.follow_language();
        self.window.follow_session();
    }

    /// The language was just recorded: the window speaks it from now on; a window on screen is
    /// built again in it once the question or sheet that holds a rebuild back closes, and a
    /// window the reader closed is only dropped, so it never reappears on its own.
    pub(crate) fn language_switched(&self) {
        self.window.follow_language();
    }

    /// Asks before the layouts are restored, in the window as the About page's own button
    /// does: nothing is restored before the confirm button.
    pub(crate) fn ask_reset_layouts(&self) {
        self.window.post(WindowInput::Ask {
            request: DialogRequest::ResetLayouts,
            focus_return: None,
        });
    }

    pub(crate) fn ask_integration_install(&self) {
        self.window.post(WindowInput::AskIntegrationInstall);
    }
}
