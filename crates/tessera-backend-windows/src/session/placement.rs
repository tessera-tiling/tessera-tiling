// SPDX-License-Identifier: GPL-3.0-or-later
//! Window placement over `SetWindowPos`.

use tessera_backend::BackendError;
use tessera_backend::driver::{OperationContext, drive};
use tessera_backend::facets::{GeometryOutcome, GeometryRequest};
use tessera_backend::operation::OperationResult;
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;

use crate::client::Win32Client;
use crate::contracts::WindowsGeometryMutation;
use crate::session::WindowsUser32Session;

impl<C: Win32Client + 'static> GeometryRequest for WindowsUser32Session<C> {
    fn request(
        &self,
        window: WindowId,
        target: Rect,
    ) -> Result<OperationResult<GeometryOutcome>, BackendError> {
        drive(
            WindowsGeometryMutation::new(self, window, target),
            OperationContext::immediate(self.clock.as_ref()),
            |_, observed| match observed {
                Some(observed) => {
                    GeometryOutcome::classify(window, target, observed.effective, observed.previous)
                        .into_judgment()
                }
                None => tessera_backend::Judgment::Unconfirmed,
            },
        )
    }
}
