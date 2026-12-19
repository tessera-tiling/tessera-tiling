// SPDX-License-Identifier: GPL-3.0-or-later
//! The geometry controller: the X side of the shared confirmation engine.
//!
//! The rules about a frame request (replacement, hold, drag, refusal, own-frame attribution)
//! live in [`FrameRequestLedger`]; this module only sends a `_NET_MOVERESIZE_WINDOW`, reads a
//! frame and hands both to the engine.

use super::*;
use crate::session::driver::{SETTLE_DEADLINE, frame_request_context};
use tessera_backend::OperationResult;
use tessera_backend::confirm::{
    FrameReader, FrameRequestLedger, FrameTransport, ObservedFrame, OnReplace, Reread, Submission,
    request_frame, settle_pending,
};
use tessera_backend::driver::{Judgment, Mechanism, RequestDecision, drive};
use tessera_backend::timing::BackendTimings;

/// The X connection, root and atoms: constants of a session, borrowed
/// together so a request does not thread them one by one.
#[derive(Clone, Copy)]
pub struct XSession<'a> {
    pub connection: &'a RustConnection,
    pub root: Window,
    pub atoms: &'a crate::xfwm4::ewmh::Atoms,
}

impl FrameTransport for XSession<'_> {
    fn send(&self, window: WindowId, target: Rect) -> Result<(), BackendError> {
        send_frame(*self, crate::client::raw_window(window)?, target)
    }
}

impl FrameReader for XSession<'_> {
    fn read(&self, window: WindowId) -> Result<Option<ObservedFrame>, BackendError> {
        let Ok(raw) = crate::client::raw_window(window) else {
            return Ok(None);
        };
        crate::xfwm4::ewmh::client_frame_shape(
            self.connection,
            self.connection,
            self.root,
            raw,
            self.atoms,
        )
        .map(|read| {
            read.map(|(frame, shape)| ObservedFrame {
                frame,
                extents: shape.client_side,
            })
        })
    }
}

/// Every drain reads each request in flight: the X loop wakes on events and deadlines, never
/// on a poll interval of its own.
const EVERY_ROUND: Reread = Reread {
    interval: Duration::ZERO,
};

/// The frame requests of one session, over the shared ledger.
pub struct GeometryController {
    ledger: FrameRequestLedger,
}

impl Default for GeometryController {
    fn default() -> Self {
        Self {
            ledger: FrameRequestLedger::new(BackendTimings::DEFAULT, SETTLE_DEADLINE),
        }
    }
}

/// Encodes the `NorthWestGravity` request that places the tiled frame of a
/// client shaped like `shape` at `target`.
///
/// A client-side-decorated window (`_GTK_FRAME_EXTENTS`) is sent an origin
/// and a size that include its invisible shadow margins, so its visible edges
/// land on `target` as they do under xfwm4-4.20.0's own tiling
/// (`src/client.c:3299-3302`).
pub fn encode_frame_request(
    target: Rect,
    shape: crate::xfwm4::ewmh::FrameShape,
) -> Result<ConfigureWindowAux, BackendError> {
    match shape.request(target) {
        Some((x, y, width, height)) => Ok(ConfigureWindowAux::new()
            .x(x)
            .y(y)
            .width(width)
            .height(height)),
        None => Err(BackendError::malformed(
            "requested frame",
            "frame is smaller than its decorations",
        )),
    }
}

impl GeometryController {
    /// The window is gone: its request, refusal and client notes go with it.
    pub fn clear_window(&mut self, window: WindowId) {
        self.ledger.forget(window);
    }

    /// True when `window` changing to `frame` at `now` answers Tessera's own request.
    #[must_use]
    pub fn is_own_change(&self, window: WindowId, frame: Rect, now: Instant) -> bool {
        self.ledger.is_own_change(window, frame, now)
    }

    /// Records that `window` has transitioned out of fullscreen at `now`.
    pub fn on_left_fullscreen(&mut self, window: WindowId, now: Instant) {
        self.ledger.left_fullscreen(window, now);
    }

    /// The window the user drags now, or none: it is never repositioned.
    pub fn set_dragged(&mut self, held: Option<WindowId>) {
        self.ledger.set_dragged(held);
    }

    /// Notifies the controller that an extents property changed for `window`.
    pub fn on_extents_changed(
        &mut self,
        connection: &RustConnection,
        window: Window,
        id: WindowId,
        atoms: &crate::xfwm4::ewmh::Atoms,
        now: Instant,
    ) {
        if let Ok(shape) = crate::xfwm4::ewmh::read_frame_shape(connection, window, atoms) {
            self.ledger.extents_changed(id, shape.client_side, now);
        }
    }

    /// Drops the remembered rejection of an earlier mismatch without cancelling a request in
    /// flight. Called when client properties change, for example `_NET_WM_STATE` on unmaximize.
    pub fn forget_rejection(&mut self, window: WindowId) {
        self.ledger.forget_refusal(window);
    }

    /// Warps the pointer to `frame` on an explicit connection, after validating `window`.
    #[doc(hidden)]
    pub fn warp_pointer_with_connection(
        &self,
        connection: &RustConnection,
        root: Window,
        window: WindowId,
        frame: Rect,
    ) -> Result<(), BackendError> {
        crate::client::raw_window(window)?;
        crate::contracts::focus::warp_pointer(connection, root, frame)
    }
    /// Sends `target` and answers `PendingConfirmation`: nothing waits for the window
    /// manager; the confirmation is a later `settle` (driven by the `PropertyNotify` that wakes
    /// the loop, or a re-read at the deadline). A request replaced before its answer is still
    /// confirmed once.
    pub fn request_with_atoms(
        &mut self,
        session: XSession<'_>,
        window: Window,
        id: WindowId,
        target: Rect,
        clock: &dyn Clock,
        operation_id: OperationId,
    ) -> Result<OperationResult<GeometryOutcome>, BackendError> {
        debug_assert_eq!(u64::from(window), id.raw(), "`window` is the raw id");
        let submitted = clock.now();
        drive(
            FrameRequest {
                ledger: &mut self.ledger,
                session,
                id,
                target,
                submitted,
            },
            frame_request_context(operation_id, submitted, clock),
            |_, _| Judgment::Pending,
        )
    }

    /// Submits a request whose completion arrives as an event: `Some` when it is answered
    /// without a send (`Suppressed`, or `Applied` because the window is already there).
    pub fn submit(
        &mut self,
        session: XSession<'_>,
        window: Window,
        id: WindowId,
        target: Rect,
        now: Instant,
    ) -> Result<Option<GeometryOutcome>, BackendError> {
        debug_assert_eq!(u64::from(window), id.raw(), "`window` is the raw id");
        let seen = read_seen(session, id)?;
        Ok(
            match request_frame(
                &mut self.ledger,
                &session,
                id,
                target,
                seen,
                OnReplace::Coalesce,
                now,
            )? {
                Submission::Answered(outcome) => Some(outcome),
                Submission::Send | Submission::Held | Submission::Pending => None,
            },
        )
    }

    /// One observation per pending client per drain; never sleeps or retries in a loop. A
    /// request is settled once, in the order asked.
    pub fn settle(
        &mut self,
        connection: &RustConnection,
        root: Window,
        atoms: &crate::xfwm4::ewmh::Atoms,
        now: Instant,
    ) -> Result<Vec<GeometryOutcome>, BackendError> {
        let session = XSession {
            connection,
            root,
            atoms,
        };
        settle_pending(&mut self.ledger, &session, &session, &EVERY_ROUND, &[], now)
    }

    /// When the oldest request in flight reaches the settle deadline, or a held request its
    /// grace limit, so the drain at that instant reports or sends it even if no event arrived.
    pub fn next_deadline(&self, now: Instant) -> Option<Instant> {
        self.ledger.next_deadline(now)
    }

    pub fn is_pending(&self, window: WindowId) -> bool {
        self.ledger.is_pending(window)
    }

    #[must_use]
    pub fn is_held(&self, window: WindowId) -> bool {
        self.ledger.is_held(window)
    }
}

/// The frame `window` has now; a window that is gone is [`BackendError::WindowGone`].
fn read_seen(session: XSession<'_>, id: WindowId) -> Result<ObservedFrame, BackendError> {
    session
        .read(id)?
        .ok_or(BackendError::WindowGone { window: id })
}

/// One frame request as a driven operation: the send is the request step, and
/// the window manager's answer arrives later through `settle`.
struct FrameRequest<'a> {
    ledger: &'a mut FrameRequestLedger,
    session: XSession<'a>,
    id: WindowId,
    target: Rect,
    submitted: Instant,
}

impl Mechanism for FrameRequest<'_> {
    type Sent = ();
    type Observed = ();
    type Outcome = GeometryOutcome;

    fn request(&mut self) -> Result<RequestDecision<(), GeometryOutcome>, BackendError> {
        let seen = read_seen(self.session, self.id)?;
        let submission = request_frame(
            self.ledger,
            &self.session,
            self.id,
            self.target,
            seen,
            OnReplace::Confirm,
            self.submitted,
        )?;
        Ok(match submission {
            Submission::Answered(outcome) if outcome.status == GeometryStatus::Suppressed => {
                RequestDecision::ShortCircuit(Judgment::Partial {
                    observed: Some(outcome),
                    detail: tessera_backend::DiagnosticCode::IncompleteObservation,
                })
            }
            Submission::Answered(outcome) => {
                RequestDecision::ShortCircuit(Judgment::Applied(outcome))
            }
            Submission::Send | Submission::Held | Submission::Pending => {
                RequestDecision::Continue(())
            }
        })
    }

    fn observe(&mut self, _sent: &()) -> Result<Option<()>, BackendError> {
        Ok(None)
    }
}

fn send_frame(session: XSession<'_>, window: Window, target: Rect) -> Result<(), BackendError> {
    let XSession {
        connection,
        root,
        atoms,
    } = session;
    let encoded = encode_frame_request(
        target,
        crate::xfwm4::ewmh::read_frame_shape(connection, window, atoms)?,
    )?;
    // NorthWestGravity, x/y/w/h present, source indication pager.
    crate::xfwm4::ewmh::send_client_message(
        connection,
        root,
        window,
        atoms.net_moveresize_window,
        [
            1 | 0xf00 | (2 << 12),
            encoded.x.unwrap_or(target.x()) as u32,
            encoded.y.unwrap_or(target.y()) as u32,
            encoded.width.unwrap_or(1),
            encoded.height.unwrap_or(1),
        ],
    )
}
