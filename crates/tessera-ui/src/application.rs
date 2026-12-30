// SPDX-License-Identifier: GPL-3.0-or-later
//! Toolkit-neutral application boundary: the contracts every UI provider's runtime
//! implements, one per duty, and the handle the composition root holds
//! ([`ApplicationHandle`]). The providers live in their own crates
//! (`tessera-ui-gtk`).

mod actions;
pub mod catalog;
mod clipboard;
mod lifecycle;
mod surfaces;
mod timers;

use std::rc::Rc;

pub use actions::{ActionBus, ActionRegistry};
pub use catalog::{ApplicationCatalog, RgbaIcon, UnsupportedApplicationCatalog};
pub use clipboard::{Clipboard, ClipboardFailure, OPEN_ATTEMPTS, OPEN_RETRY_DELAY};
pub use lifecycle::{
    AppLifecycle, InstanceClaim, SingleInstanceError, SingleInstanceGuard, SingleInstancePort,
    UiApplicationHold, UiRuntimeError, UiRuntimeFailure,
};
pub use surfaces::{
    FatalAlert, FatalAlertError, FreedesktopAlertTool, HudHost, ICED_HUD_TITLE, ICED_PANE_TITLE,
    OpenError, OpenRequest, OpenTarget, Opener, PreferencesHost, TrayHost, UnsupportedOpener,
    WINUI_FRAMEWORK_NOT_INSTALLED, WINUI_HUD_UNAVAILABLE, WINUI_RUNTIME_FILES_MISSING,
    WINUI_TRAY_UNAVAILABLE, run_freedesktop_fatal_alert,
};
pub use timers::{
    ArmedTimer, CLIPBOARD_SETTLE, FOLLOW_REFRESH, GTK_WELCOME_POLL, ICED_ACTIVATION, ICED_FRAME,
    MODAL_ANSWER_LIMIT, MODAL_FAILURE_POLL, MailboxWait, QT_WELCOME_POLL, SHELL_OPEN_WAIT,
    SHELL_READY_WAIT, Timers, WakeRegistration, WakeSchedule, WakeTrigger,
};

use crate::preferences::{OpenWindows, WindowPicker};
use crate::{ChangeFailure, PreferencesChange, PreferencesModel};

/// The application's duties, one trait object each.
///
/// A provider implements every duty it can serve; the composition root asks for
/// the one it needs. A runtime without a clipboard simply does not implement
/// [`Clipboard`], and a copy asked from it fails with the typed reason.
pub struct ApplicationHandle {
    lifecycle: Rc<dyn AppLifecycle>,
    actions: Rc<dyn ActionBus>,
    timers: Rc<dyn Timers>,
    clipboard: Option<Rc<dyn Clipboard>>,
    hud: Rc<dyn HudHost>,
    preferences: Rc<dyn PreferencesHost>,
    tray: Rc<dyn TrayHost>,
    catalog: Option<Rc<dyn ApplicationCatalog>>,
    fatal_alert: Option<Rc<dyn FatalAlert>>,
}

impl Clone for ApplicationHandle {
    fn clone(&self) -> Self {
        Self {
            lifecycle: Rc::clone(&self.lifecycle),
            actions: Rc::clone(&self.actions),
            timers: Rc::clone(&self.timers),
            clipboard: self.clipboard.clone(),
            hud: Rc::clone(&self.hud),
            preferences: Rc::clone(&self.preferences),
            tray: Rc::clone(&self.tray),
            catalog: self.catalog.clone(),
            fatal_alert: self.fatal_alert.clone(),
        }
    }
}

impl ApplicationHandle {
    /// Wraps a runtime that serves every duty but the clipboard.
    pub fn from_runtime<R>(runtime: R) -> Self
    where
        R: AppLifecycle + ActionBus + Timers + HudHost + PreferencesHost + TrayHost + 'static,
    {
        let runtime = Rc::new(runtime);
        let lifecycle: Rc<dyn AppLifecycle> = runtime.clone();
        let actions: Rc<dyn ActionBus> = runtime.clone();
        let timers: Rc<dyn Timers> = runtime.clone();
        let hud: Rc<dyn HudHost> = runtime.clone();
        let preferences: Rc<dyn PreferencesHost> = runtime.clone();
        let tray: Rc<dyn TrayHost> = runtime.clone();
        Self {
            lifecycle,
            actions,
            timers,
            clipboard: None,
            hud,
            preferences,
            tray,
            catalog: None,
            fatal_alert: None,
        }
    }

    /// Wraps a runtime that also serves the clipboard.
    pub fn from_runtime_with_clipboard<R>(runtime: R) -> Self
    where
        R: AppLifecycle
            + ActionBus
            + Timers
            + Clipboard
            + HudHost
            + PreferencesHost
            + TrayHost
            + 'static,
    {
        let runtime = Rc::new(runtime);
        let lifecycle: Rc<dyn AppLifecycle> = runtime.clone();
        let actions: Rc<dyn ActionBus> = runtime.clone();
        let timers: Rc<dyn Timers> = runtime.clone();
        let clipboard: Rc<dyn Clipboard> = runtime.clone();
        let hud: Rc<dyn HudHost> = runtime.clone();
        let preferences: Rc<dyn PreferencesHost> = runtime.clone();
        let tray: Rc<dyn TrayHost> = runtime.clone();
        Self {
            lifecycle,
            actions,
            timers,
            clipboard: Some(clipboard),
            hud,
            preferences,
            tray,
            catalog: None,
            fatal_alert: None,
        }
    }

    /// Attaches an optional desktop application catalog to this handle.
    #[must_use]
    pub fn with_catalog(mut self, catalog: Rc<dyn ApplicationCatalog>) -> Self {
        self.catalog = Some(catalog);
        self
    }

    /// Attaches an optional native fatal-start alert to this handle.
    #[must_use]
    pub fn with_fatal_alert(mut self, fatal_alert: Rc<dyn FatalAlert>) -> Self {
        self.fatal_alert = Some(fatal_alert);
        self
    }

    /// The lifetime of the application: registration, activation, the main loop.
    pub fn lifecycle(&self) -> &dyn AppLifecycle {
        &*self.lifecycle
    }

    /// The named actions the shell triggers.
    pub fn actions(&self) -> &dyn ActionBus {
        &*self.actions
    }

    /// The timers and wake sources of the main context.
    pub fn timers(&self) -> &dyn Timers {
        &*self.timers
    }

    /// The clipboard, when the provider serves one.
    pub fn clipboard(&self) -> Option<&dyn Clipboard> {
        self.clipboard.as_deref()
    }

    /// The HUD the provider builds.
    pub fn hud(&self) -> &dyn HudHost {
        &*self.hud
    }

    /// The preferences window the provider configures.
    pub fn preferences(&self) -> &dyn PreferencesHost {
        &*self.preferences
    }

    /// The tray and the notifier the provider builds.
    pub fn tray(&self) -> &dyn TrayHost {
        &*self.tray
    }

    /// The desktop application catalog, when the provider supplies one.
    pub fn catalog(&self) -> Option<&dyn ApplicationCatalog> {
        self.catalog.as_deref()
    }

    /// The native fatal-start alert, when the provider supplies one.
    pub fn fatal_alert(&self) -> Option<&dyn FatalAlert> {
        self.fatal_alert.as_deref()
    }

    /// Puts `text` on the system clipboard and calls `done` once with whether it got there.
    /// A runtime built without a clipboard reports the typed failure.
    pub fn copy_to_clipboard(
        &self,
        text: &str,
        done: impl FnOnce(Result<(), UiRuntimeFailure>) + 'static,
    ) {
        match self.clipboard.clone() {
            Some(clipboard) => clipboard.copy_to_clipboard(text, Box::new(done)),
            None => done(Err(clipboard::refused())),
        }
    }

    /// Configures the preferences surface; the composition-root entry point.
    ///
    /// `open_windows` is read each time a rule editor's "Choose…" picker
    /// opens, and only then, so the windows are never part of a snapshot.
    pub fn configure_preferences(
        &self,
        model: PreferencesModel,
        snapshot: impl Fn() -> PreferencesModel + 'static,
        open_windows: impl Fn() -> OpenWindows + 'static,
        click_picker: Option<Rc<dyn WindowPicker>>,
        on_change: impl Fn(PreferencesChange) -> Result<(), ChangeFailure> + 'static,
    ) {
        self.preferences.configure_preferences(
            model,
            Rc::new(snapshot),
            Rc::new(open_windows),
            click_picker,
            Rc::new(on_change),
        );
    }
}
