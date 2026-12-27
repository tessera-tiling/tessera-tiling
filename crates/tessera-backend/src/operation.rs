// SPDX-License-Identifier: GPL-3.0-or-later
//! The discriminated result of a mutating operation (§3.3).
//!
//! A delivered request is not an applied change. Only a re-read observation
//! proves that the window manager acted, so every mutating operation answers
//! with an [`OperationResult`] and never with a bare `Ok(())`.
//!
//! The types here are the local, protocol-neutral ones. A wire contract owns
//! its own serializable DTOs and translates at its boundary; the backend never
//! depends on a wire-contract crate.

use crate::limits::MAX_TRACE_RECORDS;
use crate::timing::BackendTimings;
use std::fmt;
use std::time::{Duration, Instant};

/// An opaque, session-scoped identifier of one mutating operation.
///
/// The identifier is a token, never a native handle: it never crosses the
/// process boundary and is never persisted.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct OperationId(pub u64);

impl OperationId {
    /// The first identifier a session hands out.
    pub const FIRST: Self = Self(1);
}

impl fmt::Display for OperationId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "op-{}", self.0)
    }
}

/// The stable diagnostic code carried by every outcome that is not `Applied`.
///
/// The code is protocol-neutral and stable. Presentation crates map it to a
/// localized message through `tessera-i18n`; the backend never writes prose.
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, strum::EnumCount, strum::VariantArray,
)]
pub enum DiagnosticCode {
    /// The operation exists and was refused by permission or policy.
    PermissionRequired,
    /// The request never reached the window manager.
    RequestFailed,
    /// The window manager or the client refused to change the decorations.
    ClientSideDecoratedRefused,
    /// The compositor forbids moving or resizing a full-screen window.
    WindowFullscreen,
    /// The compositor marks the window fixed size, so it cannot be moved or resized.
    WindowFixed,
    /// The adapter does not offer the operation in this profile.
    OperationAbsent,
    /// The capability is not available in the active session.
    CapabilityUnavailable,
    /// The confirmation deadline elapsed before the state change was observed.
    ConfirmationTimeout,
    /// The observed state satisfies only part of the requested change.
    IncompleteObservation,
    /// A newer intent replaced this operation.
    Superseded,
    /// The window changed because of an external gesture.
    ExternalChange,
    /// The compositor integration was disabled while the request was pending.
    ExtensionDisabled,
    /// The request was made for an integration session that has since been replaced.
    StaleEpoch,
    /// The target window no longer exists in the compositor.
    WindowNotFound,
    /// The target workspace does not exist in the compositor.
    WorkspaceNotFound,
}

impl DiagnosticCode {
    /// Whether the code reports a refusal that was actually proven.
    ///
    /// A silence is never a refusal: only a proven refusal is a denial.
    #[must_use]
    pub const fn is_denied(self) -> bool {
        matches!(
            self,
            Self::PermissionRequired
                | Self::RequestFailed
                | Self::ClientSideDecoratedRefused
                | Self::WindowFullscreen
                | Self::WindowFixed
                | Self::ExtensionDisabled
                | Self::StaleEpoch
                | Self::WindowNotFound
                | Self::WorkspaceNotFound
        )
    }

    /// Whether the code reports an operation the adapter does not offer.
    #[must_use]
    pub const fn is_unsupported(self) -> bool {
        matches!(self, Self::OperationAbsent | Self::CapabilityUnavailable)
    }

    /// Whether the code reports a partial outcome.
    #[must_use]
    pub const fn is_partial(self) -> bool {
        matches!(
            self,
            Self::ConfirmationTimeout
                | Self::IncompleteObservation
                | Self::Superseded
                | Self::ExternalChange
        )
    }
}

impl fmt::Display for DiagnosticCode {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::PermissionRequired => "permission-required",
            Self::RequestFailed => "request-failed",
            Self::ClientSideDecoratedRefused => "client-side-decorated-refused",
            Self::WindowFullscreen => "window-fullscreen",
            Self::WindowFixed => "window-fixed",
            Self::ExtensionDisabled => "extension-disabled",
            Self::StaleEpoch => "stale-epoch",
            Self::WindowNotFound => "window-not-found",
            Self::WorkspaceNotFound => "workspace-not-found",
            Self::OperationAbsent => "operation-absent",
            Self::CapabilityUnavailable => "capability-unavailable",
            Self::ConfirmationTimeout => "confirmation-timeout",
            Self::IncompleteObservation => "incomplete-observation",
            Self::Superseded => "superseded",
            Self::ExternalChange => "external-change",
        })
    }
}

/// Which kind of refusal the neutral operation reports.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OperationRefusal {
    PermissionRequired,
    Unresponsive,
}

/// What a mutating operation achieved.
///
/// `Applied` is a statement about observed state, never about the request:
/// only a fresh re-read that satisfies the target produces it. A no-op that
/// finds the target already satisfied is `Applied` without any write.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OperationResult<T> {
    /// The requested state was observed after the request settled.
    Applied { observed: T, at: Instant },
    /// The request was delivered and waits for a confirmation within the
    /// deadline. This is an intermediate state, never a success.
    PendingConfirmation {
        operation_id: OperationId,
        deadline: Instant,
    },
    /// The operation exists and was refused.
    Denied { reason: DiagnosticCode },
    /// The adapter does not offer the operation in this profile.
    Unsupported { reason: DiagnosticCode },
    /// The deadline elapsed without a confirmation, or the observation was
    /// incomplete. The cached state is invalid; nothing is retried by itself.
    Partial {
        observed: Option<T>,
        detail: DiagnosticCode,
    },
}

/// Removing a feature the peer does not offer has already reached the requested absence.
pub fn removal_of_optional_feature<E>(
    result: Result<(), E>,
    unsupported: impl FnOnce(&E) -> bool,
) -> Result<(), E> {
    match result {
        Err(error) if unsupported(&error) => Ok(()),
        result => result,
    }
}

impl<T> OperationResult<T> {
    /// An operation with no read-back can report only whether native representation exists.
    pub const fn unobserved_write(representable: bool) -> Self {
        if representable {
            Self::unconfirmed()
        } else {
            Self::Unsupported {
                reason: DiagnosticCode::CapabilityUnavailable,
            }
        }
    }

    /// A state request that sent nothing can report the original state.
    pub fn after_unobserved_send<E>(
        sent: bool,
        unchanged: impl FnOnce() -> Result<Self, E>,
    ) -> Result<Self, E> {
        if sent {
            Ok(Self::unconfirmed())
        } else {
            unchanged()
        }
    }
    /// Converts neutral refusal evidence to its stable denial code.
    #[must_use]
    pub const fn from_refusal(refusal: OperationRefusal) -> Self {
        match refusal {
            OperationRefusal::PermissionRequired => Self::permission_required(),
            OperationRefusal::Unresponsive => Self::refused(),
        }
    }
    /// The backend refused the request.
    #[must_use]
    pub const fn refused() -> Self {
        Self::Denied {
            reason: DiagnosticCode::RequestFailed,
        }
    }

    /// The platform refused the request for lack of privilege.
    #[must_use]
    pub const fn permission_required() -> Self {
        Self::Denied {
            reason: DiagnosticCode::PermissionRequired,
        }
    }

    /// The wait ended with no answer: the peer may still apply the change.
    #[must_use]
    pub const fn timed_out() -> Self {
        Self::Partial {
            observed: None,
            detail: DiagnosticCode::ConfirmationTimeout,
        }
    }

    /// Records an observed state as applied, stamped by `clock`.
    #[must_use]
    pub fn applied(observed: T, clock: &dyn Clock) -> Self {
        Self::Applied {
            observed,
            at: clock.now(),
        }
    }

    /// Judges one confirmation poll. Only an observed state is `Applied`;
    /// without one the operation waits until `deadline`, then times out.
    #[must_use]
    pub fn judge(
        observed: Option<T>,
        operation_id: OperationId,
        deadline: Instant,
        clock: &dyn Clock,
    ) -> Self {
        let now = clock.now();
        match observed {
            Some(observed) => Self::Applied { observed, at: now },
            None if now < deadline => Self::PendingConfirmation {
                operation_id,
                deadline,
            },
            None => Self::timed_out(),
        }
    }

    /// The change may have landed, but no observation confirms the request.
    #[must_use]
    pub const fn unconfirmed() -> Self {
        Self::Partial {
            observed: None,
            detail: DiagnosticCode::IncompleteObservation,
        }
    }
    /// The reread must equal the requested state before the result is applied.
    #[must_use]
    pub fn confirm_equal<S: PartialEq>(
        observed: Option<&S>,
        expected: &S,
        outcome: T,
        clock: &dyn Clock,
    ) -> Self {
        if observed == Some(expected) {
            Self::applied(outcome, clock)
        } else {
            Self::unconfirmed()
        }
    }
    /// Whether the requested state was observed.
    #[must_use]
    pub const fn is_applied(&self) -> bool {
        matches!(self, Self::Applied { .. })
    }

    /// Whether the operation is still waiting for its confirmation.
    #[must_use]
    pub const fn is_pending(&self) -> bool {
        matches!(self, Self::PendingConfirmation { .. })
    }

    /// The observed state, when the operation reached one.
    #[must_use]
    pub fn observed(&self) -> Option<&T> {
        match self {
            Self::Applied { observed, .. } => Some(observed),
            Self::Partial {
                observed: Some(observed),
                ..
            } => Some(observed),
            _ => None,
        }
    }

    /// The diagnostic code, when the operation did not land.
    #[must_use]
    pub const fn diagnostic(&self) -> Option<DiagnosticCode> {
        match self {
            Self::Applied { .. } | Self::PendingConfirmation { .. } => None,
            Self::Denied { reason } | Self::Unsupported { reason } => Some(*reason),
            Self::Partial { detail, .. } => Some(*detail),
        }
    }

    /// The operation identifier, while the operation is pending.
    #[must_use]
    pub const fn operation_id(&self) -> Option<OperationId> {
        match self {
            Self::PendingConfirmation { operation_id, .. } => Some(*operation_id),
            _ => None,
        }
    }
}

/// Why a command got no answer from the peer's script that proves it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Unanswered {
    /// No peer is connected, or it did not announce the command.
    Unavailable,
    /// The transport refused the command before the script answered.
    Refused(DiagnosticCode),
    /// No reply arrived within the command budget.
    TimedOut,
    /// The reply carried an observation of another kind than the operation's.
    OtherObservation,
}

impl Unanswered {
    /// The result a command without a reply reports.
    #[must_use]
    pub const fn into_result<T>(self) -> OperationResult<T> {
        match self {
            Self::Unavailable => OperationResult::Unsupported {
                reason: DiagnosticCode::CapabilityUnavailable,
            },
            Self::Refused(reason) => OperationResult::Denied { reason },
            Self::TimedOut => OperationResult::timed_out(),
            Self::OtherObservation => OperationResult::unconfirmed(),
        }
    }
}

/// Confirmation and settle timing budgets, in milliseconds, as a script or a wire reads them.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SettleBudgets {
    pub state_settle_ms: u64,
    pub frame_settle_ms: u64,
    pub handshake_grace_ms: u64,
    pub backend_call_ms: u64,
}

impl SettleBudgets {
    /// Default settle budgets shared across adapters.
    pub const DEFAULT: Self = Self::of(&BackendTimings::DEFAULT);

    /// The budgets `timings` carries.
    #[must_use]
    pub const fn of(timings: &BackendTimings) -> Self {
        Self {
            state_settle_ms: timings.settle.as_millis() as u64,
            frame_settle_ms: timings.frame_settle.as_millis() as u64,
            handshake_grace_ms: timings.handshake_grace.as_millis() as u64,
            backend_call_ms: timings.call.as_millis() as u64,
        }
    }
}

/// Policy interface for adapters that customize timing: the one override point.
///
/// An override states the platform fact behind it next to the value it changes.
pub trait SettlePolicy: Send + Sync {
    /// Every backend-semantic duration in force for this adapter.
    fn timings(&self) -> BackendTimings {
        BackendTimings::DEFAULT
    }

    /// The settle timing budgets in force for this adapter.
    fn settle_budgets(&self) -> SettleBudgets {
        SettleBudgets::of(&self.timings())
    }
}

/// A trace timestamp in the clock domain selected by the backend.
#[derive(Clone, Copy, Debug, Eq, PartialEq, PartialOrd)]
pub enum TraceInstant {
    /// Native in-process clock.
    Native(Instant),
    /// Platform monotonic clock, measured from its system epoch.
    Monotonic(Duration),
}

impl TraceInstant {
    /// Elapsed time within the same clock domain.
    pub fn saturating_duration_since(self, earlier: Self) -> Duration {
        match (self, earlier) {
            (Self::Native(a), Self::Native(b)) => a.saturating_duration_since(b),
            (Self::Monotonic(a), Self::Monotonic(b)) => a.saturating_sub(b),
            _ => panic!("trace clock domains differ"),
        }
    }
}

impl std::ops::Add<Duration> for TraceInstant {
    type Output = Self;

    fn add(self, duration: Duration) -> Self {
        match self {
            Self::Native(at) => Self::Native(at + duration),
            Self::Monotonic(at) => Self::Monotonic(at + duration),
        }
    }
}

/// An injected monotonic time source.
///
/// The session harness supplies the clock the operation trace stamps with, so
/// a run's timestamps are reproducible and a deadline is exercised by moving
/// time, never by sleeping (§7.1 "Relógio injetado").
pub trait Clock: Send + Sync {
    /// The current monotonic instant.
    fn now(&self) -> Instant;

    /// Current time in the backend's trace clock domain.
    fn trace_now(&self) -> TraceInstant {
        TraceInstant::Native(self.now())
    }

    /// Blocks the calling thread for `by`. Test clocks override this to advance without sleeping.
    fn pause(&self, by: Duration) {
        std::thread::sleep(by);
    }
}

/// The production monotonic clock.
///
/// This is the only place the trace reads the wall clock; every recorded
/// timestamp arrives through an injected [`Clock`].
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }
}

#[cfg(test)]
mod test_clock {
    use super::{Clock, SystemClock};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    /// Crate-internal test clock for `tessera-backend` unit tests; external
    /// callers use `tessera_backend_test_support::FakeClock`.
    #[derive(Clone, Debug)]
    pub(crate) struct TestClock(Arc<Mutex<Instant>>);

    impl TestClock {
        pub(crate) fn new() -> Self {
            Self(Arc::new(Mutex::new(SystemClock.now())))
        }

        pub(crate) fn advance(&self, by: Duration) {
            *self.0.lock().expect("test clock lock") += by;
        }
    }

    impl Default for TestClock {
        fn default() -> Self {
            Self::new()
        }
    }

    impl Clock for TestClock {
        fn now(&self) -> Instant {
            *self.0.lock().expect("test clock lock")
        }

        fn pause(&self, by: Duration) {
            self.advance(by);
        }
    }
}

#[cfg(test)]
pub(crate) use test_clock::TestClock;

/// One stage of the `request-id → reread/event → final` trail of a mutating
/// operation (§7.1 "Trilha").
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum TraceStage {
    /// The request was handed to the window manager.
    Sent,
    /// The state was re-read after the request.
    Reread,
    /// An event observed the state.
    Event,
    /// The operation settled on its result.
    Final,
}

impl fmt::Display for TraceStage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Sent => "sent",
            Self::Reread => "reread",
            Self::Event => "event",
            Self::Final => "final",
        })
    }
}

/// One transition of one mutating operation.
///
/// Every stage of one operation carries the same [`OperationId`], so a
/// harness joins the request, the re-read/event and the result onto one
/// line without re-deriving them (§7.1 "Trilha").
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TraceRecord {
    /// The correlation key of the operation this stage belongs to.
    pub operation_id: OperationId,
    /// The stage of the operation.
    pub stage: TraceStage,
    /// When the stage happened, stamped by the injected [`Clock`].
    pub at: Instant,
}

/// The `request-id → reread/event → final` trail of one session's mutating
/// operations, in recording order (§7.1 "Trilha").
///
/// This is the production seam a harness serializes: one [`TraceRecord`] per
/// transition, correlated by [`OperationId`], timestamped by the injected
/// [`Clock`] — never by a wall clock read at the call site.
#[derive(Clone, Debug, Default)]
pub struct OperationTrace {
    records: Vec<TraceRecord>,
}

impl OperationTrace {
    /// An empty trail.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Records one transition at the clock's current instant.
    ///
    /// If the trail exceeds [`MAX_TRACE_RECORDS`], the oldest records are dropped.
    pub fn record(&mut self, operation_id: OperationId, stage: TraceStage, clock: &dyn Clock) {
        self.records.push(TraceRecord {
            operation_id,
            stage,
            at: clock.now(),
        });
        if self.records.len() > MAX_TRACE_RECORDS {
            let excess = self.records.len() - MAX_TRACE_RECORDS;
            self.records.drain(..excess);
        }
    }

    /// Every recorded transition, in recording order.
    #[must_use]
    pub fn records(&self) -> &[TraceRecord] {
        &self.records
    }

    /// The trail of one operation, in recording order — the join of
    /// request-id to reread/event/final.
    pub fn records_for(
        &self,
        operation_id: OperationId,
    ) -> impl Iterator<Item = &TraceRecord> + '_ {
        self.records
            .iter()
            .filter(move |record| record.operation_id == operation_id)
    }

    /// Extends this trail with another trail's records, bounded by [`MAX_TRACE_RECORDS`].
    pub fn extend(&mut self, other: Self) {
        self.records.extend(other.records);
        if self.records.len() > MAX_TRACE_RECORDS {
            let excess = self.records.len() - MAX_TRACE_RECORDS;
            self.records.drain(..excess);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::timing::DEFAULT_CONFIRMATION_TIMEOUT;
    use tessera_core::geometry::Rect;

    fn observed() -> Rect {
        Rect::new(0, 0, 100, 100).expect("valid rect")
    }

    #[test]
    fn a_delivered_request_is_not_applied() {
        let clock = TestClock::new();
        let pending = OperationResult::<Rect>::PendingConfirmation {
            operation_id: OperationId::FIRST,
            deadline: clock.now() + DEFAULT_CONFIRMATION_TIMEOUT,
        };
        assert!(!pending.is_applied());
        assert!(pending.is_pending());
        assert_eq!(pending.operation_id(), Some(OperationId::FIRST));
    }

    #[test]
    fn only_an_observed_state_reports_applied() {
        let clock = TestClock::new();
        let applied = OperationResult::applied(observed(), &clock);
        assert!(applied.is_applied());
        assert_eq!(applied.observed(), Some(&observed()));
        assert_eq!(applied.diagnostic(), None);
    }

    #[test]
    fn the_trace_records_request_reread_and_final_for_one_operation() {
        let mut trace = OperationTrace::new();
        let clock = TestClock::new();
        let request = OperationId::FIRST;
        trace.record(request, TraceStage::Sent, &clock);
        trace.record(request, TraceStage::Reread, &clock);
        trace.record(request, TraceStage::Final, &clock);
        trace.record(OperationId(2), TraceStage::Sent, &clock);
        trace.record(OperationId(2), TraceStage::Event, &clock);
        trace.record(OperationId(2), TraceStage::Final, &clock);

        let stages: Vec<TraceStage> = trace
            .records_for(request)
            .map(|record| record.stage)
            .collect();
        assert_eq!(
            stages,
            [TraceStage::Sent, TraceStage::Reread, TraceStage::Final]
        );
        // The stage strings a harness writes into the trace file (§7.1).
        assert_eq!(
            stages.iter().map(ToString::to_string).collect::<Vec<_>>(),
            ["sent", "reread", "final"]
        );
        // The event variant of the middle stage is a stage of its own.
        assert_eq!(
            trace
                .records_for(OperationId(2))
                .map(|record| record.stage.to_string())
                .collect::<Vec<_>>(),
            ["sent", "event", "final"]
        );
        assert_eq!(trace.records().len(), 6);
    }

    #[test]
    fn the_fake_clock_drives_recorded_timestamps_deterministically() {
        let mut trace = OperationTrace::new();
        let clock = TestClock::new();
        let request = OperationId::FIRST;
        trace.record(request, TraceStage::Sent, &clock);
        clock.advance(Duration::from_millis(500));
        trace.record(request, TraceStage::Reread, &clock);
        clock.advance(DEFAULT_CONFIRMATION_TIMEOUT);
        trace.record(request, TraceStage::Final, &clock);

        let records: Vec<TraceRecord> = trace.records_for(request).copied().collect();
        assert_eq!(records[1].at - records[0].at, Duration::from_millis(500));
        assert_eq!(records[2].at - records[1].at, DEFAULT_CONFIRMATION_TIMEOUT);
        assert!(records[0].at <= records[1].at && records[1].at <= records[2].at);
    }

    #[test]
    fn record_keeps_only_the_newest_max_trace_records_in_order() {
        let mut trace = OperationTrace::new();
        let clock = TestClock::new();
        let total = MAX_TRACE_RECORDS as u64 + 10;
        for id in 1..=total {
            trace.record(OperationId(id), TraceStage::Sent, &clock);
        }
        let ids: Vec<u64> = trace.records().iter().map(|r| r.operation_id.0).collect();
        assert_eq!(ids.len(), MAX_TRACE_RECORDS);
        assert_eq!(ids.first(), Some(&11));
        assert_eq!(ids.last(), Some(&total));
        assert!(ids.windows(2).all(|pair| pair[0] < pair[1]));
    }

    #[test]
    fn extend_is_bounded_too() {
        let clock = TestClock::new();
        let mut trace = OperationTrace::new();
        let mut other = OperationTrace::new();
        for id in 1..=MAX_TRACE_RECORDS as u64 {
            trace.record(OperationId(id), TraceStage::Sent, &clock);
            other.record(OperationId(id + 5000), TraceStage::Sent, &clock);
        }
        trace.extend(other);
        let ids: Vec<u64> = trace.records().iter().map(|r| r.operation_id.0).collect();
        assert_eq!(ids.len(), MAX_TRACE_RECORDS);
        assert_eq!(ids.first(), Some(&5001));
        assert_eq!(ids.last(), Some(&(MAX_TRACE_RECORDS as u64 + 5000)));
    }
}
