// SPDX-License-Identifier: GPL-3.0-or-later
//! Action and timer duties of the iced runtime.

use super::*;

impl Drop for IcedRuntime {
    /// Provider shutdown leaves no painted window behind.
    fn drop(&mut self) {
        self.shared.send_pane(shell::PaneCommand::CloseAll);
    }
}

impl ActionBus for IcedRuntime {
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

impl Timers for IcedRuntime {
    fn every(&self, interval: Duration, callback: Box<dyn FnMut() -> bool>) {
        self.shared.every(interval, callback);
    }

    fn register_wake(
        &self,
        callback: Box<dyn FnMut() -> bool>,
    ) -> Result<(WakeRegistration, WakeTrigger), UiRuntimeError> {
        Ok(shell::register_wake(&self.shared, callback))
    }

    fn once_after(&self, delay: Duration, callback: Box<dyn FnOnce()>) {
        self.shared.once_after(delay, callback);
    }
}
