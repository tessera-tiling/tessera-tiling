// SPDX-License-Identifier: GPL-3.0-or-later
//! Minimize, maximize and restore, confirmed by rereading the show state.

use tessera_backend::BackendError;
use tessera_backend::driver::{OperationContext, RereadMutation, drive};
use tessera_backend::facets::{RequestStatus, WindowMaximize, WindowMinimize, WindowStateOutcome};
use tessera_backend::operation::OperationResult;
use tessera_core::layout::WindowId;

use crate::client::Win32Client;
use crate::error::Win32CallError;
use crate::session::WindowsUser32Session;
use crate::types::{Hwnd, ShowState};
use tessera_backend::{SessionDriver, WindowSizeLimits, WindowSizeLimitsRead};

impl<C: Win32Client + 'static> WindowsUser32Session<C> {
    /// Runs one `ShowWindow`-style call and reports it applied only when the reread show state
    /// is the wanted one: `ShowWindow` returns the previous visibility, never success.
    fn change_show_state(
        &self,
        window: WindowId,
        want: ShowState,
        call: impl FnOnce(&C, Hwnd) -> Result<(), Win32CallError>,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError> {
        drive(
            RereadMutation::new(|| {
                let hwnd = Hwnd::from_window_id(window);
                let result = self
                    .unless_hung(hwnd, || call(&self.client, hwnd))
                    .and_then(|()| self.client.get_window_show_state(hwnd));
                match result {
                    Err(e) => self.map_call_error(e),
                    Ok(state) if state == want => Ok(OperationResult::applied(
                        WindowStateOutcome {
                            window,
                            status: RequestStatus::Executed,
                        },
                        self.clock.as_ref(),
                    )),
                    Ok(_) => Ok(OperationResult::unconfirmed()),
                }
            }),
            OperationContext::immediate(self.clock.as_ref()),
            |result, _| tessera_backend::Judgment::from(result),
        )
    }
}

impl<C: Win32Client + 'static> WindowMinimize for WindowsUser32Session<C> {
    fn minimize_window(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError> {
        self.change_show_state(window, ShowState::Minimized, |c, h| {
            c.show_window_minimize(h)
        })
    }
}

impl<C: Win32Client + 'static> WindowMaximize for WindowsUser32Session<C> {
    fn unmaximize(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError> {
        self.change_show_state(window, ShowState::Normal, |c, h| c.show_window_restore(h))
    }

    fn maximize_window(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError> {
        self.change_show_state(window, ShowState::Maximized, |c, h| {
            c.show_window_maximize(h)
        })
    }
}

impl<C: Win32Client + 'static> WindowSizeLimitsRead for WindowsUser32Session<C> {
    /// The limits the last snapshot read for `window`: the inventory metadata is the one read
    /// of the message, so the facet costs no second round trip.
    fn size_limits(&self, window: WindowId) -> Result<WindowSizeLimits, BackendError> {
        let metadata = self.window_metadata(window, None)?.unwrap_or_default();
        Ok(WindowSizeLimits {
            minimum: metadata.minimum_size,
            maximum: metadata.maximum_size,
        })
    }
}
