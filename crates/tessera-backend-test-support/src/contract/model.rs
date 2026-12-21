// SPDX-License-Identifier: GPL-3.0-or-later
//! Cases for the shared error, capability, eligibility and focus rules.
//!
//! Each checker returns one tagged entry per broken invariant, like the facet cases.
//! [`super::conformance::run`] applies every one of them to every backend as a
//! [`super::conformance::Check`]: `capabilities.derived`, `errors.classified` and `focus.noop`
//! read the opened session, its declaration and its fixture; the rest read the shared mechanism
//! the harness hands in (events, link, timings, eligibility facts). The reference doubles prove
//! each against a lying implementation.

use super::ContractFixture;
use tessera_backend::FocusOutcome;
use tessera_backend::WindowId;
use tessera_backend::capabilities::OperationSet;
use tessera_backend::facets::{GeometryRequest, Snapshot, WindowFocusRead, WindowFocusRequest};
use tessera_backend::operation::{OperationResult, SystemClock};
use tessera_backend::registry::{BackendError, BackendFactory, SessionDriver};
use tessera_backend::{Classify, ErrorClass};
use tessera_core::rules::{Eligibility, ManageabilityFacts};

use super::session::{Timeline, settle};

/// `capabilities.derived`: the operations the probe declares are exactly the ones the facet
/// table derives from the facets the opened session hands out.
///
/// # Errors
/// The session could not be opened.
pub fn derived_capability_violations(
    factory: &dyn BackendFactory,
) -> Result<Vec<String>, BackendError> {
    let probe = factory.probe();
    let driver = factory.open(&probe)?;
    Ok(derived_capability_violations_of(
        probe.operations(),
        driver.as_ref(),
    ))
}

/// [`derived_capability_violations`] for a declared set and an open driver.
pub fn derived_capability_violations_of(
    declared: OperationSet,
    driver: &dyn SessionDriver,
) -> Vec<String> {
    let derived = OperationSet::served_by(driver);
    tessera_backend::capabilities::BackendOperation::ALL
        .into_iter()
        .filter_map(
            |operation| match (declared.contains(operation), derived.contains(operation)) {
                (true, false) => Some(format!(
                    "capabilities.derived: {}.declared-not-derived",
                    operation.as_str()
                )),
                (false, true) => Some(format!(
                    "capabilities.derived: {}.derived-not-declared",
                    operation.as_str()
                )),
                _ => None,
            },
        )
        .collect()
}

/// `errors.classified`: a request on a vanished window fails as a transient error (the target
/// changed under the caller), whatever platform call refused it, so a retry decision never reads
/// text.
pub fn classified_error_violations(
    focus: Option<&dyn WindowFocusRequest>,
    geometry: Option<&dyn GeometryRequest>,
    fixture: &ContractFixture,
) -> Vec<String> {
    let mut found = Vec::new();
    let mut check = |rule: &str, error: Option<BackendError>| {
        if let Some(error) = error
            && error.class() != ErrorClass::Transient
        {
            found.push(format!(
                "errors.classified: {rule}.vanished-window-is-{:?}",
                error.class()
            ));
        }
    };
    if let Some(focus) = focus {
        check("focus", focus.focus(fixture.gone_window).err());
    }
    if let Some(geometry) = geometry {
        check(
            "geometry",
            geometry
                .request(fixture.gone_window, super::rect(0, 0, 100, 100))
                .err(),
        );
    }
    found
}

/// `inventory.eligibility`: every window a snapshot lists is manageable under the facts the
/// adapter read for it. A listed modal window that holds its application's input is the one
/// exception: the inventory lists every observed window, and the snapshot's modal flag is the
/// adapter's reported unmanaged reason, so the core verdict leaving it unmanaged is legitimate.
pub fn inventory_eligibility_violations(
    snapshot: &Snapshot,
    facts: impl Fn(WindowId) -> ManageabilityFacts,
) -> Vec<String> {
    snapshot
        .windows
        .iter()
        .filter_map(|info| {
            let eligibility = facts(info.window).eligibility();
            if info.state.modal.is_known_true() && matches!(eligibility, Eligibility::Ineligible(_))
            {
                return None;
            }
            match eligibility {
                Eligibility::Manageable => None,
                Eligibility::Ineligible(reason) => Some(format!(
                    "inventory.eligibility: window {} is listed but ineligible ({})",
                    info.window.raw(),
                    reason.as_str()
                )),
                Eligibility::Undecided => Some(format!(
                    "inventory.eligibility: window {} is listed with an undecided title",
                    info.window.raw()
                )),
            }
        })
        .collect()
}

/// `focus.noop`: focusing the window that already owns focus changes nothing and says so, on
/// every backend.
pub fn focus_noop_violations(
    request: &dyn WindowFocusRequest,
    read: &dyn WindowFocusRead,
    fixture: &ContractFixture,
) -> Vec<String> {
    focus_noop_violations_on(&SystemClock, request, read, fixture)
}

pub(super) fn focus_noop_violations_on(
    timeline: &dyn Timeline,
    request: &dyn WindowFocusRequest,
    read: &dyn WindowFocusRead,
    fixture: &ContractFixture,
) -> Vec<String> {
    let mut found = Vec::new();
    if request.focus(fixture.window).is_err()
        || !settle(timeline, || read.focused() == Ok(Some(fixture.window)))
    {
        found.push("focus.noop.focus-not-observed".to_owned());
        return found;
    }
    match request.focus(fixture.window) {
        Ok(OperationResult::Applied {
            observed: FocusOutcome::NoOp { .. },
            ..
        }) => {}
        Ok(OperationResult::Applied {
            observed: FocusOutcome::Executed { .. },
            ..
        }) => found.push("focus.noop.reported-executed".to_owned()),
        other => found.push(format!("focus.noop.unexpected-answer: {other:?}")),
    }
    found
}

fn appeared(id: u64) -> tessera_backend::BackendEvent {
    tessera_backend::BackendEvent::WindowAppeared(WindowId::new(id))
}

fn loss_leads(
    events: &[tessera_backend::BackendEvent],
    reason: tessera_backend::events::SessionInvalidation,
) -> bool {
    matches!(
        events.first(),
        Some(tessera_backend::BackendEvent::SessionInvalidated { reason: first, .. }) if *first == reason
    )
}

/// `events.order`: events leave the pipeline in the order they arrived, once.
pub fn events_order_violations(pipeline: &tessera_backend::pipeline::EventPipeline) -> Vec<String> {
    let mut found = Vec::new();
    pipeline.push(appeared(1));
    pipeline.push(appeared(2));
    if pipeline.drain() != [appeared(1), appeared(2)] {
        found.push("events.order.not-in-arrival-order".to_owned());
    }
    if !pipeline.drain().is_empty() {
        found.push("events.order.delivered-twice".to_owned());
    }
    found
}

/// `events.loss`: a number out of order is reported, its event is dropped, and the loss leads the
/// next drain and gates mutations until a snapshot is read after it.
pub fn events_loss_violations(pipeline: &tessera_backend::pipeline::EventPipeline) -> Vec<String> {
    use tessera_backend::events::SessionInvalidation::EventLoss;
    let mut found = Vec::new();
    if pipeline.push_sequenced(1, appeared(1)).is_err()
        || pipeline.push_sequenced(3, appeared(3)).is_ok()
    {
        found.push("events.loss.gap-not-reported".to_owned());
    }
    if pipeline.mutations_allowed() {
        found.push("events.loss.mutations-not-gated".to_owned());
    }
    let drained = pipeline.drain();
    if !drained.iter().any(|event| {
        matches!(
            event,
            tessera_backend::BackendEvent::SessionInvalidated {
                reason: EventLoss,
                ..
            }
        )
    }) {
        found.push("events.loss.loss-not-delivered".to_owned());
    }
    if drained.contains(&appeared(3)) {
        found.push("events.loss.out-of-order-event-delivered".to_owned());
    }
    pipeline.snapshot_read();
    if !pipeline.mutations_allowed() {
        found.push("events.loss.mutations-not-released-by-snapshot".to_owned());
    }
    found
}

/// `session.restart`: a restart is a new epoch, a leading `SessionRestarted`, and a gate on
/// mutations until a snapshot is read.
pub fn session_restart_violations(
    pipeline: &tessera_backend::pipeline::EventPipeline,
) -> Vec<String> {
    use tessera_backend::events::SessionInvalidation::SessionRestarted;
    let mut found = Vec::new();
    let before = pipeline.epoch();
    pipeline.restart();
    if pipeline.epoch() <= before {
        found.push("session.restart.epoch-not-advanced".to_owned());
    }
    if pipeline.mutations_allowed() {
        found.push("session.restart.mutations-not-gated".to_owned());
    }
    if !loss_leads(&pipeline.drain(), SessionRestarted) {
        found.push("session.restart.not-announced".to_owned());
    }
    found
}

/// `session.reconnect`: a link that fails as often as the policy's threshold waits its backoff
/// before the next attempt and is up again, with a fresh failure count, once the peer answers.
pub fn session_reconnect_violations(
    clock: &dyn tessera_backend::operation::Clock,
    policy: tessera_core::backoff::BackoffPolicy,
) -> Vec<String> {
    use tessera_backend::link::{IntegrationLink, LinkState};
    let mut found = Vec::new();
    let now = clock.now();
    let mut link = IntegrationLink::new(policy);
    for _ in 0..policy.threshold.max(1) {
        link.failed(now);
    }
    if link.may_attempt(now) && policy.base > std::time::Duration::ZERO {
        found.push("session.reconnect.no-backoff".to_owned());
    }
    if !link.may_attempt(now + policy.max) {
        found.push("session.reconnect.never-retried".to_owned());
    }
    link.connected(tessera_core::handle::SessionEpoch::initial());
    if !matches!(link.state(), LinkState::Up(_)) {
        found.push("session.reconnect.not-up".to_owned());
    }
    found
}

/// `session.permission`: a grant or a revocation invalidates the open session once, and the same
/// answer again is nothing.
pub fn session_permission_violations(
    pipeline: &tessera_backend::pipeline::EventPipeline,
) -> Vec<String> {
    use tessera_backend::events::{SessionInvalidation, TrustWatch};
    let mut found = Vec::new();
    let watch = TrustWatch::new(false);
    if watch.changed(false).is_some() {
        found.push("session.permission.unchanged-answer-reported".to_owned());
    }
    match watch.changed(true) {
        Some(reason @ SessionInvalidation::PermissionGranted) => pipeline.invalidate(reason),
        other => found.push(format!("session.permission.grant-not-reported: {other:?}")),
    }
    if pipeline.mutations_allowed() {
        found.push("session.permission.mutations-not-gated".to_owned());
    }
    found
}

/// `confirm.binding`: the confirmation engine binds to the adapter's own port. A
/// placement for a vanished window is an explicit refusal and never a confirmed or
/// pending outcome, and a declared geometry operation without a facet cannot be bound.
pub fn confirmation_violations(
    subject: &super::ContractSubject<'_>,
    fixture: &ContractFixture,
    declared: &tessera_backend::capabilities::CapabilityReport,
) -> Vec<String> {
    use tessera_backend::capabilities::BackendOperation;

    let geometry = declared.is_available(BackendOperation::WindowMove)
        || declared.is_available(BackendOperation::WindowResize);
    if !geometry {
        return Vec::new();
    }
    let mut found = Vec::new();
    let Some(request) = subject.geometry_request else {
        found.push("geometry.confirmation-facet-missing".to_owned());
        return found;
    };
    let gone = request.request(fixture.gone_window, super::rect(0, 0, 100, 100));
    match gone {
        // A refused, unsupported or failed request settles nothing; a confirmed or
        // pending answer would consume an outcome that is not that window's.
        Err(_) | Ok(OperationResult::Unsupported { .. } | OperationResult::Denied { .. }) => {}
        other => found.push(format!(
            "geometry.confirmation-vanished-confirmed: {other:?}"
        )),
    }
    found
}

/// `confirm.*`: the confirmation engine against the reference mechanism, on a fake clock.
///
/// A request is applied when the re-read frame is the target, rejected only at the deadline when
/// the window stayed put, clamped when it settled elsewhere, superseded by a newer one (answered
/// once when its caller was promised an answer), suppressed when an identical one was refused,
/// withheld from a window the user drags, attributed to the engine when the window reports the
/// frame it was asked for, and held for a client-decorated window that just left fullscreen.
pub fn confirm_violations(
    clock: &crate::FakeClock,
    timings: tessera_backend::timing::BackendTimings,
) -> Vec<String> {
    use std::cell::{Cell, RefCell};
    use std::time::Duration;

    use tessera_backend::confirm::{
        FrameReader, FrameRequestLedger, FrameTransport, ObservedFrame, OnReplace, Reread,
        Submission, request_frame, settle_pending,
    };
    use tessera_backend::facets::{FrameExtents, GeometryStatus};
    use tessera_backend::operation::Clock;
    use tessera_core::geometry::Rect;

    struct Mechanism {
        frame: Cell<Rect>,
        sent: RefCell<Vec<Rect>>,
    }
    impl FrameTransport for Mechanism {
        fn send(&self, _: WindowId, target: Rect) -> Result<(), BackendError> {
            self.sent.borrow_mut().push(target);
            Ok(())
        }
    }
    impl FrameReader for Mechanism {
        fn read(&self, _: WindowId) -> Result<Option<ObservedFrame>, BackendError> {
            Ok(Some(ObservedFrame {
                frame: self.frame.get(),
                extents: None,
            }))
        }
    }

    let at = |x: i32| Rect::new(x, 0, 100, 100).expect("fixture rect");
    let window = WindowId::new(1);
    let reread = Reread {
        interval: timings.reread_interval,
    };
    let mut found = Vec::new();
    let mechanism = Mechanism {
        frame: Cell::new(at(0)),
        sent: RefCell::new(Vec::new()),
    };
    let mut ledger = FrameRequestLedger::new(timings, timings.settle);
    let run = |ledger: &mut FrameRequestLedger,
               target: Rect,
               before: Rect,
               extents: Option<FrameExtents>,
               on_replace: OnReplace| {
        request_frame(
            ledger,
            &mechanism,
            window,
            target,
            ObservedFrame {
                frame: before,
                extents,
            },
            on_replace,
            clock.now(),
        )
        .expect("the reference transport accepts every request")
    };
    let settle = |ledger: &mut FrameRequestLedger| {
        settle_pending(ledger, &mechanism, &mechanism, &reread, &[], clock.now())
            .expect("the reference reader answers")
    };
    let plain = |ledger: &mut FrameRequestLedger, target: Rect, before: Rect| {
        run(ledger, target, before, None, OnReplace::Coalesce)
    };

    // Applied: the window followed the request.
    plain(&mut ledger, at(10), at(0));
    mechanism.frame.set(at(10));
    clock.advance(timings.reread_interval);
    if settle(&mut ledger).first().map(|o| o.status) != Some(GeometryStatus::Applied) {
        found.push("confirm.applied".to_owned());
    }
    // Rejected, and not a moment early.
    plain(&mut ledger, at(20), at(10));
    clock.advance(timings.settle - Duration::from_millis(1));
    if !settle(&mut ledger).is_empty() {
        found.push("confirm.settled-before-deadline".to_owned());
    }
    clock.advance(Duration::from_millis(1));
    if settle(&mut ledger).first().map(|o| o.status) != Some(GeometryStatus::Rejected) {
        found.push("confirm.rejected-at-deadline".to_owned());
    }
    // The identical request is not sent again.
    let before = mechanism.sent.borrow().len();
    if !matches!(plain(&mut ledger, at(20), at(10)), Submission::Answered(_))
        || mechanism.sent.borrow().len() != before
    {
        found.push("confirm.refusal-not-suppressed".to_owned());
    }
    // Clamped: the window settled somewhere else.
    mechanism.frame.set(at(12));
    plain(&mut ledger, at(30), at(10));
    clock.advance(timings.settle);
    if settle(&mut ledger).first().map(|o| o.status) != Some(GeometryStatus::Clamped) {
        found.push("confirm.clamped".to_owned());
    }
    // Superseded: only the newest target confirms.
    plain(&mut ledger, at(40), at(12));
    plain(&mut ledger, at(50), at(12));
    mechanism.frame.set(at(40));
    clock.advance(timings.reread_interval);
    if settle(&mut ledger).first().map(|o| o.status) == Some(GeometryStatus::Applied) {
        found.push("confirm.superseded-request-confirmed".to_owned());
    }
    // Replaced while owed an answer: answered once, against the frame read at the replacement.
    ledger.forget(window);
    mechanism.frame.set(at(12));
    run(&mut ledger, at(60), at(12), None, OnReplace::Confirm);
    run(&mut ledger, at(70), at(12), None, OnReplace::Confirm);
    clock.advance(timings.reread_interval);
    let answered = settle(&mut ledger);
    if answered.len() != 1
        || answered[0].requested != at(60)
        || answered[0].status != GeometryStatus::Rejected
    {
        found.push("confirm.replaced-request-not-answered-once".to_owned());
    }
    // A window the user drags is not repositioned.
    ledger.forget(window);
    ledger.set_dragged(Some(window));
    let before = mechanism.sent.borrow().len();
    if !matches!(
        plain(&mut ledger, at(80), at(12)),
        Submission::Answered(o) if o.status == GeometryStatus::Suppressed
    ) || mechanism.sent.borrow().len() != before
    {
        found.push("confirm.dragged-window-moved".to_owned());
    }
    ledger.set_dragged(None);
    // The frame the engine asked for is its own, one the window reached on its own is not.
    plain(&mut ledger, at(90), at(12));
    if !ledger.is_own_frame(window, at(90)) || ledger.is_own_frame(window, at(91)) {
        found.push("confirm.own-frame-not-attributed".to_owned());
    }
    // Held: a client-decorated window that just left fullscreen waits for its extents.
    ledger.forget(window);
    let now = clock.now();
    ledger.left_fullscreen(window, now);
    let zero = Some(FrameExtents::new(0, 0, 0, 0));
    if run(&mut ledger, at(100), at(12), zero, OnReplace::Coalesce) != Submission::Held {
        found.push("confirm.csd-not-held".to_owned());
    }
    found
}
