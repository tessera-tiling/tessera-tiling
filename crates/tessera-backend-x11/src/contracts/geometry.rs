// SPDX-License-Identifier: GPL-3.0-or-later
//! The geometry facet: frame requests through the controller.

use super::*;
use tessera_backend::OperationResult;
use tessera_backend::facets::WindowStateOutcome;

pub(crate) fn client_frame(
    connection: &RustConnection,
    root: Window,
    client: Window,
    atoms: &Atoms,
) -> Result<Option<Rect>, BackendError> {
    ewmh::client_frame(connection, connection, root, client, atoms)
}

impl Xfwm4Session {
    fn x_session(&self) -> controller::XSession<'_> {
        controller::XSession {
            connection: &self.connection,
            root: self.root,
            atoms: &self.atoms,
        }
    }
}

impl GeometrySubmit for Xfwm4Session {
    fn submit(&self, window: WindowId, target: Rect) -> Result<(), BackendError> {
        let raw = raw_window(window)?;
        let mut inner = self.inner.borrow_mut();
        // A window the user drags is answered `Suppressed`, never repositioned.
        let held = inner.drag.held_window();
        inner.controller.set_dragged(held);
        let outcome =
            inner
                .controller
                .submit(self.x_session(), raw, window, target, self.clock.now())?;
        if let Some(outcome) = outcome {
            inner.keep_events([BackendEvent::GeometryReconciled(outcome)]);
        }
        Ok(())
    }
}

impl GeometryRequest for Xfwm4Session {
    /// Sends the frame and answers `PendingConfirmation` without waiting: the
    /// window manager's answer is read by the loop's next settle and arrives
    /// as a `GeometryReconciled` event. A frame already at the target is
    /// `Applied` without a write.
    fn request(
        &self,
        window: WindowId,
        target: Rect,
    ) -> Result<OperationResult<GeometryOutcome>, BackendError> {
        let op = TracedOp::begin(self);
        let raw = raw_window(window)?;
        let mut inner = self.inner.borrow_mut();
        let held = inner.drag.held_window();
        inner.controller.set_dragged(held);
        inner.controller.request_with_atoms(
            self.x_session(),
            raw,
            window,
            target,
            self.clock.as_ref(),
            op.id,
        )
    }
}

impl WindowMaximize for Xfwm4Session {
    /// Removes both maximized states through the EWMH `_NET_WM_STATE` client
    /// message (action 0); a window that is not maximized costs one read and
    /// no message.
    fn unmaximize(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError> {
        let _op = TracedOp::begin(self);
        let raw = raw_window(window)?;
        let sent = ewmh::clear_maximized(&self.connection, self.root, raw, &self.atoms)?;
        if !sent {
            return self.window_state_noop(window);
        }
        // Sent but not yet confirmed: the state change arrives as a later event.
        Xfwm4Session::unconfirmed()
    }

    /// Maximizes both directions through the EWMH client message: an ADD of
    /// both atoms, or a TOGGLE of the missing one for a window maximized in a
    /// single direction (`ewmh::request_maximized`); Xfwm4 4.20.0 handles both
    /// state atoms.
    fn maximize_window(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError> {
        let _op = TracedOp::begin(self);
        let raw = raw_window(window)?;
        let sent = ewmh::request_maximized(&self.connection, self.root, raw, &self.atoms)?;
        if !sent {
            return self.window_state_noop(window);
        }
        Xfwm4Session::unconfirmed()
    }
}

impl tessera_backend::facets::WindowFullscreen for Xfwm4Session {
    /// Places `window` in, or takes it out of, real OS fullscreen through the
    /// EWMH `_NET_WM_STATE_FULLSCREEN` client message (`ewmh::request_fullscreen` /
    /// `ewmh::clear_fullscreen`); the window manager's answer arrives as a later
    /// event, so a sent request is `unconfirmed` and an already-correct state is
    /// a `NoOp`. This is the native operation behind the advertised
    /// `BackendOperation::WindowFullscreen` on xfwm4.
    fn set_fullscreen(
        &self,
        window: WindowId,
        fullscreen: bool,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError> {
        let _op = TracedOp::begin(self);
        let raw = raw_window(window)?;
        let sent = if fullscreen {
            ewmh::request_fullscreen(&self.connection, self.root, raw, &self.atoms)?
        } else {
            ewmh::clear_fullscreen(&self.connection, self.root, raw, &self.atoms)?
        };
        if !sent {
            return self.window_state_noop(window);
        }
        // Sent but not yet confirmed: the state change arrives as a later event.
        Xfwm4Session::unconfirmed()
    }
}

impl WindowMinimize for Xfwm4Session {
    /// ICCCM 4.1.4: asks Xfwm4 to iconify the window; completion is the
    /// window manager's `WM_STATE`/`_NET_WM_STATE_HIDDEN` change, observed later.
    fn minimize_window(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError> {
        let _op = TracedOp::begin(self);
        let raw = raw_window(window)?;
        // Check if already iconic before sending.
        let state = ewmh::read_window_state(&self.connection, raw, &self.atoms, None)?;
        if state.iconic.is_known_true() {
            return self.window_state_noop(window);
        }
        ewmh::send_dispatch(
            &self.connection,
            ewmh::change_state_dispatch(self.root, raw, self.atoms.wm_change_state),
        )?;
        Xfwm4Session::unconfirmed()
    }
}

#[cfg(test)]
mod trace_tests {
    use super::*;
    use tessera_backend_test_support::FakeClock;
    fn session_with_fake_clock(test: &str) -> Option<Xfwm4Session> {
        let (connection, screen) = crate::common::connect_or_unrun(test)?;
        let root = connection.setup().roots[screen].root;
        Some(Xfwm4Session::for_tests(
            connection,
            root,
            Arc::new(FakeClock::new()),
            true,
        ))
    }

    fn create_window(session: &Xfwm4Session) -> WindowId {
        let window = session.connection.generate_id().expect("window id");
        session
            .connection
            .create_window(
                x11rb::COPY_DEPTH_FROM_PARENT,
                window,
                session.root,
                0,
                0,
                100,
                100,
                0,
                x11rb::protocol::xproto::WindowClass::INPUT_OUTPUT,
                x11rb::COPY_FROM_PARENT,
                &x11rb::protocol::xproto::CreateWindowAux::new(),
            )
            .expect("create window");
        session.connection.flush().expect("flush");
        WindowId::new(u64::from(window))
    }

    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn minimize_maximize_unmaximize_record_deterministic_traces() {
        let Some(session) =
            session_with_fake_clock("minimize_maximize_unmaximize_record_deterministic_traces")
        else {
            return;
        };
        let window = create_window(&session);

        session.minimize_window(window).expect("minimize");
        session.maximize_window(window).expect("maximize");
        session.unmaximize(window).expect("unmaximize");

        let traces = session.operation_traces();
        let records = traces.records();
        assert_eq!(
            records.len(),
            6,
            "expected 3 operations × 2 stages: {records:?}"
        );
        for pair in records.chunks(2) {
            assert_eq!(pair[0].stage, TraceStage::Sent);
            assert_eq!(pair[1].stage, TraceStage::Final);
            assert_eq!(pair[0].operation_id, pair[1].operation_id);
        }
        // Deterministic: FakeClock never moves, so every stamp is identical.
        let first_at = records[0].at;
        assert!(records.iter().all(|r| r.at == first_at));
    }

    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn geometry_request_records_deterministic_trace() {
        let Some(session) = session_with_fake_clock("geometry_request_records_deterministic_trace")
        else {
            return;
        };
        let window = create_window(&session);
        let target = Rect::new(50, 50, 200, 200).expect("rect");

        let _ = session.request(window, target);

        let traces = session.operation_traces();
        let records = traces.records();
        assert_eq!(
            records.len(),
            2,
            "expected 1 operation × 2 stages: {records:?}"
        );
        assert_eq!(records[0].stage, TraceStage::Sent);
        assert_eq!(records[1].stage, TraceStage::Final);
        assert_eq!(records[0].operation_id, records[1].operation_id);
        assert_eq!(records[0].at, records[1].at);
    }

    /// A failure after dispatch still leaves its `Sent → Final`
    /// trail: failures are when the trail matters.
    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn failing_state_requests_still_record_dispatched_and_finalized() {
        let Some(session) =
            session_with_fake_clock("failing_state_requests_still_record_dispatched_and_finalized")
        else {
            return;
        };
        // An id beyond u32 is no X11 window: `raw_window` rejects it.
        let gone = WindowId::new(u64::MAX);

        assert!(session.unmaximize(gone).is_err());
        assert!(session.maximize_window(gone).is_err());
        assert!(session.minimize_window(gone).is_err());

        let traces = session.operation_traces();
        let records = traces.records();
        assert_eq!(
            records.len(),
            6,
            "expected 3 failed operations × 2 stages: {records:?}"
        );
        for pair in records.chunks(2) {
            assert_eq!(pair[0].stage, TraceStage::Sent);
            assert_eq!(pair[1].stage, TraceStage::Final);
            assert_eq!(pair[0].operation_id, pair[1].operation_id);
        }
    }
}
