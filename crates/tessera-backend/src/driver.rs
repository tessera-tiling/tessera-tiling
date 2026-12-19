// SPDX-License-Identifier: GPL-3.0-or-later
//! Template-method driver for mutating backend operations.
//!
//! Every mutating operation follows the same `request -> observe -> judge`
//! cycle and stamps confirmed timestamps through an injected [`Clock`], never
//! by reading the wall clock directly inside facets or adapters.

use std::time::Instant;

use crate::operation::{Clock, DiagnosticCode, OperationId, OperationResult};
use crate::registry::BackendError;
use crate::timing::DEFAULT_CONFIRMATION_TIMEOUT;

/// Clock, operation identifier, and confirmation deadline for one driven operation.
#[derive(Clone, Copy)]
pub struct OperationContext<'a> {
    pub operation_id: OperationId,
    pub deadline: Instant,
    pub clock: &'a dyn Clock,
}

impl<'a> OperationContext<'a> {
    /// Context using [`DEFAULT_CONFIRMATION_TIMEOUT`] from `clock.now()`.
    #[must_use]
    pub fn new(operation_id: OperationId, clock: &'a dyn Clock) -> Self {
        Self::with_deadline(
            operation_id,
            clock.now() + DEFAULT_CONFIRMATION_TIMEOUT,
            clock,
        )
    }

    /// Context with an explicit confirmation `deadline`.
    #[must_use]
    pub const fn with_deadline(
        operation_id: OperationId,
        deadline: Instant,
        clock: &'a dyn Clock,
    ) -> Self {
        Self {
            operation_id,
            deadline,
            clock,
        }
    }

    /// Context for a synchronous operation using [`OperationId::FIRST`] and the default timeout.
    #[must_use]
    pub fn immediate(clock: &'a dyn Clock) -> Self {
        Self::new(OperationId::FIRST, clock)
    }
}

/// Timestamp-free verdict of a mutating operation before [`drive`] stamps it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Judgment<T> {
    /// Observed state confirms the request (or an already-satisfied no-op).
    Applied(T),
    /// Request was dispatched and awaits confirmation until `deadline`.
    Pending,
    /// The deadline elapsed before confirmation arrived.
    TimedOut,
    /// Request landed or settled without a confirming observation.
    Unconfirmed,
    /// Observation arrived, but did not satisfy the full target.
    Partial {
        observed: Option<T>,
        detail: DiagnosticCode,
    },
    /// The backend refused the operation.
    Denied(DiagnosticCode),
    /// The backend does not offer the operation in this profile.
    Unsupported(DiagnosticCode),
}

impl<T> Judgment<T> {
    /// Converts this verdict into an [`OperationResult`] stamped by `context.clock`.
    #[must_use]
    pub fn into_result(self, context: OperationContext<'_>) -> OperationResult<T> {
        match self {
            Self::Applied(observed) => OperationResult::applied(observed, context.clock),
            Self::Pending => {
                OperationResult::judge(None, context.operation_id, context.deadline, context.clock)
            }
            Self::TimedOut => OperationResult::timed_out(),
            Self::Unconfirmed => OperationResult::unconfirmed(),
            Self::Partial { observed, detail } => OperationResult::Partial { observed, detail },
            Self::Denied(reason) => OperationResult::Denied { reason },
            Self::Unsupported(reason) => OperationResult::Unsupported { reason },
        }
    }
}

impl<T> From<OperationResult<T>> for Judgment<T> {
    fn from(result: OperationResult<T>) -> Self {
        match result {
            OperationResult::Applied { observed, .. } => Self::Applied(observed),
            OperationResult::PendingConfirmation { .. } => Self::Pending,
            OperationResult::Denied { reason } => Self::Denied(reason),
            OperationResult::Unsupported { reason } => Self::Unsupported(reason),
            OperationResult::Partial {
                observed: None,
                detail: DiagnosticCode::ConfirmationTimeout,
            } => Self::TimedOut,
            OperationResult::Partial {
                observed: None,
                detail: DiagnosticCode::IncompleteObservation,
            } => Self::Unconfirmed,
            OperationResult::Partial { observed, detail } => Self::Partial { observed, detail },
        }
    }
}

/// Output of the request step: proceed to observation or settle immediately.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RequestDecision<S, T> {
    /// Request was dispatched; proceed to `observe` and `judge` with `S`.
    Continue(S),
    /// Request settled before observation (already satisfied, denied, unsupported, or timed out).
    ShortCircuit(Judgment<T>),
}

/// Adapter mechanism for one operation: request a change and observe its effect.
pub trait Mechanism {
    /// Context captured during `request` and passed to `observe`.
    type Sent;
    /// Effective state observed after the request.
    type Observed;
    /// Domain outcome carried by [`OperationResult`].
    type Outcome;

    /// Dispatches the mutation or short-circuits before observation.
    ///
    /// # Errors
    ///
    /// Returns [`BackendError`] when the transport or protocol fails.
    fn request(&mut self) -> Result<RequestDecision<Self::Sent, Self::Outcome>, BackendError>;

    /// Re-reads the effective state after `request` succeeded (`None` if unobserved).
    ///
    /// # Errors
    ///
    /// Returns [`BackendError`] when the observation read-back fails.
    fn observe(&mut self, sent: &Self::Sent) -> Result<Option<Self::Observed>, BackendError>;

    /// Optional hook notified at each stage of [`drive`] (`Sent`, `Reread`, `Final`).
    fn on_stage(&mut self, _stage: crate::operation::TraceStage) {}
}

impl<M: Mechanism + ?Sized> Mechanism for &mut M {
    type Sent = M::Sent;
    type Observed = M::Observed;
    type Outcome = M::Outcome;

    fn request(&mut self) -> Result<RequestDecision<Self::Sent, Self::Outcome>, BackendError> {
        (**self).request()
    }

    fn observe(&mut self, sent: &Self::Sent) -> Result<Option<Self::Observed>, BackendError> {
        (**self).observe(sent)
    }

    fn on_stage(&mut self, stage: crate::operation::TraceStage) {
        (**self).on_stage(stage);
    }
}

/// A [`Mechanism`] for operations whose peer returns a re-read [`OperationResult`]
/// directly from the request round-trip.
pub struct RereadMutation<T, F> {
    submit: Option<F>,
    _outcome: std::marker::PhantomData<fn() -> T>,
}

impl<T, F> RereadMutation<T, F>
where
    F: FnOnce() -> Result<OperationResult<T>, BackendError>,
{
    /// Wraps `submit` as a [`Mechanism`] driven through [`drive`].
    #[must_use]
    pub const fn new(submit: F) -> Self {
        Self {
            submit: Some(submit),
            _outcome: std::marker::PhantomData,
        }
    }
}

impl<T, F> Mechanism for RereadMutation<T, F>
where
    F: FnOnce() -> Result<OperationResult<T>, BackendError>,
{
    type Sent = OperationResult<T>;
    type Observed = ();
    type Outcome = T;

    fn request(&mut self) -> Result<RequestDecision<Self::Sent, Self::Outcome>, BackendError> {
        let Some(submit) = self.submit.take() else {
            return Ok(RequestDecision::ShortCircuit(Judgment::Unconfirmed));
        };
        Ok(RequestDecision::Continue(submit()?))
    }

    fn observe(&mut self, _sent: &Self::Sent) -> Result<Option<Self::Observed>, BackendError> {
        Ok(Some(()))
    }
}

/// Runs one `request -> observe -> judge` cycle and stamps the result with `context.clock`.
///
/// # Errors
///
/// Propagates any [`BackendError`] from [`Mechanism::request`] or [`Mechanism::observe`].
pub fn drive<M: Mechanism>(
    mut mechanism: M,
    context: OperationContext<'_>,
    judge: impl FnOnce(M::Sent, Option<M::Observed>) -> Judgment<M::Outcome>,
) -> Result<OperationResult<M::Outcome>, BackendError> {
    let sent = match mechanism.request()? {
        RequestDecision::Continue(sent) => {
            mechanism.on_stage(crate::operation::TraceStage::Sent);
            sent
        }
        RequestDecision::ShortCircuit(judgment) => {
            mechanism.on_stage(crate::operation::TraceStage::Final);
            return Ok(judgment.into_result(context));
        }
    };
    let observed = mechanism.observe(&sent)?;
    mechanism.on_stage(crate::operation::TraceStage::Reread);
    let judgment = judge(sent, observed);
    mechanism.on_stage(crate::operation::TraceStage::Final);
    Ok(judgment.into_result(context))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::operation::{TestClock, TraceStage};

    #[test]
    fn judgment_round_trips_through_operation_result() {
        let clock = TestClock::new();
        let context = OperationContext::new(OperationId::FIRST, &clock);
        let cases = [
            Judgment::Applied(42_u32),
            Judgment::Pending,
            Judgment::TimedOut,
            Judgment::Unconfirmed,
            Judgment::Partial {
                observed: Some(7),
                detail: DiagnosticCode::IncompleteObservation,
            },
            Judgment::Denied(DiagnosticCode::WindowFullscreen),
            Judgment::Unsupported(DiagnosticCode::OperationAbsent),
        ];
        for judgment in cases {
            let result = judgment.clone().into_result(context);
            assert_eq!(Judgment::from(result), judgment);
        }
    }

    #[test]
    fn reread_mutation_drives_and_records_stages() {
        let clock = TestClock::new();
        let context = OperationContext::new(OperationId::FIRST, &clock);
        let result = drive(
            RereadMutation::new(|| Ok(OperationResult::applied(99_u32, &clock))),
            context,
            |result, _| Judgment::from(result),
        )
        .expect("drive");
        assert_eq!(result.observed(), Some(&99));

        struct StageSpy {
            stages: Vec<TraceStage>,
        }
        impl Mechanism for StageSpy {
            type Sent = ();
            type Observed = ();
            type Outcome = u32;
            fn request(&mut self) -> Result<RequestDecision<(), u32>, BackendError> {
                Ok(RequestDecision::Continue(()))
            }
            fn observe(&mut self, _sent: &()) -> Result<Option<()>, BackendError> {
                Ok(Some(()))
            }
            fn on_stage(&mut self, stage: TraceStage) {
                self.stages.push(stage);
            }
        }
        let mut spy = StageSpy { stages: Vec::new() };
        let _ = drive(&mut spy, context, |(), _| Judgment::Applied(1)).expect("spy drive");
        assert_eq!(
            spy.stages,
            [TraceStage::Sent, TraceStage::Reread, TraceStage::Final]
        );
    }
}
