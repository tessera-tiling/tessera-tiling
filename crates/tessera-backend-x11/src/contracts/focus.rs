// SPDX-License-Identifier: GPL-3.0-or-later
//! The focus facet: activation and the pointer warp.

use super::*;

impl WindowFocusRead for Xfwm4Session {
    fn focused(&self) -> Result<Option<WindowId>, BackendError> {
        ewmh::read_active_window(&self.connection, self.root, &self.atoms)
    }
}

impl WindowFocusRequest for Xfwm4Session {
    fn focus(&self, window: WindowId) -> Result<OperationResult<FocusOutcome>, BackendError> {
        self.drive_reread(|| {
            let mut op = TracedOp::begin(self);
            let raw = raw_window(window)?;
            if self.focused()? == Some(window) {
                return Ok(OperationResult::Applied {
                    observed: FocusOutcome::NoOp { window },
                    at: self.clock.now(),
                });
            }
            // Let Xfwm4 implement ICCCM focus models and modal redirection.
            ewmh::send_client_message(
                &self.connection,
                self.root,
                raw,
                self.atoms.net_active_window,
                [2, x11rb::CURRENT_TIME, 0, 0, 0],
            )?;
            op.record(TraceStage::Reread);
            if self.focused()? == Some(window) {
                return Ok(OperationResult::Applied {
                    observed: FocusOutcome::Executed { window },
                    at: self.clock.now(),
                });
            }
            // Sent but not yet confirmed: the active window read decides it.
            Xfwm4Session::unconfirmed()
        })
    }

    fn warp_pointer(&self, window: WindowId) -> Result<OperationResult<WarpOutcome>, BackendError> {
        self.drive_reread(|| {
            let mut op = TracedOp::begin(self);
            let raw = raw_window(window)?;
            if self.focused()? != Some(window) {
                return Ok(OperationResult::Applied {
                    observed: WarpOutcome::NoOp { window },
                    at: self.clock.now(),
                });
            }
            let pointer = self.query_pointer()?;
            let mut inner = self.inner.borrow_mut();
            let button_held = mouse_filter::buttons_pressed(pointer.mask.into());
            if !inner.mouse.can_warp(button_held, self.clock.now()) {
                return Ok(OperationResult::Applied {
                    observed: WarpOutcome::NoOp { window },
                    at: self.clock.now(),
                });
            }
            let frame = client_frame(&self.connection, self.root, raw, &self.atoms)?
                .ok_or(BackendError::WindowGone { window })?;
            warp_pointer(&self.connection, self.root, frame)?;
            inner.mouse.record_warp(self.clock.now());
            let (center_x, center_y) = calculate_warp_coordinates(frame);
            let pointer = self.query_pointer()?;
            op.record(TraceStage::Reread);
            if (i64::from(pointer.root_x), i64::from(pointer.root_y)) == (center_x, center_y) {
                return Ok(OperationResult::Applied {
                    observed: WarpOutcome::Executed { window },
                    at: self.clock.now(),
                });
            }
            // Sent but not yet confirmed: the pointer read decides it.
            Xfwm4Session::unconfirmed()
        })
    }
}

/// Computes the exact center of a frame in root coordinates.
pub const fn calculate_warp_coordinates(frame: Rect) -> (i64, i64) {
    frame.center()
}

/// Centers the hardware pointer on the specified window frame using X11 `warp_pointer`.
pub fn warp_pointer(
    connection: &RustConnection,
    root: Window,
    frame: Rect,
) -> Result<(), BackendError> {
    let (center_x, center_y) = calculate_warp_coordinates(frame);
    let dst_x = i16::try_from(center_x).map_err(malformed("warp pointer x coordinate"))?;
    let dst_y = i16::try_from(center_y).map_err(malformed("warp pointer y coordinate"))?;

    connection
        .warp_pointer(x11rb::NONE, root, 0, 0, 0, 0, dst_x, dst_y)
        .map_err(protocol_error(
            tessera_backend::BackendOperation::WindowPick,
        ))?
        .check()
        .map_err(protocol_error(
            tessera_backend::BackendOperation::WindowPick,
        ))?;
    connection.flush().map_err(protocol_error(
        tessera_backend::BackendOperation::WindowObserve,
    ))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_backend_test_support::FakeClock;

    #[test]
    fn pointer_warp_calculates_window_center() {
        let frame = Rect::new(-1920, 100, 1920, 1080).unwrap();
        let (center_x, center_y) = calculate_warp_coordinates(frame);
        assert_eq!(center_x, -1920 + 960);
        assert_eq!(center_y, 100 + 540);
    }

    /// `focus` records `Sent → Reread → Final`, stamped by the
    /// injected clock — the stages a harness joins by `OperationId`.
    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn focus_records_dispatched_reread_finalized_with_the_injected_clock() {
        let Some((connection, screen)) = crate::common::connect_or_unrun(
            "focus_records_dispatched_reread_finalized_with_the_injected_clock",
        ) else {
            return;
        };
        let root = connection.setup().roots[screen].root;
        let clock = Arc::new(FakeClock::new());
        let session = Xfwm4Session::for_tests(connection, root, clock.clone(), false);
        let t0 = clock.now();

        // A window nothing focuses: the re-read cannot confirm it.
        let result = session
            .focus(WindowId::new(0xDEAD_BEEF))
            .expect("focus runs");
        assert!(matches!(
            result,
            OperationResult::Partial { observed: None, .. }
        ));

        let trace = session.operation_traces();
        let records = trace.records();
        let stages: Vec<TraceStage> = records.iter().map(|record| record.stage).collect();
        assert_eq!(
            stages,
            [TraceStage::Sent, TraceStage::Reread, TraceStage::Final]
        );
        assert_eq!(records[0].operation_id, OperationId::FIRST);
        // The fake clock never moved, so every stamp is that instant, not
        // a wall-clock read at the call site.
        assert!(records.iter().all(|record| record.at == t0));
    }
}
