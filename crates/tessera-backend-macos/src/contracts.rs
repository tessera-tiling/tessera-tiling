// SPDX-License-Identifier: GPL-3.0-or-later
//! Neutral `tessera-backend` contract implementations for macOS: the Carbon keymap and the Accessibility geometry mechanism.

use std::cell::Cell;
use std::collections::HashMap;

use crate::client::{AxAttribute, AxClient};
use crate::error::{AxError, map_window_error};
use crate::hotkeys::{KeyboardLayout, SystemHotkey, carbon_chord, is_reserved, layout_character};
use crate::session::MacOsAxSession;
use tessera_backend::capabilities::BackendOperation;
use tessera_backend::confirm::{
    FrameReader, FrameTransport, ObservedFrame, OnReplace, Submission, request_frame,
};
use tessera_backend::facets::BindingOwner;
use tessera_backend::facets::GeometryOutcome;
use tessera_backend::operation::{DiagnosticCode, OperationResult};
use tessera_backend::registry::BackendError;
use tessera_backend::{Judgment, Mechanism, ReadFailure, RequestDecision};
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;

use crate::session::write;
use tessera_backend::facets::{KeyChord, ProtocolKeymap, UnresolvedReason};

/// Carbon keymap implementing [`ProtocolKeymap`] for macOS global shortcuts.
pub struct MacOsKeymap<'a> {
    pub layout: Option<&'a KeyboardLayout>,
    pub system_hotkeys: &'a [SystemHotkey],
}

impl ProtocolKeymap for MacOsKeymap<'_> {
    type Slot = (u32, u32);

    fn is_printable_key(&self, key: &str) -> bool {
        layout_character(key).is_some()
    }

    fn resolve(&self, chord: &KeyChord) -> Result<Self::Slot, UnresolvedReason> {
        carbon_chord(chord, self.layout).map_err(UnresolvedReason::from)
    }

    fn reserved_owner(&self, &(key_code, modifiers): &Self::Slot) -> Option<BindingOwner> {
        is_reserved(self.system_hotkeys, key_code, modifiers).then_some(BindingOwner::System)
    }
}

pub(crate) struct MacOsGeometryStrategy<'a, C: AxClient> {
    pub(crate) session: &'a MacOsAxSession<C>,
    pub(crate) window: WindowId,
    pub(crate) target: Rect,
}

pub(crate) fn result_to_judgment<T>(result: OperationResult<T>) -> Judgment<T> {
    match result {
        OperationResult::Applied { observed, .. } => Judgment::Applied(observed),
        OperationResult::PendingConfirmation { .. } => Judgment::Pending,
        OperationResult::Partial { observed, detail } => Judgment::Partial { observed, detail },
        OperationResult::Denied { reason } => Judgment::Denied(reason),
        OperationResult::Unsupported { reason } => Judgment::Unsupported(reason),
    }
}

impl<C: AxClient> Mechanism for MacOsGeometryStrategy<'_, C> {
    type Sent = Rect;
    type Observed = Rect;
    type Outcome = GeometryOutcome;

    fn request(&mut self) -> Result<RequestDecision<Self::Sent, Self::Outcome>, BackendError> {
        // Mandatory TCC revalidation before write
        if let Some(refusal) = self.session.mutation_refusal() {
            return Ok(RequestDecision::ShortCircuit(result_to_judgment(refusal)));
        }
        let Some(size_settable) = self.session.geometry_writable(self.window)? else {
            return Ok(RequestDecision::ShortCircuit(Judgment::Unsupported(
                DiagnosticCode::OperationAbsent,
            )));
        };

        // The frame held before the write: a reread equal to it means the app has not
        // applied the write yet (`PendingConfirmation`), not that it clamped the request.
        let previous = self
            .session
            .reread_frame(self.window, "read window before write")?;

        // A fixed-size window (`AXSize` not settable) can still be moved: the
        // size is written only when it changes, and a request that needs a new
        // size on such a window is the one that is unsupported.
        if tessera_backend::facets::refuses_fixed_resize(!size_settable, previous, self.target) {
            tessera_backend::trace::log_event_detail(
                crate::adapter::MACOS_SLUG,
                &format_args!(
                    "AX attribute is not settable attr={}",
                    AxAttribute::Size.as_str()
                ),
            );
            return Ok(RequestDecision::ShortCircuit(Judgment::Unsupported(
                DiagnosticCode::OperationAbsent,
            )));
        }

        // The notifications the write causes are not the user's. It disables
        // AXEnhancedUserInterface and writes size -> position -> size, or only the
        // position when the size cannot be written.
        let transport = AxFrameWrite::new(self.session.client.as_ref(), size_settable);
        let submitted = {
            let mut state = write(&self.session.events);
            request_frame(
                &mut state.frames,
                &transport,
                self.window,
                self.target,
                ObservedFrame {
                    frame: previous,
                    extents: None,
                },
                OnReplace::Coalesce,
                self.session.clock.now(),
            )
        };
        match submitted {
            Ok(Submission::Answered(outcome)) => {
                Ok(RequestDecision::ShortCircuit(result_to_judgment(
                    GeometryOutcome::confirm_with(self.session.clock.as_ref(), outcome),
                )))
            }
            Ok(Submission::Unanswered(why)) => {
                Ok(RequestDecision::ShortCircuit(why.into_result().into()))
            }
            Ok(Submission::Send | Submission::Held | Submission::Pending) => {
                Ok(RequestDecision::Continue(previous))
            }
            Err(error) => match transport.refused.take() {
                Some((e, operation)) => {
                    let outcome = self.session.geometry_write_failure(
                        self.window,
                        self.target,
                        previous,
                        e,
                        operation,
                    )?;
                    Ok(RequestDecision::ShortCircuit(result_to_judgment(outcome)))
                }
                None => Err(error),
            },
        }
    }

    fn observe(&mut self, _sent: &Self::Sent) -> Result<Option<Self::Observed>, BackendError> {
        self.session
            .reread_frame(self.window, "reread window")
            .map(Some)
    }
}

/// The AX frame write behind the shared ledger. A refused write keeps its `AxError`, so the
/// request classifies it by what the app did with it.
pub(crate) struct AxFrameWrite<'a, C: AxClient> {
    client: &'a C,
    size_settable: bool,
    refused: Cell<Option<(AxError, BackendOperation)>>,
}

impl<'a, C: AxClient> AxFrameWrite<'a, C> {
    pub(crate) fn new(client: &'a C, size_settable: bool) -> Self {
        Self {
            client,
            size_settable,
            refused: Cell::new(None),
        }
    }
}

impl<C: AxClient> FrameTransport for AxFrameWrite<'_, C> {
    fn send(
        &self,
        window: WindowId,
        target: Rect,
    ) -> Result<tessera_backend::confirm::FrameReply, BackendError> {
        let written = if self.size_settable {
            self.client.write_frame(window, target)
        } else {
            self.client
                .write_origin(window, target.x(), target.y())
                .map_err(|e| (e, BackendOperation::WindowMove))
        };
        written
            .map(|()| tessera_backend::confirm::FrameReply::Sent)
            .map_err(|(e, operation)| {
                let error = map_window_error(window, e, operation, "write_frame");
                self.refused.set(Some((e, operation)));
                error
            })
    }
}

/// The AX frame read behind the shared ledger: a frame AX already reported for the window is
/// taken as read, any other window is read now.
pub(crate) struct AxFrameRead<'a, C: AxClient> {
    pub(crate) client: &'a C,
    pub(crate) arrived: &'a HashMap<WindowId, Rect>,
}

impl<C: AxClient> FrameReader for AxFrameRead<'_, C> {
    fn read(&self, window: WindowId) -> Result<Option<ObservedFrame>, BackendError> {
        let frame = match self.arrived.get(&window) {
            Some(frame) => *frame,
            None => match self.client.window(window) {
                Ok(snapshot) => snapshot.frame,
                Err(e) if matches!(e.failure(), ReadFailure::Gone) => return Ok(None),
                Err(e) => {
                    return Err(map_window_error(
                        window,
                        e,
                        BackendOperation::WindowGeometryRead,
                        "reread window",
                    ));
                }
            },
        };
        Ok(Some(ObservedFrame {
            frame,
            extents: None,
        }))
    }
}
