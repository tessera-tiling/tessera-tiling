// SPDX-License-Identifier: GPL-3.0-or-later
//! Foreground window read and focus request.

use tessera_backend::driver::{OperationContext, RereadMutation, drive};
use tessera_backend::facets::{FocusOutcome, WindowFocusRead, WindowFocusRequest};
use tessera_backend::operation::OperationResult;
use tessera_backend::{BackendError, BackendOperation};
use tessera_core::layout::WindowId;

use crate::client::Win32Client;
use crate::session::WindowsUser32Session;
use crate::types::{Hwnd, ShowState};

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

                let minimized = match self.client.get_window_show_state(hwnd) {
                    Ok(state) => state == ShowState::Minimized,
                    Err(e) => return self.map_call_error(e),
                };
                let before = if minimized {
                    None
                } else {
                    self.client
                        .get_foreground_window()
                        .ok()
                        .flatten()
                        .map(Hwnd::to_window_id)
                };
                let plan = tessera_backend::facets::plan_focus(
                    window,
                    before,
                    minimized,
                    tessera_backend::facets::RestoreFailurePolicy::Refuse,
                );
                if matches!(plan, tessera_backend::facets::FocusPlan::NoOp { .. }) {
                    return Ok(plan.result(None, None, self.clock.as_ref()));
                }

                let mut placement = None;
                if matches!(
                    plan,
                    tessera_backend::facets::FocusPlan::RestoreThenFocus { .. }
                ) {
                    let state = match self
                        .unless_hung(hwnd, || self.client.show_window_restore(hwnd))
                        .and_then(|()| self.client.get_window_show_state(hwnd))
                    {
                        Ok(state) => state,
                        Err(e) => return self.map_call_error(e),
                    };
                    let restored = Some(state != ShowState::Minimized);
                    if !plan.should_request_focus_after_restore(restored) {
                        return Ok(plan.result(None, restored, self.clock.as_ref()));
                    }
                    placement = Some(state);
                    // The restore can activate the window and recover its maximized placement.
                    if self.client.get_foreground_window().ok().flatten() == Some(hwnd) {
                        return Ok(plan.result(Some(window), restored, self.clock.as_ref()));
                    }
                }

                match self.client.set_foreground_window(hwnd) {
                    Ok(true) => {}
                    Ok(false) => {
                        return Ok(OperationResult::from_refusal(
                            tessera_backend::OperationRefusal::PermissionRequired,
                        ));
                    }
                    Err(e) => return self.map_call_error(e),
                }

                let after = self
                    .client
                    .get_foreground_window()
                    .ok()
                    .flatten()
                    .map(Hwnd::to_window_id);
                if after != Some(window) {
                    return Ok(OperationResult::unconfirmed());
                }
                let restored = if let Some(expected) = placement {
                    match self.client.get_window_show_state(hwnd) {
                        Ok(state) => Some(state == expected),
                        Err(e) => return self.map_call_error(e),
                    }
                } else {
                    None
                };
                Ok(plan.result(after, restored, self.clock.as_ref()))
            }),
            OperationContext::immediate(self.clock.as_ref()),
            |result, _| tessera_backend::Judgment::from(result),
        )
    }
}
