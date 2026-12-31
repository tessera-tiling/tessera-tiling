// SPDX-License-Identifier: GPL-3.0-or-later
//! The integration change that runs beside the open window, and the turn of the loop that reads it.

use std::rc::Rc;

use tessera_ui::preferences::window_controller::WindowInput;
use tessera_ui::{Confirmed, IntegrationJob};

use super::Host;

impl Host {
    /// The confirmed integration change runs on a worker thread; `tick` reads it.
    pub(super) fn start_integration(&mut self, confirmed: Confirmed) {
        let Some(handle) = (self.session.snapshot_provider)().debug.integration else {
            return;
        };
        self.job = Some(handle.spawn(confirmed));
        self.inbox
            .borrow_mut()
            .push_back(WindowInput::IntegrationStarted);
        self.redraw();
    }

    /// A turn of the loop: a running integration change, and anything a callback asked since.
    pub(crate) fn tick(&mut self) {
        if self.welcome.active && self.welcome.install.poll() {
            self.redraw();
        }
        if let Some(result) = self.job.as_ref().and_then(IntegrationJob::poll) {
            self.job = None;
            self.inbox
                .borrow_mut()
                .push_back(WindowInput::IntegrationEnded(result));
        }
        // Settling paints an open sheet again, and each paint asks for a turn.
        if !self.inbox.borrow().is_empty() {
            self.settle();
        }
        self.look_again();
    }

    /// Has the loop come back while an integration change runs: its worker reports to nobody.
    fn look_again(&self) {
        let installs = self.welcome.active && self.welcome.install.is_running();
        if (installs || self.job.is_some()) && !self.looking.replace(true) {
            let looking = Rc::clone(&self.looking);
            (self.services.after)(
                tessera_ui::integration::INTEGRATION_POLL_INTERVAL,
                Box::new(move || looking.set(false)),
            );
        }
    }
}
