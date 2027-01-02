// SPDX-License-Identifier: GPL-3.0-or-later
//! A fake UI application that records what the controller's startup steps ask of it.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use tessera_ui::{ApplicationHandle, ChangeFailure};

pub type Callback = Rc<dyn Fn()>;

/// Everything the fake application observed, shared with the test.
#[derive(Default)]
pub struct Seen {
    pub activations: Cell<usize>,
    pub actions: RefCell<Vec<String>>,
    pub on_activate: RefCell<Option<Rc<dyn Fn()>>>,
    pub registered: Cell<usize>,
    pub added: RefCell<Vec<(String, Callback)>>,
}

/// Pattern: none; a test double for the runtime duty traits that
/// only records the calls `claim_application` makes.
struct FakeApplication {
    id: Option<String>,
    register: Result<(), String>,
    remote: bool,
    seen: Rc<Seen>,
}

impl tessera_ui::AppLifecycle for FakeApplication {
    fn application_id(&self) -> Option<String> {
        self.id.clone()
    }
    fn register(&self) -> Result<(), tessera_ui::UiRuntimeError> {
        self.seen.registered.set(self.seen.registered.get() + 1);
        self.register
            .clone()
            .map_err(tessera_ui::UiRuntimeError::Provider)
    }
    fn is_remote(&self) -> bool {
        self.remote
    }
    fn activate(&self) {
        self.seen.activations.set(self.seen.activations.get() + 1);
    }
    fn connect_activate(&self, callback: Rc<dyn Fn()>) {
        *self.seen.on_activate.borrow_mut() = Some(callback);
    }
    fn hold(&self) -> Box<dyn tessera_ui::UiApplicationHold> {
        unimplemented!("claiming never holds the application")
    }
    fn run(&self, _args: &[&str]) -> u8 {
        0
    }
    fn quit(&self) {}
}

impl tessera_ui::ActionBus for FakeApplication {
    fn activate_action(&self, name: &str) {
        self.seen.actions.borrow_mut().push(name.to_owned());
    }
    fn add_action(&self, name: &str, callback: Rc<dyn Fn()>) {
        self.seen
            .added
            .borrow_mut()
            .push((name.to_owned(), callback));
    }
    fn has_action(&self, _name: &str) -> bool {
        false
    }
}

impl tessera_ui::PreferencesHost for FakeApplication {
    fn configure_preferences(
        &self,
        _model: tessera_ui::PreferencesModel,
        _snapshot: Rc<dyn Fn() -> tessera_ui::PreferencesModel>,
        _open_windows: Rc<dyn Fn() -> tessera_ui::preferences::OpenWindows>,
        _click_picker: Option<Rc<dyn tessera_ui::preferences::WindowPicker>>,
        _on_change: Rc<dyn Fn(tessera_ui::PreferencesChange) -> Result<(), ChangeFailure>>,
    ) {
    }
}

impl tessera_ui::Timers for FakeApplication {
    fn every(&self, _interval: std::time::Duration, _callback: Box<dyn FnMut() -> bool>) {}
    fn register_wake(
        &self,
        _callback: Box<dyn FnMut() -> bool>,
    ) -> Result<(tessera_ui::WakeRegistration, tessera_ui::WakeTrigger), tessera_ui::UiRuntimeError>
    {
        Err(tessera_ui::UiRuntimeError::Unsupported)
    }
    fn once_after(&self, _delay: std::time::Duration, _callback: Box<dyn FnOnce()>) {}
}

impl tessera_ui::HudHost for FakeApplication {
    fn create_hud(
        &self,
        _timeout: std::time::Duration,
        _localizer: std::sync::Arc<tessera_i18n::Localizer>,
        _drawn: tessera_ui::toolkit::drawn::DrawnValues,
    ) -> Box<dyn tessera_ui::HudSurface> {
        unimplemented!("claiming never shows the HUD")
    }
}

impl tessera_ui::TrayHost for FakeApplication {
    fn create_tray(
        &self,
        _icon: tessera_ui::tray::TrayIcon,
        _tree: &tessera_ui::toolkit::component::Tree,
        _localizer: std::sync::Arc<tessera_i18n::Localizer>,
        _on_action: tessera_ui::tray::TrayActionCallback,
        _drawn: tessera_ui::toolkit::drawn::DrawnValues,
    ) -> Result<Box<dyn tessera_ui::tray::TrayHandle>, tessera_ui::tray::TrayError> {
        Err(tessera_ui::tray::TrayError::Unsupported("claiming"))
    }
    fn create_notifier(
        &self,
        _drawn: tessera_ui::toolkit::drawn::DrawnValues,
        _callback: tessera_ui::tray::TrayActionCallback,
    ) -> Rc<dyn tessera_ui::NotificationStrategy> {
        Rc::new(tessera_ui::NativeNotificationProvider::default())
    }
}

pub fn application(
    id: Option<&str>,
    remote: bool,
    register: Result<(), String>,
) -> (ApplicationHandle, Rc<Seen>) {
    let seen = Rc::new(Seen::default());
    let handle = ApplicationHandle::from_runtime(FakeApplication {
        id: id.map(str::to_owned),
        register,
        remote,
        seen: Rc::clone(&seen),
    });
    (handle, seen)
}

pub fn own(remote: bool) -> (ApplicationHandle, Rc<Seen>) {
    application(Some(tessera_app::APPLICATION_ID), remote, Ok(()))
}

pub fn activate(seen: &Seen) {
    let callback = seen
        .on_activate
        .borrow()
        .clone()
        .expect("claiming connects an activation handler");
    callback();
}
