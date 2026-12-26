// SPDX-License-Identifier: GPL-3.0-or-later
//! Test double for the UI runtime duty traits (`tessera_ui`).

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// Test double for the runtime duty traits.
///
/// Pattern: none; a test double for the runtime duty traits.
pub struct RecordingAdapter {
    pub ran: Rc<RefCell<Vec<String>>>,
    pub registered: Vec<&'static str>,
    pub clipboard: Option<Result<(), tessera_ui::UiRuntimeFailure>>,
    pub tray: Option<Box<dyn tessera_ui::tray::TrayProvider>>,
}

impl RecordingAdapter {
    /// A provider that offers `registered` and keeps no clipboard.
    pub fn offering(ran: &Rc<RefCell<Vec<String>>>, registered: Vec<&'static str>) -> Self {
        Self {
            ran: Rc::clone(ran),
            registered,
            clipboard: None,
            tray: None,
        }
    }

    /// A provider whose clipboard answers every copy with `outcome`.
    pub fn with_clipboard(outcome: Result<(), tessera_ui::UiRuntimeFailure>) -> Self {
        Self {
            ran: Rc::default(),
            registered: Vec::new(),
            clipboard: Some(outcome),
            tray: None,
        }
    }
}

impl tessera_ui::AppLifecycle for RecordingAdapter {
    fn application_id(&self) -> Option<String> {
        None
    }
    fn register(&self) -> Result<(), tessera_ui::UiRuntimeError> {
        Ok(())
    }
    fn is_remote(&self) -> bool {
        false
    }
    fn activate(&self) {}
    fn connect_activate(&self, _callback: Rc<dyn Fn()>) {}
    fn hold(&self) -> Box<dyn tessera_ui::UiApplicationHold> {
        unimplemented!("the recording adapter never holds the application")
    }
    fn run(&self, _args: &[&str]) -> u8 {
        0
    }
    fn quit(&self) {}
}

impl tessera_ui::ActionBus for RecordingAdapter {
    fn activate_action(&self, name: &str) {
        self.ran.borrow_mut().push(name.to_owned());
    }
    fn add_action(&self, _name: &str, _callback: Rc<dyn Fn()>) {}
    fn has_action(&self, name: &str) -> bool {
        self.registered.contains(&name)
    }
}

impl tessera_ui::PreferencesHost for RecordingAdapter {
    fn configure_preferences(
        &self,
        _model: tessera_ui::PreferencesModel,
        _snapshot: Rc<dyn Fn() -> tessera_ui::PreferencesModel>,
        _open_windows: Rc<dyn Fn() -> tessera_ui::preferences::OpenWindows>,
        _click_picker: Option<Rc<dyn tessera_ui::preferences::WindowPicker>>,
        _on_change: Rc<
            dyn Fn(tessera_ui::PreferencesChange) -> Result<(), tessera_ui::ChangeFailure>,
        >,
    ) {
    }
}

impl tessera_ui::Timers for RecordingAdapter {
    fn every(&self, _interval: Duration, _callback: Box<dyn FnMut() -> bool>) {}
    fn register_wake(
        &self,
        _callback: Box<dyn FnMut() -> bool>,
    ) -> Result<(tessera_ui::WakeRegistration, tessera_ui::WakeTrigger), tessera_ui::UiRuntimeError>
    {
        Err(tessera_ui::UiRuntimeError::Unsupported)
    }
    fn once_after(&self, _delay: Duration, _callback: Box<dyn FnOnce()>) {}
}

impl tessera_ui::HudHost for RecordingAdapter {
    fn create_hud(
        &self,
        _timeout: Duration,
        _localizer: std::sync::Arc<tessera_i18n::Localizer>,
        _drawn: tessera_ui::toolkit::drawn::DrawnValues,
    ) -> Box<dyn tessera_ui::HudSurface> {
        Box::new(RecordingHud::default())
    }
}

impl tessera_ui::TrayHost for RecordingAdapter {
    fn create_tray(
        &self,
        icon: tessera_ui::tray::TrayIcon,
        tree: &tessera_ui::toolkit::component::Tree,
        localizer: std::sync::Arc<tessera_i18n::Localizer>,
        on_action: tessera_ui::tray::TrayActionCallback,
        _drawn: tessera_ui::toolkit::drawn::DrawnValues,
    ) -> Result<Box<dyn tessera_ui::tray::TrayHandle>, tessera_ui::tray::TrayError> {
        match &self.tray {
            Some(tray) => tray.spawn(icon, tree, &_drawn, localizer, on_action),
            None => Err(tessera_ui::tray::TrayError::Unsupported("recording")),
        }
    }
    fn create_notifier(
        &self,
        _drawn: tessera_ui::toolkit::drawn::DrawnValues,
        _callback: tessera_ui::tray::TrayActionCallback,
    ) -> Rc<dyn tessera_ui::NotificationStrategy> {
        Rc::new(tessera_ui::NativeNotificationProvider::default())
    }
}

impl tessera_ui::Clipboard for RecordingAdapter {
    fn copy_to_clipboard(
        &self,
        _text: &str,
        done: Box<dyn FnOnce(Result<(), tessera_ui::UiRuntimeFailure>)>,
    ) {
        done(
            self.clipboard.clone().unwrap_or_else(|| {
                Err(tessera_ui::ClipboardFailure::Refused.failure(String::new()))
            }),
        );
    }
}

#[derive(Default)]
struct RecordingHud(tessera_ui::hud::HudInput);
impl tessera_ui::HudSurface for RecordingHud {
    fn input(&self) -> Option<&tessera_ui::hud::HudInput> {
        Some(&self.0)
    }
    fn show(&self, tree: &tessera_ui::toolkit::component::Tree) {
        self.0.arm(tree);
    }
    fn destroy(&self) {
        self.0.current().cancel();
    }
    fn set_timeout(&self, _: Duration) {}
    fn placement(&self) -> tessera_ui::hud::HudPlacement {
        tessera_ui::hud::HudPlacement::Unsupported
    }
    fn place_within(&self, _: tessera_core::geometry::Rect) {}
}
