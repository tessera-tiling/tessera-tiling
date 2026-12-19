// SPDX-License-Identifier: GPL-3.0-or-later
//! Foreground window read and focus request.

use tessera_backend::driver::{OperationContext, RereadMutation, drive};
use tessera_backend::facets::{FocusOutcome, WindowFocusRead, WindowFocusRequest};
use tessera_backend::operation::OperationResult;
use tessera_backend::{BackendError, BackendOperation};
use tessera_core::layout::WindowId;

use crate::client::Win32Client;
use crate::session::WindowsUser32Session;
use crate::types::Hwnd;

impl<C: Win32Client + 'static> WindowFocusRead for WindowsUser32Session<C> {
    fn focused(&self) -> Result<Option<WindowId>, BackendError> {
        let fg = self
            .client
            .get_foreground_window()
            .map_err(|e| e.backend_error(BackendOperation::WindowFocusRead))?;
        Ok(fg.map(Hwnd::to_window_id))
    }
}

impl<C: Win32Client + 'static> WindowFocusRequest for WindowsUser32Session<C> {
    fn warp_pointer(
        &self,
        _window: tessera_core::layout::WindowId,
    ) -> Result<
        tessera_backend::OperationResult<tessera_backend::WarpOutcome>,
        tessera_backend::BackendError,
    > {
        Ok(tessera_backend::OperationResult::Unsupported {
            reason: tessera_backend::DiagnosticCode::OperationAbsent,
        })
    }
    fn focus(&self, window: WindowId) -> Result<OperationResult<FocusOutcome>, BackendError> {
        drive(
            RereadMutation::new(|| {
                let hwnd = Hwnd::from_window_id(window);

                // Check if already focused
                if let Ok(Some(current)) = self.client.get_foreground_window()
                    && current == hwnd
                {
                    return Ok(OperationResult::applied(
                        FocusOutcome::NoOp { window },
                        self.clock.as_ref(),
                    ));
                }

                // Request focus change
                match self.client.set_foreground_window(hwnd) {
                    Ok(true) => {}
                    Ok(false) => {
                        return Ok(OperationResult::permission_required());
                    }
                    Err(e) => return self.map_call_error(e),
                }

                // Reread to confirm foreground window
                let confirmed = match self.client.get_foreground_window() {
                    Ok(Some(active)) => active == hwnd,
                    _ => false,
                };

                if confirmed {
                    Ok(OperationResult::applied(
                        FocusOutcome::Executed { window },
                        self.clock.as_ref(),
                    ))
                } else {
                    Ok(OperationResult::unconfirmed())
                }
            }),
            OperationContext::immediate(self.clock.as_ref()),
            |result, _| tessera_backend::Judgment::from(result),
        )
    }
}
