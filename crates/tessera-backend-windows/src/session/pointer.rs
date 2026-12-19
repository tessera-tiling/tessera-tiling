// SPDX-License-Identifier: GPL-3.0-or-later
//! The pointer-position facet: `GetCursorPos`, in the logical space the outputs use.

use tessera_backend::{BackendError, BackendOperation, PointerPosition};
use tessera_core::geometry::Point;

use crate::client::Win32Client;
use crate::session::WindowsUser32Session;

impl<C: Win32Client + 'static> PointerPosition for WindowsUser32Session<C> {
    /// The pointer on the logical desktop of [`crate::types::DesktopLayout`], the frame of the
    /// output that holds it. A pointer on no monitor is an error, never a clamped point.
    fn pointer(&self) -> Result<Point, BackendError> {
        let physical = self
            .client
            .cursor_pos()
            .map_err(|e| e.backend_error(BackendOperation::PointerRead))?;
        self.desktop_layout()?
            .placed()
            .iter()
            .find(|placed| placed.holds(physical))
            .ok_or_else(|| BackendError::malformed("pointer", "the pointer is on no monitor"))?
            .logical_point(physical)
    }
}
