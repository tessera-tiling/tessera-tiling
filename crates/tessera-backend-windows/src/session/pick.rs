// SPDX-License-Identifier: GPL-3.0-or-later
//! Pick by click: begin, cancel and the deadline the session gives up after.

use tessera_backend::{BackendError, BackendOperation, PickDeadline, PickerFacet};

use crate::client::Win32Client;
use crate::session::WindowsUser32Session;

impl<C: Win32Client + 'static> PickerFacet for WindowsUser32Session<C> {
    fn begin_pick(&self) -> Result<(), BackendError> {
        if self.pick.get().is_some() {
            return Ok(());
        }
        // Set before the client starts: its end may be queued before it returns.
        self.pick
            .set(Some(PickDeadline::starting_at(self.clock.now())));
        self.client.begin_pick().map_err(|error| {
            self.pick.set(None);
            error.backend_error(BackendOperation::WindowPick)
        })
    }

    fn cancel_pick(&self) -> Result<(), BackendError> {
        if self.pick.get().is_none() {
            return Ok(());
        }
        // The client reports the end with `PickEnded(None)`, which `events` turns into the cancel.
        self.client
            .cancel_pick()
            .map_err(|error| error.backend_error(BackendOperation::WindowPick))
    }
}
