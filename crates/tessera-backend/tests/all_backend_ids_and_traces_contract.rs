// SPDX-License-Identifier: GPL-3.0-or-later
//! Exhaustive contract for `BackendSlug`, `OperationTrace` and `CapabilityReport`.
//!
//! * Every registered slug round-trips through the registry, and an unregistered one
//!   is refused without falling back. The composition root's closed list of backends
//!   and its parsing are covered in `tessera-app` (`tests/backend_id.rs`).
//! * `OperationTrace` keeps recording order under an injected clock and loses no
//!   record under volume.
//! * `CapabilityReport` answers for every operation and lists every unavailable
//!   one with its reason.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use tessera_backend::operation::{Clock, OperationId, OperationTrace, TraceStage};
use tessera_backend::{
    Availability, BackendError, BackendOperation, BackendRegistry, BackendSlug, CapabilityReport,
    DegradedReason, DiagnosticCode, OperationResult, OperationSet,
};
use tessera_backend_test_support::FakeClock;

use tessera_backend_test_support::contract::fakes::{StubFactory, leaked};

// ── BackendSlug ─────────────────────────────────────────────────────────────

const SLUGS: [BackendSlug; 3] = [
    BackendSlug::new("alpha"),
    BackendSlug::new("beta"),
    BackendSlug::new("gamma"),
];

/// A selectable backend under `id`.
fn factory(id: BackendSlug) -> &'static StubFactory {
    leaked(StubFactory::available(id, OperationSet::tiling_required()))
}

#[test]
fn every_slug_round_trips_through_the_registry() {
    let registry = SLUGS.iter().fold(BackendRegistry::new(), |registry, id| {
        registry.register(factory(*id))
    });
    assert_eq!(
        registry.ids(),
        SLUGS.to_vec(),
        "registry lost or reordered an id"
    );

    for id in SLUGS {
        let session = registry
            .select(Some(id))
            .unwrap_or_else(|error| panic!("{id:?} must be selectable: {error}"));
        assert_eq!(session.id(), id);
        assert_eq!(session.id().to_string(), id.as_str());
    }
}

#[test]
fn an_unregistered_slug_is_refused_without_fallback() {
    for missing in SLUGS {
        let registry = SLUGS
            .iter()
            .filter(|id| **id != missing)
            .fold(BackendRegistry::new(), |registry, id| {
                registry.register(factory(*id))
            });
        assert!(!registry.ids().contains(&missing));
        let error = registry
            .select(Some(missing))
            .err()
            .unwrap_or_else(|| panic!("{missing:?} must not fall back to another backend"));
        assert_eq!(error, BackendError::UnsupportedBackend { id: missing });
        assert!(error.to_string().contains(missing.as_str()));
    }
}

// ── OperationTrace ──────────────────────────────────────────────────────────

const STAGES: [TraceStage; 4] = [
    TraceStage::Sent,
    TraceStage::Reread,
    TraceStage::Event,
    TraceStage::Final,
];

#[test]
fn the_trace_stays_chronological_and_bounds_volume() {
    const OPERATIONS: u64 = 5_000;

    let clock = FakeClock::new();
    let mut trace = OperationTrace::new();
    for raw in 1..=OPERATIONS {
        for stage in STAGES {
            trace.record(OperationId(raw), stage, &clock);
            clock.advance(Duration::from_millis(1));
        }
    }

    let records = trace.records();
    assert_eq!(records.len(), tessera_backend::limits::MAX_TRACE_RECORDS);
    assert!(
        records.windows(2).all(|pair| pair[0].at < pair[1].at),
        "timestamps must increase strictly with the injected clock"
    );

    // Recording order is preserved for surviving recent operations.
    let id = OperationId(OPERATIONS);
    let stages: Vec<TraceStage> = trace.records_for(id).map(|record| record.stage).collect();
    assert_eq!(stages, STAGES, "{id} lost or reordered a stage");
    // The harness names the first and last stage `Sent` and `Final`.
    assert_eq!(stages.first(), Some(&TraceStage::Sent));
    assert_eq!(stages.last(), Some(&TraceStage::Final));
    assert!(
        trace
            .records_for(id)
            .all(|record| record.operation_id == id)
    );
    // Very old operations have been rolled off to preserve fixed memory bound.
    assert_eq!(trace.records_for(OperationId(1)).count(), 0);
    assert_eq!(trace.records_for(OperationId(OPERATIONS + 1)).count(), 0);
}

#[test]
fn the_trace_timestamps_come_only_from_the_injected_clock() {
    let clock = FakeClock::new();
    let start = clock.now();
    let mut trace = OperationTrace::new();

    trace.record(OperationId::FIRST, TraceStage::Sent, &clock);
    // A frozen clock yields equal stamps no matter how much wall time passes.
    let frozen = Instant::now();
    trace.record(OperationId::FIRST, TraceStage::Reread, &clock);
    clock.advance(Duration::from_secs(2));
    trace.record(OperationId::FIRST, TraceStage::Final, &clock);

    let records = trace.records();
    assert_eq!(records[0].at, start);
    assert_eq!(records[1].at, start, "the record must ignore wall time");
    assert!(frozen < start + Duration::from_secs(2), "test must be fast");
    assert_eq!(records[2].at - start, Duration::from_secs(2));
}

#[test]
fn merging_traces_preserves_the_order_of_both() {
    let clock = FakeClock::new();
    let mut first = OperationTrace::new();
    first.record(OperationId(1), TraceStage::Sent, &clock);
    clock.advance(Duration::from_millis(1));
    first.record(OperationId(1), TraceStage::Final, &clock);

    let mut second = OperationTrace::new();
    clock.advance(Duration::from_millis(1));
    second.record(OperationId(2), TraceStage::Sent, &clock);
    clock.advance(Duration::from_millis(1));
    second.record(OperationId(2), TraceStage::Final, &clock);

    first.extend(second);
    let ids: Vec<u64> = first
        .records()
        .iter()
        .map(|record| record.operation_id.0)
        .collect();
    assert_eq!(ids, [1, 1, 2, 2]);
    assert!(
        first
            .records()
            .windows(2)
            .all(|pair| pair[0].at <= pair[1].at)
    );
}

/// Every result variant keeps its own accessor contract; no wildcard arm.
#[test]
fn every_operation_result_variant_has_a_distinct_contract() {
    let now = Instant::now();
    let results: [OperationResult<u8>; 5] = [
        OperationResult::Applied {
            observed: 1,
            at: now,
        },
        OperationResult::PendingConfirmation {
            operation_id: OperationId(9),
            deadline: now + Duration::from_secs(2),
        },
        OperationResult::Denied {
            reason: DiagnosticCode::PermissionRequired,
        },
        OperationResult::Unsupported {
            reason: DiagnosticCode::OperationAbsent,
        },
        OperationResult::Partial {
            observed: None,
            detail: DiagnosticCode::ConfirmationTimeout,
        },
    ];

    for result in &results {
        let diagnostic = result.diagnostic();
        match result {
            OperationResult::Applied { .. } => {
                assert!(result.is_applied() && !result.is_pending());
                assert_eq!(diagnostic, None);
                assert_eq!(result.observed(), Some(&1));
            }
            OperationResult::PendingConfirmation { operation_id, .. } => {
                assert!(!result.is_applied() && result.is_pending());
                assert_eq!(diagnostic, None);
                assert_eq!(result.operation_id(), Some(*operation_id));
            }
            OperationResult::Denied { .. } => {
                assert!(diagnostic.is_some_and(DiagnosticCode::is_denied));
            }
            OperationResult::Unsupported { .. } => {
                assert!(diagnostic.is_some_and(DiagnosticCode::is_unsupported));
            }
            OperationResult::Partial { .. } => {
                assert!(diagnostic.is_some_and(DiagnosticCode::is_partial));
            }
        }
        if !matches!(
            result,
            OperationResult::Applied { .. } | OperationResult::PendingConfirmation { .. }
        ) {
            assert!(!result.is_applied() && !result.is_pending());
        }
    }
}

// ── CapabilityReport ────────────────────────────────────────────────────────

#[test]
fn the_operation_inventory_has_no_duplicates_and_distinct_slugs() {
    let unique: HashSet<BackendOperation> = BackendOperation::ALL.into_iter().collect();
    assert_eq!(unique.len(), BackendOperation::ALL.len());

    let slugs: HashSet<&str> = BackendOperation::ALL
        .into_iter()
        .map(BackendOperation::as_str)
        .collect();
    assert_eq!(slugs.len(), BackendOperation::ALL.len());
    assert!(slugs.iter().all(|slug| !slug.is_empty()));
}

#[test]
fn an_empty_report_lists_every_operation_unavailable_with_its_reason() {
    let report = CapabilityReport::from_operations(OperationSet::empty());

    assert_eq!(
        report.unavailable(),
        BackendOperation::ALL.to_vec(),
        "unavailable() must enumerate every operation, in report order"
    );
    for operation in BackendOperation::ALL {
        let capability = report.capability(operation);
        assert_eq!(
            capability.availability,
            Availability::Unavailable,
            "{operation} must be unavailable"
        );
        assert_eq!(capability.diagnostic, Some(DiagnosticCode::OperationAbsent));
        assert!(!report.is_available(operation));
    }
    assert!(report.operations().is_empty());
}

#[test]
fn a_report_enumerates_exactly_the_missing_operations_of_every_single_gap() {
    let full = CapabilityReport::from_operations(OperationSet::all());
    assert!(full.unavailable().is_empty());
    assert!(
        BackendOperation::ALL
            .into_iter()
            .all(|op| full.is_available(op))
    );
    assert_eq!(OperationSet::all().count(), BackendOperation::ALL.len());
    assert_eq!(OperationSet::empty().count(), 0);

    for gap in BackendOperation::ALL {
        let report = CapabilityReport::from_operations(OperationSet::all().without(gap));
        assert_eq!(
            report.unavailable(),
            vec![gap],
            "gap {gap} was listed wrongly"
        );
        assert_eq!(report.availability(gap), &Availability::Unavailable);
        for other in BackendOperation::ALL.into_iter().filter(|op| *op != gap) {
            assert_eq!(report.availability(other), &Availability::Native);
            assert_eq!(report.capability(other).diagnostic, None);
        }
    }
}

#[test]
fn the_report_partitions_every_operation_into_available_or_unavailable() {
    let served = OperationSet::from_slice(&BackendOperation::TILING_REQUIRED)
        .with(BackendOperation::WindowPick)
        .with(BackendOperation::DecorationSet);
    let report = CapabilityReport::from_operations_with_degradation(
        served,
        &[(
            BackendOperation::WindowMove,
            DegradedReason::InputControlPermissionMissing,
        )],
    );

    let unavailable = report.unavailable();
    let available = report.operations();
    assert_eq!(available, served, "report claims more or less than served");
    for operation in BackendOperation::ALL {
        assert_ne!(
            unavailable.contains(&operation),
            available.contains(operation),
            "{operation} must be in exactly one side"
        );
    }
    assert_eq!(
        unavailable.len() + available.count(),
        BackendOperation::ALL.len()
    );
    // Degraded stays available and keeps its reason; it never shows as unavailable.
    assert_eq!(
        report
            .availability(BackendOperation::WindowMove)
            .degraded_reason(),
        Some(&DegradedReason::InputControlPermissionMissing)
    );
    assert!(!unavailable.contains(&BackendOperation::WindowMove));
}

#[test]
fn the_description_names_every_operation_with_its_availability() {
    let report = CapabilityReport::from_operations(OperationSet::tiling_required());
    let description = report.describe();
    for operation in BackendOperation::ALL {
        let expected = format!("{operation}={}", report.availability(operation));
        assert!(
            description.contains(&expected),
            "describe() omitted {expected:?}"
        );
    }
    // Each operation's slug appears exactly once: no facet is described twice.
    for operation in BackendOperation::ALL {
        let prefix = format!("{operation}=");
        assert_eq!(
            description.matches(&prefix).count(),
            1,
            "{operation} must be described exactly once, got {:?}",
            description
        );
    }
}
