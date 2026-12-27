// SPDX-License-Identifier: GPL-3.0-or-later
//! Drives frame settlement in direct IPC tests without consuming their event queue.

use std::cell::Cell;
use tessera_backend::confirm::{
    FrameReader, FrameReply, FrameRequest, FrameRequestLedger, FrameTransport, ObservedFrame,
    OnReplace, Signal, settle_pending, submit_frame,
};
use tessera_backend::facets::GeometryOutcome;

use super::*;

struct Exchange {
    reply: FrameReply,
    observed: Cell<Option<Rect>>,
}

impl FrameTransport for Exchange {
    fn send(&self, _: WindowId, _: Rect) -> Result<FrameReply, BackendError> {
        Ok(self.reply)
    }
}

impl FrameReader for Exchange {
    fn read(&self, _: WindowId) -> Result<Option<ObservedFrame>, BackendError> {
        Ok(self.observed.get().map(|frame| ObservedFrame {
            frame,
            extents: None,
        }))
    }
}

/// Submits a real IPC request and drives its ledger until the observed frame settles.
///
/// # Errors
/// The IPC exchange or its reply decoding failed.
pub fn submit_and_observe_geometry<C: BridgeMutationTransport>(
    client: &mut C,
    epoch: u64,
    operation_id: OperationId,
    window: WindowId,
    target: Rect,
) -> Result<OperationResult<GeometryOutcome>, C::Error> {
    let clock = client.clock();
    let timings = client.timings();
    let before = client.previous_frame(window).map(|frame| ObservedFrame {
        frame,
        extents: None,
    });
    let response = client.send_command(
        epoch,
        operation_id,
        BridgeCommand::SetGeometry { window, target },
    );
    let now = clock.now();
    let result = response
        .and_then(|response| decode_frame_reply(client, response, now))
        .map(|reply| {
            let first = match reply {
                FrameReply::Accepted {
                    frame: Some(frame), ..
                } => frame,
                FrameReply::Accepted { frame: None, .. } => {
                    return OperationResult::PendingConfirmation {
                        operation_id,
                        deadline: now + timings.frame_settle,
                    };
                }
                FrameReply::Unanswered(why) => return why.into_result(),
                FrameReply::Sent => unreachable!("a bridge supplies a reply"),
            };
            let mut ledger = FrameRequestLedger::new(timings, timings.frame_settle)
                .with_provisional_first_read();
            let exchange = Exchange {
                reply,
                observed: Cell::new(Some(first)),
            };
            let request = FrameRequest {
                requested: target,
                target,
                before,
                on_replace: OnReplace::Confirm,
            };
            submit_frame(&mut ledger, &exchange, window, request, now)
                .expect("the captured reply is readable");
            let mut now = now;
            let mut signal = None;
            let mut signalled_at = None;
            loop {
                let outcomes = settle_pending(
                    &mut ledger,
                    &exchange,
                    &exchange,
                    &Signal,
                    signal.as_slice(),
                    now,
                )
                .expect("test reads the captured frame");
                if let Some(outcome) = outcomes.into_iter().next() {
                    client.record_frame(window, outcome.effective);
                    return GeometryOutcome::confirm_with(
                        &*clock,
                        outcome.with_times(signalled_at, Some(clock.trace_now())),
                    );
                }
                let Some(deadline) = ledger.next_deadline(now) else {
                    return OperationResult::unconfirmed();
                };
                loop {
                    match client.next_signal(deadline) {
                        Some(BridgeSignal::Frame {
                            window: changed,
                            frame,
                        }) if changed == window => {
                            exchange.observed.set(Some(frame));
                            signalled_at = Some(clock.trace_now());
                            signal = Some(window);
                            now = clock.now();
                            break;
                        }
                        Some(_) if clock.now() < deadline => {}
                        _ => {
                            signal = None;
                            now = deadline;
                            break;
                        }
                    }
                }
            }
        });
    client.end_watch();
    result
}
