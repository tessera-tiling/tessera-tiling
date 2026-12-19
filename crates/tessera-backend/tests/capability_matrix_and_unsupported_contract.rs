// SPDX-License-Identifier: GPL-3.0-or-later
//! Contract tests: `OperationResult` invariants and `OperationTrace` /
//! `FakeClock` determinism (Phase 1 & Phase 2, §3.2 and §3.3).
//!
//! `BackendSlug` registry round trips and `CapabilityReport` are covered by
//! `all_backend_ids_and_traces_contract.rs`.
//!
//! 1. `OperationResult` discriminants (`Applied`, `Partial`, `Unsupported`,
//!    `Denied`, `PendingConfirmation`) are mutually exclusive and their
//!    accessor helpers match the discriminant.
//!
//! 2. `OperationTrace::records_for` filters by `OperationId`; timestamps from a
//!    `FakeClock` advance deterministically without sleeping.

use std::time::Duration;

use tessera_backend::capabilities::{
    Availability, BackendOperation, CapabilityReport, OperationSet, OutputEnumerationGate,
    output_enumeration_gate,
};
use tessera_backend::operation::{Clock, OperationId, OperationTrace, TraceStage};
use tessera_backend::{DegradedReason, DiagnosticCode, OperationResult, Probe};
use tessera_backend_test_support::FakeClock;
use tessera_core::model::topology::{BUILTIN_CONNECTOR_PREFIXES, is_builtin_name};
#[test]
fn capability_report_and_probe_reject_unrelated_degradation_reasons() {
    let operations = OperationSet::from_slice(&[
        BackendOperation::WindowFocusRead,
        BackendOperation::OutputGeometryRead,
    ]);
    let degraded = [
        (
            BackendOperation::WindowFocusRead,
            DegradedReason::PhysicalOutputsOnly,
        ),
        (
            BackendOperation::OutputGeometryRead,
            DegradedReason::ShortcutInventoryUnreadable,
        ),
    ];
    let probe = Probe::available_degraded(operations, degraded.iter().cloned());
    assert!(probe.degraded_operations().is_empty());

    let report = CapabilityReport::from_operations_with_degradation(operations, &degraded);
    assert_eq!(
        report.availability(BackendOperation::WindowFocusRead),
        &Availability::Native
    );
    assert_eq!(
        report.availability(BackendOperation::OutputGeometryRead),
        &Availability::Native
    );
}

// ── 4. OperationResult discriminant invariants ───────────────────────────────

#[test]
fn applied_result_accessors_are_consistent() {
    use std::time::Instant;
    let now = Instant::now();
    let result: OperationResult<u32> = OperationResult::Applied {
        observed: 42u32,
        at: now,
    };
    assert!(result.is_applied());
    assert!(!result.is_pending());
    assert_eq!(result.observed(), Some(&42u32));
    assert_eq!(result.diagnostic(), None);
    assert_eq!(result.operation_id(), None);
}

#[test]
fn pending_confirmation_result_accessors_are_consistent() {
    use std::time::Instant;
    let id = OperationId(7);
    let deadline = Instant::now() + Duration::from_secs(2);
    let result: OperationResult<u32> = OperationResult::PendingConfirmation {
        operation_id: id,
        deadline,
    };
    assert!(!result.is_applied());
    assert!(result.is_pending());
    assert_eq!(result.observed(), None);
    assert_eq!(result.diagnostic(), None);
    assert_eq!(result.operation_id(), Some(id));
}

#[test]
fn denied_result_accessors_are_consistent() {
    let result: OperationResult<u32> = OperationResult::Denied {
        reason: DiagnosticCode::PermissionRequired,
    };
    assert!(!result.is_applied());
    assert!(!result.is_pending());
    assert_eq!(result.observed(), None);
    assert_eq!(
        result.diagnostic(),
        Some(DiagnosticCode::PermissionRequired)
    );
    assert_eq!(result.operation_id(), None);
}

#[test]
fn unsupported_result_accessors_are_consistent() {
    let result: OperationResult<u32> = OperationResult::Unsupported {
        reason: DiagnosticCode::OperationAbsent,
    };
    assert!(!result.is_applied());
    assert!(!result.is_pending());
    assert_eq!(result.diagnostic(), Some(DiagnosticCode::OperationAbsent));
}

#[test]
fn partial_result_with_observed_carries_the_value() {
    let result: OperationResult<u32> = OperationResult::Partial {
        observed: Some(99u32),
        detail: DiagnosticCode::IncompleteObservation,
    };
    assert!(!result.is_applied());
    assert_eq!(result.observed(), Some(&99u32));
    assert_eq!(
        result.diagnostic(),
        Some(DiagnosticCode::IncompleteObservation)
    );
}

#[test]
fn partial_result_without_observed_has_no_value() {
    let result: OperationResult<u32> = OperationResult::Partial {
        observed: None,
        detail: DiagnosticCode::ConfirmationTimeout,
    };
    assert!(!result.is_applied());
    assert_eq!(result.observed(), None);
    assert_eq!(
        result.diagnostic(),
        Some(DiagnosticCode::ConfirmationTimeout)
    );
}

// ── 5. OperationTrace + FakeClock invariants ─────────────────────────────────

#[test]
fn operation_trace_records_for_filters_by_operation_id() {
    let clock = FakeClock::new();
    let id_a = OperationId(1);
    let id_b = OperationId(2);
    let mut trace = OperationTrace::new();

    trace.record(id_a, TraceStage::Sent, &clock);
    trace.record(id_b, TraceStage::Sent, &clock);
    trace.record(id_a, TraceStage::Final, &clock);
    trace.record(id_b, TraceStage::Final, &clock);

    let for_a: Vec<_> = trace.records_for(id_a).collect();
    let for_b: Vec<_> = trace.records_for(id_b).collect();

    assert_eq!(for_a.len(), 2);
    assert_eq!(for_b.len(), 2);

    assert!(for_a.iter().all(|r| r.operation_id == id_a));
    assert!(for_b.iter().all(|r| r.operation_id == id_b));
}

#[test]
fn fake_clock_advances_deterministically_without_sleeping() {
    let clock = FakeClock::new();
    let t0 = clock.now();
    clock.advance(Duration::from_millis(100));
    let t1 = clock.now();
    clock.advance(Duration::from_millis(200));
    let t2 = clock.now();

    assert_eq!(t1 - t0, Duration::from_millis(100));
    assert_eq!(t2 - t1, Duration::from_millis(200));
}

// ── 5. Output-enumeration gate ─────────────────────────────────────────────

#[test]
fn the_gate_follows_the_versions_the_adapter_names() {
    let gate = |version| output_enumeration_gate(version, (1, 5), (1, 2));
    assert_eq!(gate(None), OutputEnumerationGate::Refused);
    assert_eq!(gate(Some((1, 1))), OutputEnumerationGate::Refused);
    assert_eq!(
        gate(Some((1, 4))),
        OutputEnumerationGate::Fallback(DegradedReason::PhysicalOutputsOnly)
    );
    assert_eq!(gate(Some((1, 5))), OutputEnumerationGate::Logical);
    assert_eq!(gate(Some((2, 0))), OutputEnumerationGate::Logical);
}

#[test]
fn a_built_in_output_is_recognized_for_every_shared_prefix() {
    for prefix in BUILTIN_CONNECTOR_PREFIXES {
        let connector = format!("{prefix}-1");
        assert!(is_builtin_name(&connector), "{connector} is built in");
    }
    for external in ["HDMI-1", "DP-1", "DP-1-eDP", "eDPX-1", "eDP", "edp-1"] {
        assert!(!is_builtin_name(external), "{external} is external");
    }
}
