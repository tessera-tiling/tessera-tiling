// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_backend::{BackendError, BackendOperation, OperationSet};
use tessera_backend_bridge::{
    BRIDGE_OPERATIONS, CommandKind, IpcFault, MAX_SNAPSHOT_PAGES, MAX_WINDOWS_PER_PAGE,
};

#[test]
fn bridge_limits_are_the_backend_contract_values() {
    assert_eq!(MAX_WINDOWS_PER_PAGE, 256);
    assert_eq!(MAX_SNAPSHOT_PAGES, 1024);
    assert_eq!(MAX_WINDOWS_PER_PAGE, tessera_backend::MAX_WINDOWS_PER_PAGE);
    assert_eq!(MAX_SNAPSHOT_PAGES, tessera_backend::MAX_SNAPSHOT_PAGES);
}

#[test]
fn the_bridges_implement_the_tiling_minimum_and_every_shared_command() {
    let implemented = BRIDGE_OPERATIONS;
    let commands = CommandKind::ALL
        .into_iter()
        .filter(|kind| *kind != CommandKind::SetWindowDecoration)
        .flat_map(CommandKind::operations)
        .copied();
    for operation in BackendOperation::TILING_REQUIRED
        .into_iter()
        .chain(commands)
    {
        assert!(
            implemented.contains(operation),
            "{operation} is not implemented"
        );
    }
    assert!(!implemented.contains(BackendOperation::DecorationSet));
    // The facet derivation and the command table name the same operations.
    let table = CommandKind::ALL
        .into_iter()
        .filter(|kind| *kind != CommandKind::SetWindowDecoration)
        .flat_map(CommandKind::operations)
        .copied()
        .fold(OperationSet::tiling_required(), OperationSet::with);
    assert_eq!(implemented, table);
    assert!(
        OperationSet::tiling_required()
            .iter()
            .all(|op| implemented.contains(op))
    );
}

#[test]
fn a_fault_is_a_failed_request_for_the_caller() {
    let error = BackendError::from(IpcFault::IncompatibleVersion {
        found: 0,
        expected: 1,
    });
    assert_eq!(error.code(), tessera_backend::DiagnosticCode::RequestFailed);
}
