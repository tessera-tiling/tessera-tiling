// SPDX-License-Identifier: GPL-3.0-or-later
//! The WinUI runtime adapter: the Win32 runtime with the WinUI 3 Preferences window.

use super::*;

/// The runtime adapter the WinUI provider opens: the same Windows mechanisms as
/// [`Win32RuntimeAdapter`], behind the WinUI provider's name. Delegation only, no new
/// mechanism: timers, wake, clipboard and failure drain are the ones the loop already
/// serves, and descriptor watching stays unavailable. The Reactor-loop ownership of those
/// services is not part of this adapter (the pinned host has no keep-alive primitive).
#[derive(Default)]
pub struct WinUiRuntimeAdapter {
    pub(super) inner: Win32RuntimeAdapter,
}

impl WinUiRuntimeAdapter {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_picture_directory(mut self, directory: Option<std::path::PathBuf>) -> Self {
        self.inner.picture_directory = directory;
        self
    }
}

impl AppLifecycle for WinUiRuntimeAdapter {
    fn application_id(&self) -> Option<String> {
        self.inner.application_id()
    }

    fn register(&self) -> Result<(), tessera_ui::UiRuntimeError> {
        self.inner.register()
    }

    fn is_remote(&self) -> bool {
        self.inner.is_remote()
    }

    fn activate(&self) {
        self.inner.activate();
    }

    fn connect_activate(&self, callback: Rc<dyn Fn()>) {
        self.inner.connect_activate(callback);
    }

    fn hold(&self) -> Box<dyn UiApplicationHold> {
        self.inner.hold()
    }

    fn run(&self, args: &[&str]) -> u8 {
        self.inner.run(args)
    }

    fn quit(&self) {
        self.inner.quit();
    }

    fn take_failures(&self) -> Vec<tessera_ui::UiRuntimeFailure> {
        self.inner.take_failures()
    }
}

impl ActionBus for WinUiRuntimeAdapter {
    fn activate_action(&self, name: &str) {
        self.inner.activate_action(name);
    }

    fn add_action(&self, name: &str, callback: Rc<dyn Fn()>) {
        self.inner.add_action(name, callback);
    }

    fn has_action(&self, name: &str) -> bool {
        self.inner.has_action(name)
    }
}

impl Clipboard for WinUiRuntimeAdapter {
    fn copy_to_clipboard(
        &self,
        text: &str,
        done: Box<dyn FnOnce(Result<(), tessera_ui::UiRuntimeFailure>)>,
    ) {
        self.inner.copy_to_clipboard(text, done);
    }
}

impl Timers for WinUiRuntimeAdapter {
    fn every(&self, interval: Duration, callback: Box<dyn FnMut() -> bool>) {
        self.inner.every(interval, callback);
    }

    fn register_wake(
        &self,
        callback: Box<dyn FnMut() -> bool>,
    ) -> Result<(tessera_ui::WakeRegistration, tessera_ui::WakeTrigger), tessera_ui::UiRuntimeError>
    {
        self.inner.register_wake(callback)
    }

    fn once_after(&self, delay: Duration, callback: Box<dyn FnOnce()>) {
        self.inner.once_after(delay, callback);
    }
}

impl PreferencesHost for WinUiRuntimeAdapter {
    fn set_opener(&self, opener: Rc<dyn tessera_ui::Opener>) {
        self.inner.set_opener(opener);
    }

    fn set_sections(
        &self,
        sections: Vec<std::sync::Arc<dyn tessera_ui::extension::SectionContribution>>,
    ) {
        self.inner.set_sections(sections);
    }

    fn configure_preferences(
        &self,
        model: PreferencesModel,
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
        open_windows: Rc<dyn Fn() -> OpenWindows>,
        click_picker: Option<Rc<dyn WindowPicker>>,
        on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), tessera_ui::ChangeFailure>>,
    ) {
        self.inner
            .configure_preferences(model, snapshot, open_windows, click_picker, on_change);
    }
}

impl HudHost for WinUiRuntimeAdapter {
    #[cfg(windows)]
    fn create_panel(&self) -> Option<Box<dyn tessera_ui::panel::PanelSurface>> {
        Some(Box::new(crate::panel::Guide::new()))
    }
    fn create_hud(
        &self,
        timeout: Duration,
        localizer: std::sync::Arc<tessera_i18n::Localizer>,
        drawn: tessera_ui::toolkit::drawn::DrawnValues,
    ) -> Box<dyn HudSurface> {
        self.inner.create_hud(timeout, localizer, drawn)
    }
}

impl TrayHost for WinUiRuntimeAdapter {
    fn create_tray(
        &self,
        icon: tessera_ui::tray::TrayIcon,
        tree: &tessera_ui::toolkit::component::Tree,
        localizer: std::sync::Arc<tessera_i18n::Localizer>,
        on_action: tessera_ui::tray::TrayActionCallback,
        drawn: tessera_ui::toolkit::drawn::DrawnValues,
    ) -> Result<Box<dyn tessera_ui::tray::TrayHandle>, tessera_ui::tray::TrayError> {
        self.inner
            .create_tray(icon, tree, localizer, on_action, drawn)
    }

    fn create_notifier(
        &self,
        drawn: tessera_ui::toolkit::drawn::DrawnValues,
        callback: tessera_ui::tray::TrayActionCallback,
    ) -> Rc<dyn tessera_ui::NotificationStrategy> {
        self.inner.create_notifier(drawn, callback)
    }
}
