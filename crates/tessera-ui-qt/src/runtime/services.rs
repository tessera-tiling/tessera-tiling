// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt runtime's services to the application: timers and wake-ups, the HUD, the tray and notifications, and the clipboard.

use super::*;

/// How long a clipboard offer is watched before the copy counts as done: a compositor that
/// refuses it answers within a round trip.
pub(super) const CLIPBOARD_SETTLE: Duration = Duration::from_millis(150);

impl Timers for QtRuntime {
    fn every(&self, interval: Duration, callback: Box<dyn FnMut() -> bool>) {
        shim::every(interval, callback);
    }

    fn register_wake(
        &self,
        mut callback: Box<dyn FnMut() -> bool>,
    ) -> Result<(tessera_ui::WakeRegistration, tessera_ui::WakeTrigger), tessera_ui::UiRuntimeError>
    {
        // A provider-owned socket pair watched by a `QSocketNotifier`: a trigger is one
        // nonblocking byte, so the callback only runs from the Qt loop on the UI thread.
        let (waker, reader) = crate::platform::wake::pipe()?;
        let mut drain = crate::platform::wake::Drain::of(&reader)?;
        let cancelled = Rc::new(Cell::new(false));
        let stopped = Rc::clone(&cancelled);
        shim::watch(
            reader,
            Box::new(move || {
                drain.drain();
                !stopped.get() && callback()
            }),
        )?;
        let trigger = waker.clone();
        Ok(tessera_ui::WakeRegistration::new(
            move || trigger.wake(),
            move || {
                // One last readiness lets the notifier see the cancel and delete itself.
                cancelled.set(true);
                waker.wake();
            },
        ))
    }

    fn once_after(&self, delay: Duration, callback: Box<dyn FnOnce()>) {
        shim::once(delay, callback);
    }
}

impl HudHost for QtRuntime {
    fn create_panel(&self) -> Option<Box<dyn tessera_ui::panel::PanelSurface>> {
        Some(Box::new(crate::panel::Guide::new(
            self.preferences.localizer.borrow().text_direction(),
        )))
    }
    fn create_hud(
        &self,
        timeout: Duration,
        localizer: Arc<tessera_i18n::Localizer>,
        drawn: tessera_ui::toolkit::drawn::DrawnValues,
    ) -> Box<dyn HudSurface> {
        Box::new(QtHud::new(timeout, self.failures.clone(), localizer, drawn))
    }
}

impl TrayHost for QtRuntime {
    fn set_tray_backend(&self, backend: Rc<dyn TrayProvider>) {
        self.tray.set_tray_backend(backend);
    }

    fn create_tray(
        &self,
        icon: TrayIcon,
        tree: &tessera_ui::toolkit::component::Tree,
        localizer: Arc<tessera_i18n::Localizer>,
        on_action: TrayActionCallback,
        drawn: tessera_ui::toolkit::drawn::DrawnValues,
    ) -> Result<Box<dyn TrayHandle>, TrayError> {
        self.tray
            .create_tray(icon, tree, localizer, on_action, drawn)
    }

    fn create_notifier(
        &self,
        drawn: tessera_ui::toolkit::drawn::DrawnValues,
        callback: tessera_ui::tray::TrayActionCallback,
    ) -> Rc<dyn NotificationStrategy> {
        self.tray.create_notifier(drawn, callback)
    }
}

impl Clipboard for QtRuntime {
    fn copy_to_clipboard(&self, text: &str, done: Box<dyn FnOnce(Result<(), UiRuntimeFailure>)>) {
        shim::clipboard_set(text);
        // `setText` only offers the text. A Wayland compositor cancels an offer made without
        // a recent input serial (a tray click carries none) a round trip later: confirm only
        // what this process still owns after that.
        shim::once(
            CLIPBOARD_SETTLE,
            Box::new(move || {
                done(if shim::clipboard_owned() {
                    Ok(())
                } else {
                    Err(tessera_ui::ClipboardFailure::NotKept.failure(String::new()))
                });
            }),
        );
    }
}
