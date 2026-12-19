// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(unused_imports)]
use tessera_backend::registry::BackendSlug;
use tessera_backend::*;

// `CapabilityReport` and `OperationSet` index by `operation as usize`: the
// derived variant list must stay in discriminant order, which an explicit
// discriminant on any variant would break.
#[test]
fn all_is_in_discriminant_order() {
    for (index, operation) in BackendOperation::ALL.iter().enumerate() {
        assert_eq!(*operation as usize, index, "{operation} is out of order");
    }
}

#[test]
fn the_tiling_minimum_is_the_operation_set_of_the_plan() {
    for operation in BackendOperation::TILING_REQUIRED {
        assert!(operation.is_required_for_tiling());
    }
    assert!(!BackendOperation::WorkspaceActivate.is_required_for_tiling());
    assert!(!BackendOperation::DecorationSet.is_required_for_tiling());
}

#[test]
fn exactly_the_state_changing_operations_are_mutations() {
    const MUTATIONS: [BackendOperation; 15] = [
        BackendOperation::WindowMove,
        BackendOperation::WindowResize,
        BackendOperation::WindowUnmaximize,
        BackendOperation::WindowMinimize,
        BackendOperation::WindowMaximize,
        BackendOperation::WindowFocusRequest,
        BackendOperation::WorkspaceActivate,
        BackendOperation::WindowWorkspaceMove,
        BackendOperation::WindowSticky,
        BackendOperation::GlobalHotkeyRegister,
        BackendOperation::GlobalHotkeyUnregister,
        BackendOperation::DecorationSet,
        BackendOperation::WindowAbove,
        BackendOperation::WindowBackground,
        BackendOperation::WindowFullscreen,
    ];
    for operation in BackendOperation::ALL {
        assert_eq!(
            operation.is_mutation(),
            MUTATIONS.contains(&operation),
            "{operation}"
        );
    }
}

#[test]
fn a_set_without_a_minimal_operation_misses_exactly_that_requirement() {
    let set = OperationSet::all().without(BackendOperation::WindowMove);
    assert_eq!(
        set.missing_tiling_requirements(),
        vec![BackendOperation::WindowMove]
    );
}

#[test]
fn a_report_never_claims_more_than_the_declared_set() {
    let operations = OperationSet::from_slice(&[
        BackendOperation::WindowEnumerate,
        BackendOperation::WindowMove,
    ]);
    let report = CapabilityReport::from_operations(operations);
    assert!(report.is_available(BackendOperation::WindowMove));
    assert!(!report.is_available(BackendOperation::WindowResize));
    assert_eq!(report.operations(), operations);
    assert_eq!(report.unavailable().len(), BackendOperation::ALL.len() - 2);
}

#[test]
fn an_absent_operation_is_a_fact_not_english_prose() {
    let report = CapabilityReport::from_operations(OperationSet::empty());
    assert_eq!(
        report.availability(BackendOperation::WindowMove),
        &Availability::Unavailable
    );
    assert_eq!(
        validate_required_operations(BackendSlug::new("test"), OperationSet::empty()),
        Err(BackendError::missing_required_operation(
            BackendSlug::new("test"),
            BackendOperation::WindowEnumerate,
        ))
    );
}

#[test]
fn a_degraded_operation_stays_available_and_keeps_its_reason() {
    let operations = OperationSet::from_slice(&[BackendOperation::GlobalHotkeyRegister]);
    let report = CapabilityReport::from_operations_with_degradation(
        operations,
        &[(
            BackendOperation::GlobalHotkeyRegister,
            DegradedReason::ShortcutInventoryUnreadable,
        )],
    );
    assert!(report.is_available(BackendOperation::GlobalHotkeyRegister));
    assert_eq!(
        report
            .availability(BackendOperation::GlobalHotkeyRegister)
            .degraded_reason(),
        Some(&DegradedReason::ShortcutInventoryUnreadable)
    );
}

#[test]
fn the_session_contract_serves_the_inventory_geometry_and_changes() {
    let session_contract: Vec<BackendOperation> = BackendOperation::ALL
        .into_iter()
        .filter(|operation| operation.is_session_contract())
        .collect();
    assert_eq!(
        session_contract,
        [
            BackendOperation::WindowEnumerate,
            BackendOperation::WindowObserve,
            BackendOperation::WindowGeometryRead,
        ]
    );
}

#[test]
fn a_set_missing_one_tiling_operation_never_validates() {
    let missing = OperationSet::tiling_required().without(BackendOperation::WindowMove);
    assert_eq!(
        validate_required_operations(BackendSlug::new("test"), missing),
        Err(BackendError::missing_required_operation(
            BackendSlug::new("test"),
            BackendOperation::WindowMove,
        ))
    );
    assert!(
        validate_required_operations(BackendSlug::new("test"), OperationSet::tiling_required())
            .is_ok()
    );
}
