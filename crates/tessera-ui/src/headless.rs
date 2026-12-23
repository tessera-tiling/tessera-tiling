// SPDX-License-Identifier: GPL-3.0-or-later
//! OS-neutral headless [`ApplicationHandle`](crate::ApplicationHandle) runtime for
//! daemon-only sessions and integration tests.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use crate::application::{
    ActionBus, ActionRegistry, AppLifecycle, HudHost, PreferencesHost, Timers, TrayHost,
    UiApplicationHold, UiRuntimeError, WakeRegistration, WakeTrigger,
};
use crate::hud::{HudPlacement, HudSurface};
use crate::notification::{HudNotificationStrategy, NotificationStrategy};
use crate::preferences::{OpenWindows, WindowPicker};
use crate::toolkit::component::Tree;
use crate::toolkit::drawn::DrawnValues;
use crate::tray::{NoopTrayHandle, TrayActionCallback, TrayError, TrayHandle, TrayIcon};
use crate::{ChangeFailure, PreferencesChange, PreferencesModel};

struct HeadlessHold;

impl UiApplicationHold for HeadlessHold {}

struct HeadlessHud {
    last_area: Cell<Option<tessera_core::geometry::Rect>>,
}

impl HeadlessHud {
    fn new() -> Self {
        Self {
            last_area: Cell::new(None),
        }
    }
}

impl HudSurface for HeadlessHud {
    fn show(&self, _tree: &Tree) {}

    fn destroy(&self) {}

    fn set_timeout(&self, _timeout: Duration) {}

    fn placement(&self) -> HudPlacement {
        HudPlacement::Unsupported
    }

    fn place_within(&self, area: tessera_core::geometry::Rect) {
        self.last_area.set(Some(area));
    }
}

/// Headless, toolkit-free runtime implementing all required [`crate::ApplicationHandle`] traits.
pub struct HeadlessRuntime {
    actions: ActionRegistry,
    tray: Option<Box<dyn TrayHost>>,
}

impl Default for HeadlessRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl HeadlessRuntime {
    /// Creates a headless runtime with no native tray backend.
    #[must_use]
    pub fn new() -> Self {
        Self {
            actions: ActionRegistry::default(),
            tray: None,
        }
    }

    /// Creates a headless runtime delegating tray creation to `tray`.
    #[must_use]
    pub fn with_tray(tray: Box<dyn TrayHost>) -> Self {
        Self {
            actions: ActionRegistry::default(),
            tray: Some(tray),
        }
    }
}

impl AppLifecycle for HeadlessRuntime {
    fn application_id(&self) -> Option<String> {
        Some("app.tesseratiling.Tessera".to_string())
    }

    fn register(&self) -> Result<(), UiRuntimeError> {
        Ok(())
    }

    fn is_remote(&self) -> bool {
        false
    }

    fn activate(&self) {
        self.actions.activate();
    }

    fn connect_activate(&self, callback: Rc<dyn Fn()>) {
        self.actions.connect(callback);
    }

    fn hold(&self) -> Box<dyn UiApplicationHold> {
        Box::new(HeadlessHold)
    }

    fn run(&self, _args: &[&str]) -> u8 {
        0
    }

    fn quit(&self) {}
}

impl ActionBus for HeadlessRuntime {
    fn activate_action(&self, name: &str) {
        self.actions.run(name);
    }

    fn add_action(&self, name: &str, callback: Rc<dyn Fn()>) {
        self.actions.add(name, callback);
    }

    fn has_action(&self, name: &str) -> bool {
        self.actions.has(name)
    }
}

impl Timers for HeadlessRuntime {
    fn every(&self, _interval: Duration, _callback: Box<dyn FnMut() -> bool>) {}

    fn register_wake(
        &self,
        _callback: Box<dyn FnMut() -> bool>,
    ) -> Result<(WakeRegistration, WakeTrigger), UiRuntimeError> {
        Err(UiRuntimeError::Unsupported)
    }

    fn once_after(&self, _delay: Duration, _callback: Box<dyn FnOnce()>) {}
}

impl HudHost for HeadlessRuntime {
    fn create_hud(
        &self,
        _timeout: Duration,
        _localizer: Arc<tessera_i18n::Localizer>,
        _drawn: DrawnValues,
    ) -> Box<dyn HudSurface> {
        Box::new(HeadlessHud::new())
    }
}

impl PreferencesHost for HeadlessRuntime {
    fn configure_preferences(
        &self,
        _model: PreferencesModel,
        _snapshot: Rc<dyn Fn() -> PreferencesModel>,
        _open_windows: Rc<dyn Fn() -> OpenWindows>,
        _click_picker: Option<Rc<dyn WindowPicker>>,
        _on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>,
    ) {
    }
}

impl TrayHost for HeadlessRuntime {
    fn create_tray(
        &self,
        icon: TrayIcon,
        tree: &Tree,
        localizer: Arc<tessera_i18n::Localizer>,
        on_action: TrayActionCallback,
        drawn: DrawnValues,
    ) -> Result<Box<dyn TrayHandle>, TrayError> {
        if let Some(tray) = &self.tray {
            return tray.create_tray(icon, tree, localizer, on_action, drawn);
        }
        Ok(Box::new(NoopTrayHandle))
    }

    fn create_notifier(
        &self,
        drawn: DrawnValues,
        callback: crate::tray::TrayActionCallback,
    ) -> Rc<dyn NotificationStrategy> {
        if let Some(tray) = &self.tray {
            return tray.create_notifier(drawn, callback);
        }
        Rc::new(HudNotificationStrategy::new(
            Rc::new(RefCell::new(None)),
            || None,
        ))
    }
}
