// SPDX-License-Identifier: GPL-3.0-or-later
//! Exhaustive permutations and boundary tests for the `tessera-backend` crate.
//!
//! Validates:
//! - The operation-group support subsets, their capability reports, required operation checks,
//!   and an explicit answer for every operation, present or absent.
//! - Degraded and unavailable probe combinations.
//! - Registry selection behaviors with 0, 1, and duplicate/multiple registered backends.
//! - Required vs optional missing operation error paths.
//! - Frame extents expansion rules, asymmetries, and arithmetic overflow bounds.

use std::sync::atomic::{AtomicUsize, Ordering};

use tessera_backend::{
    Availability, BackendError, BackendEvent, BackendFactory, BackendOperation, BackendRegistry,
    BackendSession, BackendSlug, CapabilityReport, DegradedReason, DiagnosticCode,
    FACET_OPERATIONS, FrameExtents, GeometryOutcome, GeometryStatus, KeyChord, Modifiers,
    OperationResult, OperationSet, OutputId, OutputInfo, Probe, SessionDriver, ShortcutAction,
    Snapshot, TILING_REQUIRED, UnavailableReason, WindowFocusRequest, WindowId, WindowInfo,
    unknown_output, unsupported_operation, validate_required_operations,
};
use tessera_core::WorkspaceId;

use tessera_backend_test_support::contract::fakes::{
    FACET_DRIVER_INVENTORY_OPERATIONS, FACET_DRIVER_OPERATIONS, FACET_DRIVER_UNIMPLEMENTED_FACETS,
    FacetDriver, PRIMARY, leaked, rect,
};

const TEST_WINDOW: WindowId = WindowId::new(0x100001);
const TEST_WORKSPACE: WorkspaceId = WorkspaceId::new(0);
const TEST_OUTPUT: OutputId = OutputId::new(42);

fn test_snapshot() -> Snapshot {
    Snapshot {
        screen: rect(0, 0, 2560, 1440),
        active_window: Some(TEST_WINDOW),
        windows: vec![WindowInfo {
            window: TEST_WINDOW,
            frame: rect(0, 0, 1280, 1440),
            client: rect(0, 0, 1280, 1440),
            extents: Some(FrameExtents::default()),
            state: tessera_backend_test_support::ordinary(),
            membership: TEST_WORKSPACE.into(),
            output: Some(TEST_OUTPUT),
        }],
        workspace: TEST_WORKSPACE,
        workspaces: vec![TEST_WORKSPACE],
        elsewhere: tessera_core::observed::Observed::Known(Vec::new()),
        workspace_names: vec!["Workspace 1".to_owned()],
        workspace_keys: Vec::new(),
        outputs: vec![OutputInfo {
            identity: None,
            physical_size: tessera_core::PhysicalSize::Unknown(
                tessera_core::PhysicalUnknown::Unsupported,
            ),
            output: TEST_OUTPUT,
            name: "DP-1".to_owned(),
            frame: Some(rect(0, 0, 2560, 1440)),
            primary: true,
            connected: true,
            connector: None,
        }],
    }
}

/// A driver that implements none of the optional or required operation accessors,
/// returning `None` even if probe operations might have claimed them.
struct EmptyDriver;

impl SessionDriver for EmptyDriver {
    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        Ok(test_snapshot())
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        Ok(Vec::new())
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn session_operations(&self) -> OperationSet {
        // It implements no operation at all, not even the session contract.
        OperationSet::empty()
    }

    fn screen_space(&self) -> tessera_backend::ScreenSpace {
        tessera_backend::ScreenSpace::Root
    }
}

struct PermutationFactory {
    id: BackendSlug,
    probe: Probe,
    open_count: AtomicUsize,
    use_empty_driver: bool,
}

impl PermutationFactory {
    fn new(id: BackendSlug, probe: Probe) -> Self {
        Self {
            id,
            probe,
            open_count: AtomicUsize::new(0),
            use_empty_driver: false,
        }
    }

    fn with_empty_driver(id: BackendSlug, probe: Probe) -> Self {
        Self {
            id,
            probe,
            open_count: AtomicUsize::new(0),
            use_empty_driver: true,
        }
    }
}

impl BackendFactory for PermutationFactory {
    fn id(&self) -> BackendSlug {
        self.id
    }

    fn probe(&self) -> Probe {
        self.probe.clone()
    }

    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        self.open_count.fetch_add(1, Ordering::SeqCst);
        if self.use_empty_driver {
            Ok(Box::new(EmptyDriver))
        } else {
            Ok(Box::new(FacetDriver::new(
                probe.operations(),
                test_snapshot(),
            )))
        }
    }
}

/// The refusal every adapter gives for an operation it does not implement.
fn unsupported(operation: BackendOperation) -> BackendError {
    unsupported_operation(
        operation,
        tessera_backend::UnsupportedReason::NotImplemented,
    )
}

/// What the session answers for `operation`: `Ok` when it hands the operation out.
///
/// The match is exhaustive, so every operation must be judged by the
/// permutations below.
fn accessor(session: &BackendSession, operation: BackendOperation) -> Result<(), BackendError> {
    if !session.capabilities().operations().contains(operation) {
        return Err(unsupported(operation));
    }

    match operation {
        // The session serves the inventory, the window geometry, the window changes
        // and the output changes; there is no handle to ask for.
        BackendOperation::WindowEnumerate
        | BackendOperation::WindowObserve
        | BackendOperation::WindowGeometryRead
        | BackendOperation::OutputObserve => Ok(()),
        BackendOperation::WindowMove | BackendOperation::WindowResize => {
            session.geometry_request().map(drop)
        }
        BackendOperation::WindowUnmaximize => match session.window_maximize() {
            Ok(maximize) => maximize.unmaximize(TEST_WINDOW).map(drop),
            Err(_) => Err(unsupported(BackendOperation::WindowUnmaximize)),
        },
        BackendOperation::WindowMinimize => match session.window_minimize() {
            Ok(minimize) => minimize.minimize_window(TEST_WINDOW).map(drop),
            Err(_) => Err(unsupported(BackendOperation::WindowMinimize)),
        },
        BackendOperation::WindowMaximize => match session.window_maximize() {
            Ok(maximize) => maximize.maximize_window(TEST_WINDOW).map(drop),
            Err(_) => Err(unsupported(BackendOperation::WindowMaximize)),
        },
        BackendOperation::WindowFocusRead => session.window_focus_read().map(drop),
        BackendOperation::WindowFocusRequest => match session.window_focus_request() {
            Ok(focus) => focus.focus(TEST_WINDOW).map(drop),
            Err(_) => Err(unsupported(BackendOperation::WindowFocusRequest)),
        },
        BackendOperation::WorkspaceEnumerate | BackendOperation::WorkspaceObserve => {
            session.workspace_enumeration().map(drop)
        }
        BackendOperation::WorkspaceActivate => match session.workspace_activation() {
            Ok(workspaces) => workspaces.activate(TEST_WORKSPACE).map(drop),
            Err(_) => Err(unsupported(BackendOperation::WorkspaceActivate)),
        },
        BackendOperation::WindowWorkspaceMove => match session.window_workspace_move() {
            Ok(workspaces) => workspaces
                .move_window_to(TEST_WINDOW, TEST_WORKSPACE)
                .map(drop),
            Err(_) => Err(unsupported(BackendOperation::WindowWorkspaceMove)),
        },
        BackendOperation::WindowSticky => match session.window_sticky() {
            Ok(sticky) => sticky.set_window_sticky(TEST_WINDOW, true).map(drop),
            Err(_) => Err(unsupported(BackendOperation::WindowSticky)),
        },
        BackendOperation::OutputEnumerate => session.output_enumeration().map(drop),
        BackendOperation::OutputGeometryRead => session.output_geometry().map(drop),
        BackendOperation::GlobalHotkeyRegister => session.hotkey_register().map(drop),
        BackendOperation::GlobalHotkeyUnregister => session.hotkey_unregister().map(drop),
        BackendOperation::DecorationRead | BackendOperation::DecorationSet => {
            session.decorations().map(drop)
        }
        BackendOperation::WindowPick => session.picker().map(drop),
        BackendOperation::WindowAbove => session.window_above().map(drop),
        BackendOperation::WindowBackground => session.window_background().map(drop),
        // The shared gate serves this operation: Real-capable fakes hand out
        // the facet, fallback fakes refuse it.
        BackendOperation::WindowFullscreen => match session.window_fullscreen() {
            Ok(fullscreen) => fullscreen.set_fullscreen(TEST_WINDOW, true).map(drop),
            Err(_) => Err(unsupported(BackendOperation::WindowFullscreen)),
        },
        BackendOperation::WindowInspect => session.inspection().map(drop),
        BackendOperation::PointerRead => session.pointer_position().map(drop),
        BackendOperation::WindowSizeLimitsRead => session.window_size_limits().map(drop),
    }
}
// 1. Operation combinations and capabilities: every subset of `BackendOperation::ALL`
// ---------------------------------------------------------------------------

fn check_support_set(expected_support: OperationSet, label: &str) -> bool {
    let kinds: Vec<BackendOperation> = expected_support.iter().collect();
    assert_eq!(expected_support.count(), kinds.len());
    assert_eq!(expected_support.is_empty(), kinds.is_empty());
    assert_eq!(expected_support.iter().collect::<Vec<_>>(), kinds);

    for operation in BackendOperation::ALL {
        assert_eq!(
            expected_support.contains(operation),
            kinds.contains(&operation)
        );
        assert!(
            expected_support.with(operation).contains(operation),
            "{label}"
        );
        assert!(
            !expected_support.without(operation).contains(operation),
            "{label}"
        );
    }

    let expected_missing = expected_support.missing_tiling_requirements();
    match validate_required_operations(PRIMARY, expected_support) {
        Ok(()) => assert!(expected_missing.is_empty(), "{label}"),
        Err(BackendError::UnavailableBackend {
            id,
            reason: tessera_backend::UnavailableReason::MissingRequiredOperation { operation },
        }) => {
            assert_eq!(id, PRIMARY, "{label}");
            assert_eq!(
                Some(operation),
                expected_missing.first().copied(),
                "{label}"
            );
            assert!(!expected_support.contains(operation), "{label}");
        }
        Err(other) => panic!("unexpected error {other:?} for {label}"),
    }

    let caps = CapabilityReport::from_operations(expected_support);
    assert_eq!(caps.operations(), expected_support, "{label}");
    let unsupported = caps.unavailable();
    for operation in BackendOperation::ALL {
        let supported = expected_support.contains(operation);
        assert_eq!(caps.is_available(operation), supported, "{label}");
        assert_eq!(unsupported.contains(&operation), !supported, "{label}");
        let availability = caps.availability(operation);
        if supported {
            assert_eq!(*availability, Availability::Native, "{label}");
        } else {
            match availability {
                Availability::Unavailable => {}
                other => panic!("expected Unavailable, got {other:?} for {label}"),
            }
        }
    }

    let desc = caps.describe();
    for operation in BackendOperation::ALL {
        assert!(
            desc.contains(operation.as_str()),
            "describe() should mention {operation} for {label}"
        );
    }

    let factory = leaked(PermutationFactory::new(
        PRIMARY,
        Probe::available(expected_support),
    ));
    let registry = BackendRegistry::new().register(factory);
    let select_result = registry.select(None);
    if let Some(missing) = expected_missing.first().copied() {
        match select_result {
            Err(BackendError::UnavailableBackend {
                id,
                reason: tessera_backend::UnavailableReason::MissingRequiredOperation { operation },
            }) => {
                assert_eq!(id, PRIMARY, "{label}");
                assert_eq!(operation, missing, "{label}");
            }
            other => {
                panic!("expected MissingRequiredOperation for {missing}, got {other:?} ({label})")
            }
        }
        false
    } else {
        let session = select_result.expect("all required operations present");
        assert_eq!(session.id(), PRIMARY, "{label}");
        assert_eq!(session.capabilities(), caps, "{label}");

        for operation in BackendOperation::ALL {
            match accessor(&session, operation) {
                Ok(()) => assert!(
                    expected_support.contains(operation),
                    "{operation} was handed out without being declared, {label}"
                ),
                Err(BackendError::UnsupportedOperation {
                    operation: refused,
                    reason,
                }) => {
                    assert!(
                        !expected_support.contains(operation),
                        "{operation} was declared but refused, {label}"
                    );
                    assert_eq!(refused, operation, "{label}");
                    assert_eq!(reason, tessera_backend::UnsupportedReason::NotImplemented);
                }
                Err(other) => panic!("{operation} answered {other:?}, {label}"),
            }
        }

        let driver = FacetDriver::new(expected_support, test_snapshot());
        assert_eq!(
            driver.warp_pointer(TEST_WINDOW),
            Ok(OperationResult::Unsupported {
                reason: DiagnosticCode::OperationAbsent,
            }),
            "warp_pointer for {label}"
        );
        true
    }
}

#[test]
fn operation_group_support_combinations() {
    // A group is the unit a declaration is made of, so the sweep enumerates
    // groups: the six that hold an operation of the tiling minimum, and the
    // nine that do not. No assertion judges the joint presence of two
    // optional groups: the required-operation gate reads only the required
    // ones, and every other assertion is about one group at a time.
    let optional_set = groups_set(&optional_groups());
    let required_set = groups_set(&required_groups());

    let required_permutations = 1u32 << required_groups().len();
    assert_eq!(
        required_permutations,
        1 << 6,
        "the required combinations cover every subset"
    );
    let mut selected = 0;
    for bits in 0..required_permutations {
        let mut support = optional_set;
        for (index, group) in required_groups().iter().enumerate() {
            if bits & (1 << index) != 0 {
                support = OperationSet::from_slice(
                    &support
                        .iter()
                        .chain(group.iter().copied())
                        .collect::<Vec<_>>(),
                );
            }
        }
        if check_support_set(support, &format!("required {bits:06b}")) {
            selected += 1;
        }
    }
    assert_eq!(
        selected, 1,
        "exactly one required combination is selectable"
    );

    let optional_permutations = 1u32 << optional_groups().len();
    assert_eq!(
        optional_permutations,
        1 << 10,
        "the optional combinations cover every subset"
    );
    let mut selectable = 0;
    for bits in 0..optional_permutations {
        let mut support = required_set;
        for (index, group) in optional_groups().iter().enumerate() {
            if bits & (1 << index) != 0 {
                support = OperationSet::from_slice(
                    &support
                        .iter()
                        .chain(group.iter().copied())
                        .collect::<Vec<_>>(),
                );
            }
        }
        if check_support_set(support, &format!("optional {bits:08b}")) {
            selectable += 1;
        }
    }
    assert_eq!(
        selectable, optional_permutations,
        "every optional combination is selectable"
    );
}

#[test]
fn degraded_facets_reporting_and_session_behavior() {
    let all = OperationSet::from_slice(&FACET_DRIVER_OPERATIONS);
    let degraded_items = vec![
        (
            BackendOperation::OutputEnumerate,
            DegradedReason::PhysicalOutputsOnly,
        ),
        (
            BackendOperation::GlobalHotkeyRegister,
            DegradedReason::ShortcutInventoryUnreadable,
        ),
    ];

    let probe = Probe::available_degraded(all, degraded_items.clone());
    assert!(probe.is_available());
    assert_eq!(probe.reason(), None);
    assert_eq!(probe.operations(), all);
    assert_eq!(probe.degraded_operations().len(), 2);

    let caps = CapabilityReport::from_operations_with_degradation(all, &degraded_items);
    assert!(caps.is_available(BackendOperation::OutputEnumerate));
    assert!(caps.is_available(BackendOperation::GlobalHotkeyRegister));
    assert!(caps.is_available(BackendOperation::WindowFocusRead));

    match caps.availability(BackendOperation::OutputEnumerate) {
        Availability::Degraded(reason) => {
            assert_eq!(reason, &DegradedReason::PhysicalOutputsOnly);
            assert_eq!(
                caps.availability(BackendOperation::OutputEnumerate)
                    .degraded_reason(),
                Some(reason)
            );
            assert!(
                caps.availability(BackendOperation::OutputEnumerate)
                    .to_string()
                    .contains("degraded")
            );
        }
        other => panic!("expected Degraded, got {other:?}"),
    }

    match caps.availability(BackendOperation::GlobalHotkeyRegister) {
        Availability::Degraded(reason) => {
            assert_eq!(reason, &DegradedReason::ShortcutInventoryUnreadable)
        }
        other => panic!("expected Degraded, got {other:?}"),
    }

    assert_eq!(
        *caps.availability(BackendOperation::WindowFocusRead),
        Availability::Native
    );

    let factory = leaked(PermutationFactory::new(PRIMARY, probe));
    let session = BackendRegistry::new()
        .register(factory)
        .select(None)
        .expect("degraded required and optional operations must not block selection");

    assert_eq!(session.capabilities(), caps);
    assert!(session.geometry_request().is_ok());
    assert!(session.output_enumeration().is_ok());
}

#[test]
fn degraded_request_on_unsupported_facet_stays_unsupported() {
    let no_shortcuts = OperationSet::all().without(BackendOperation::GlobalHotkeyRegister);
    let degraded = vec![(
        BackendOperation::GlobalHotkeyRegister,
        DegradedReason::ShortcutInventoryUnreadable,
    )];

    let caps = CapabilityReport::from_operations_with_degradation(no_shortcuts, &degraded);
    assert!(!caps.is_available(BackendOperation::GlobalHotkeyRegister));
    match caps.availability(BackendOperation::GlobalHotkeyRegister) {
        Availability::Unavailable => {}
        other => panic!("expected Unavailable status, got {other:?}"),
    }
}

#[test]
fn probe_unavailable_properties() {
    let expected = UnavailableReason::DisplayConnectionFailed;
    let probe = Probe::unavailable(expected.clone());

    assert!(!probe.is_available());
    assert_eq!(probe.reason(), Some(&expected));
    assert!(probe.operations().is_empty());
    assert_eq!(probe.operations().count(), 0);
    assert!(probe.degraded_operations().is_empty());

    let factory = leaked(PermutationFactory::new(PRIMARY, probe));
    let registry = BackendRegistry::new().register(factory);

    let err = registry.select(None).unwrap_err();
    match err {
        BackendError::UnavailableBackend { id, reason } => {
            assert_eq!(id, PRIMARY);
            assert_eq!(reason, expected);
        }
        other => panic!("expected UnavailableBackend, got {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// 3. Selection behavior: 0, 1, and duplicate backend registrations
// ---------------------------------------------------------------------------
#[test]
fn selection_with_zero_backends() {
    let registry = BackendRegistry::new();
    assert!(registry.ids().is_empty());
    assert_eq!(format!("{registry:?}"), "BackendRegistry { backends: [] }");

    let err_none = registry.select(None).unwrap_err();
    assert_eq!(
        err_none,
        BackendError::NoAvailableBackend { reasons: vec![] }
    );

    let err_explicit = registry.select(Some(PRIMARY)).unwrap_err();
    assert_eq!(
        err_explicit,
        BackendError::UnsupportedBackend { id: PRIMARY }
    );
}

#[test]
fn duplicate_backend_registration_preserves_first_registration() {
    let factory1 = leaked(PermutationFactory::new(
        PRIMARY,
        Probe::available(OperationSet::from_slice(&FACET_DRIVER_OPERATIONS)),
    ));
    let factory2 = leaked(PermutationFactory::new(
        PRIMARY,
        Probe::unavailable(UnavailableReason::DisplayConnectionFailed),
    ));

    let registry = BackendRegistry::new().register(factory1).register(factory2);

    assert_eq!(registry.ids(), vec![PRIMARY]);

    let session = registry.select(None).expect("first factory was available");
    assert_eq!(session.id(), PRIMARY);
    assert_eq!(factory1.open_count.load(Ordering::SeqCst), 1);
    assert_eq!(factory2.open_count.load(Ordering::SeqCst), 0);
}

#[test]
fn duplicate_backend_registration_first_unavailable_is_retained() {
    let factory1 = leaked(PermutationFactory::new(
        PRIMARY,
        Probe::unavailable(UnavailableReason::DisplayScreenMissing),
    ));
    let factory2 = leaked(PermutationFactory::new(
        PRIMARY,
        Probe::available(OperationSet::from_slice(&FACET_DRIVER_OPERATIONS)),
    ));

    let registry = BackendRegistry::new().register(factory1).register(factory2);

    assert_eq!(registry.ids(), vec![PRIMARY]);

    let err = registry.select(None).unwrap_err();
    match err {
        BackendError::UnavailableBackend { id, reason } => {
            assert_eq!(id, PRIMARY);
            assert_eq!(reason, UnavailableReason::DisplayScreenMissing);
        }
        other => panic!("expected UnavailableBackend from factory1, got {other:?}"),
    }
    assert_eq!(factory1.open_count.load(Ordering::SeqCst), 0);
    assert_eq!(factory2.open_count.load(Ordering::SeqCst), 0);
}

// ---------------------------------------------------------------------------
// 4. Missing required vs optional facets, runtime missing facet error paths
// ---------------------------------------------------------------------------

#[test]
fn optional_facets_missing_error_details() {
    let required_only = OperationSet::from_slice(&BackendOperation::TILING_REQUIRED);
    let factory = leaked(PermutationFactory::new(
        PRIMARY,
        Probe::available(required_only),
    ));

    let session = BackendRegistry::new()
        .register(factory)
        .select(None)
        .expect("optional facets missing still allows session");

    let ws_err = session
        .workspace_enumeration()
        .err()
        .expect("workspaces missing");
    assert_eq!(
        ws_err.operation(),
        Some(BackendOperation::WorkspaceEnumerate)
    );
    match ws_err {
        BackendError::UnsupportedOperation { operation, reason } => {
            assert_eq!(operation, BackendOperation::WorkspaceEnumerate);
            assert_eq!(reason, tessera_backend::UnsupportedReason::NotImplemented);
        }
        other => panic!("expected UnsupportedOperation, got {other:?}"),
    }

    let sc_err = session.hotkey_register().err().expect("shortcuts missing");
    assert_eq!(
        sc_err.operation(),
        Some(BackendOperation::GlobalHotkeyRegister)
    );
    match sc_err {
        BackendError::UnsupportedOperation { operation, reason } => {
            assert_eq!(operation, BackendOperation::GlobalHotkeyRegister);
            assert_eq!(reason, tessera_backend::UnsupportedReason::NotImplemented);
        }
        other => panic!("expected UnsupportedOperation, got {other:?}"),
    }
}

#[test]
fn runtime_driver_missing_all_facets_returns_unsupported_operation() {
    let factory = leaked(PermutationFactory::with_empty_driver(
        PRIMARY,
        Probe::available(OperationSet::all()),
    ));

    let session = BackendRegistry::new()
        .register(factory)
        .select(None)
        .expect("selection passes due to probe");

    let geom_err = session.geometry_request().err().unwrap();
    assert_eq!(geom_err.operation(), Some(BackendOperation::WindowMove));
    assert!(matches!(
        geom_err,
        BackendError::UnsupportedOperation { .. }
    ));

    let focus_err = session.window_focus_read().err().unwrap();
    assert_eq!(
        focus_err.operation(),
        Some(BackendOperation::WindowFocusRead)
    );
    assert!(matches!(
        focus_err,
        BackendError::UnsupportedOperation { .. }
    ));

    let ws_err = session.workspace_enumeration().err().unwrap();
    assert_eq!(
        ws_err.operation(),
        Some(BackendOperation::WorkspaceEnumerate)
    );
    assert!(matches!(ws_err, BackendError::UnsupportedOperation { .. }));

    let out_err = session.output_enumeration().err().unwrap();
    assert_eq!(out_err.operation(), Some(BackendOperation::OutputEnumerate));
    assert!(matches!(out_err, BackendError::UnsupportedOperation { .. }));

    let sc_err = session.hotkey_register().err().unwrap();
    assert_eq!(
        sc_err.operation(),
        Some(BackendOperation::GlobalHotkeyRegister)
    );
    assert!(matches!(sc_err, BackendError::UnsupportedOperation { .. }));

    let inspection_err = session.inspection().err().unwrap();
    assert_eq!(
        inspection_err.operation(),
        Some(BackendOperation::WindowInspect)
    );

    let decorations_err = session.decorations().err().unwrap();
    assert_eq!(
        decorations_err.operation(),
        Some(BackendOperation::DecorationSet)
    );
}

#[test]
fn backend_error_variants_and_helpers() {
    // Malformed
    let malformed = BackendError::malformed("_NET_CLIENT_LIST", "expected u32 list");
    assert_eq!(malformed.operation(), None);
    assert!(malformed.to_string().contains("_NET_CLIENT_LIST"));
    assert!(malformed.to_string().contains("expected u32 list"));

    // Protocol
    let proto = BackendError::protocol(
        tessera_backend::BackendOperation::WindowMove,
        "BadWindow (invalid window parameter)",
    );
    assert_eq!(proto.operation(), None);
    assert!(proto.to_string().contains("window_move"));
    assert!(
        proto
            .to_string()
            .contains("BadWindow (invalid window parameter)")
    );

    // WindowGone
    let gone = BackendError::WindowGone {
        window: WindowId::new(0xdeadbeef),
    };
    assert_eq!(gone.operation(), None);
    assert!(gone.to_string().contains("3735928559"));

    // unsupported_operation helper
    let unsup = unsupported_operation(
        BackendOperation::WorkspaceActivate,
        tessera_backend::UnsupportedReason::NotImplemented,
    );
    assert_eq!(unsup.operation(), Some(BackendOperation::WorkspaceActivate));
    assert_eq!(
        unsup,
        BackendError::UnsupportedOperation {
            operation: BackendOperation::WorkspaceActivate,
            reason: tessera_backend::UnsupportedReason::NotImplemented
        }
    );

    // unknown_output helper
    let unk_out = unknown_output(OutputId::new(99));
    assert_eq!(
        unk_out.operation(),
        Some(BackendOperation::OutputGeometryRead)
    );

    // NoAvailableBackend formatting with multiple reasons
    let no_avail = BackendError::NoAvailableBackend {
        reasons: vec![
            (PRIMARY, UnavailableReason::DisplayConnectionFailed),
            (PRIMARY, UnavailableReason::ProtocolAtomsUnavailable),
        ],
    };
    assert!(no_avail.to_string().contains("primary"));
}

#[test]
fn backend_session_debug_and_accessors() {
    let factory = leaked(PermutationFactory::new(
        PRIMARY,
        Probe::available(OperationSet::from_slice(&FACET_DRIVER_OPERATIONS)),
    ));
    let session = BackendRegistry::new()
        .register(factory)
        .select(None)
        .expect("available");

    assert_eq!(session.id(), PRIMARY);
    assert_eq!(session.snapshot().unwrap().windows.len(), 1);
    assert_eq!(session.events().unwrap().len(), 1);
    let _driver_ref = session.driver();

    let debug_str = format!("{session:?}");
    assert!(debug_str.contains("BackendSession"));
    assert!(debug_str.contains("primary"));
    assert!(debug_str.contains("capabilities"));
}

// ---------------------------------------------------------------------------
// 5. Frame extents expansion rules, calculations, and boundary overflows
// ---------------------------------------------------------------------------

#[test]
fn frame_extents_calculations_and_asymmetries() {
    // Zero extents
    let zero_extents = FrameExtents::new(0, 0, 0, 0);
    assert_eq!(zero_extents.horizontal(), 0);
    assert_eq!(zero_extents.vertical(), 0);
    let client = rect(100, 150, 800, 600);
    assert_eq!(zero_extents.expand(client), Some(client));

    // Symmetrical extents
    let sym_extents = FrameExtents::new(12, 12, 34, 34);
    assert_eq!(sym_extents.horizontal(), 24);
    assert_eq!(sym_extents.vertical(), 68);
    let expanded_sym = sym_extents.expand(client).unwrap();
    assert_eq!(expanded_sym.x(), 100 - 12);
    assert_eq!(expanded_sym.y(), 150 - 34);
    assert_eq!(expanded_sym.width(), 800 + 24);
    assert_eq!(expanded_sym.height(), 600 + 68);

    // Asymmetrical extents, with narrow side and bottom borders.
    let neutral_extents = FrameExtents::new(4, 6, 28, 5);
    assert_eq!(neutral_extents.horizontal(), 10);
    assert_eq!(neutral_extents.vertical(), 33);
    let expanded_neutral = neutral_extents.expand(client).unwrap();
    assert_eq!(expanded_neutral.x(), 96);
    assert_eq!(expanded_neutral.y(), 122);
    assert_eq!(expanded_neutral.width(), 810);
    assert_eq!(expanded_neutral.height(), 633);

    // Expanding from negative coordinates
    let neg_client = rect(-500, -300, 400, 300);
    let expanded_neg = neutral_extents.expand(neg_client).unwrap();
    assert_eq!(expanded_neg.x(), -504);
    assert_eq!(expanded_neg.y(), -328);
    assert_eq!(expanded_neg.width(), 410);
    assert_eq!(expanded_neg.height(), 333);

    // Crossing 0 from positive into negative
    let edge_client = rect(3, 10, 100, 100);
    let expanded_edge = neutral_extents.expand(edge_client).unwrap();
    assert_eq!(expanded_edge.x(), -1);
    assert_eq!(expanded_edge.y(), -18);
    assert_eq!(expanded_edge.width(), 110);
    assert_eq!(expanded_edge.height(), 133);
}

#[test]
fn frame_extents_overflow_and_bounds_checking() {
    let client = rect(0, 0, 100, 100);

    // Left extent exceeds i32::MAX
    let extents_left_huge = FrameExtents::new(u32::MAX, 0, 0, 0);
    assert_eq!(extents_left_huge.expand(client), None);

    // Top extent exceeds i32::MAX
    let extents_top_huge = FrameExtents::new(0, 0, u32::MAX, 0);
    assert_eq!(extents_top_huge.expand(client), None);

    // Horizontal width addition overflows u32
    let extents_horiz_overflow = FrameExtents::new(100, 100, 0, 0);
    let wide_client = rect(0, 0, u32::MAX - 50, 100);
    assert_eq!(extents_horiz_overflow.expand(wide_client), None);

    // Vertical height addition overflows u32
    let extents_vert_overflow = FrameExtents::new(0, 0, 100, 100);
    let tall_client = rect(0, 0, 100, u32::MAX - 50);
    assert_eq!(extents_vert_overflow.expand(tall_client), None);
}

// ---------------------------------------------------------------------------
// 8. GeometryOutcome and GeometryStatus terminal mismatch permutations
// ---------------------------------------------------------------------------

#[test]
fn geometry_status_and_outcome_permutations() {
    let r1 = rect(0, 0, 100, 100);
    let r2 = rect(0, 0, 120, 100);

    for (status, expected_success, expected_terminal) in [
        (GeometryStatus::Applied, true, false),
        (GeometryStatus::Clamped, false, true),
        (GeometryStatus::Rejected, false, true),
        (GeometryStatus::Suppressed, false, true),
    ] {
        assert_eq!(status.is_success(), expected_success);
        assert_eq!(
            status.is_refusal(),
            matches!(status, GeometryStatus::Clamped | GeometryStatus::Rejected)
        );
        let outcome = GeometryOutcome::new(TEST_WINDOW, r1, r2, status);
        assert_eq!(outcome.is_success(), expected_success);
        assert_eq!(outcome.is_terminal_mismatch(), expected_terminal);

        let s = outcome.to_string();
        assert!(s.contains(status.as_str()));
    }
}

// ---------------------------------------------------------------------------
// 9. OutputId stable hashing and workspace identifiers
// ---------------------------------------------------------------------------

#[test]
fn output_id_and_workspace_id_invariants() {
    let out1 = OutputId::from_stable_key("eDP-1");
    let out2 = OutputId::from_stable_key("eDP-1");
    let out3 = OutputId::from_stable_key("HDMI-1");

    assert_eq!(out1, out2);
    assert_ne!(out1, out3);
    assert_eq!(out1.raw(), out2.raw());

    let ws0 = WorkspaceId::new(0);
    let ws1 = WorkspaceId::new(1);
    assert_ne!(ws0, ws1);
}

// ---------------------------------------------------------------------------
// 10. Modifiers and KeyChord permutations
// ---------------------------------------------------------------------------

#[test]
fn modifiers_and_keychords() {
    assert!(Modifiers::NONE.is_empty());
    assert_eq!(Modifiers::NONE.as_str(), "");

    let m_all = Modifiers {
        control: true,
        alt: true,
        shift: true,
        super_key: true,
    };
    assert!(!m_all.is_empty());
    assert_eq!(m_all.as_str(), "ctrl+alt+shift+super");

    let chord_plain = KeyChord {
        key: "space".to_owned(),
        modifiers: Modifiers::NONE,
    };
    assert_eq!(chord_plain.to_string(), "space");

    let chord_with_mods = KeyChord {
        key: "Return".to_owned(),
        modifiers: Modifiers {
            control: true,
            alt: false,
            shift: false,
            super_key: true,
        },
    };
    assert_eq!(chord_with_mods.to_string(), "ctrl+super+Return");
}

// ---------------------------------------------------------------------------
// 12. ShortcutAction vocabulary derives from the core action table
// ---------------------------------------------------------------------------

/// The backend names no action id of its own.
///
/// Every fixed action id the backend resolves comes from the core table, and
/// the layout selection family comes from the core's layout selection table.
/// A backend id the core does not own would be a command the core cannot
/// resolve, so the two vocabularies must not drift apart.
#[test]
fn backend_shortcut_vocabulary_is_the_core_vocabulary() {
    use strum::IntoEnumIterator;
    let commands = tessera_core::actions::CustomCommand::iter().map(<&str>::from);
    for id in tessera_core::actions::ids::ALL
        .iter()
        .copied()
        .chain(commands)
    {
        let action = ShortcutAction::from_key(id)
            .unwrap_or_else(|| panic!("`{id}` must be a backend shortcut action"));
        assert_eq!(action.as_str(), id, "`{id}` must round trip");
    }

    // The layout selection family: the core owns the ids and the layouts they
    // name, so the backend resolves them through that table.
    let definitions = tessera_core::actions::layout_selection_definitions();
    for definition in definitions {
        let action = ShortcutAction::from_key(definition.id)
            .unwrap_or_else(|| panic!("`{}` must be a backend shortcut action", definition.id));
        assert_eq!(
            action.as_str(),
            definition.id,
            "`{} must round trip",
            definition.id
        );
        assert_eq!(
            tessera_core::actions::layout_selection_layout(definition.id),
            Some(definition.layout)
        );
    }

    for layout in tessera_core::layout::LayoutId::ALL {
        let key = format!("select-{}-layout", layout.key());
        let action = ShortcutAction::from_key(&key).unwrap();
        assert_eq!(action, ShortcutAction::SelectLayout(layout));
        assert_eq!(action.as_str(), key);
    }
    assert!(ShortcutAction::from_key("select-not-a-layout").is_none());
}

// ---------------------------------------------------------------------------
// 14. The shared fakes declare exactly the operations they expose
// ---------------------------------------------------------------------------

/// The operation groups one session handle serves: the session contract's own
/// inventory group, the output changes its event stream carries, and the
/// `FACET_OPERATIONS` row of every facet the double implements.
///
/// One handle cannot answer two operations independently, so a group is the
/// unit a declaration is made of: a group is declared whole or not at all.
fn operation_groups() -> Vec<&'static [BackendOperation]> {
    let mut groups = vec![
        FACET_DRIVER_INVENTORY_OPERATIONS,
        &[BackendOperation::OutputObserve][..],
    ];
    for (facet, operations) in FACET_OPERATIONS {
        if !FACET_DRIVER_UNIMPLEMENTED_FACETS.contains(facet) && !groups.contains(operations) {
            groups.push(operations);
        }
    }
    groups
}

/// The groups that hold an operation of the tiling minimum (§3.2).
fn required_groups() -> Vec<&'static [BackendOperation]> {
    operation_groups()
        .into_iter()
        .filter(|group| {
            group
                .iter()
                .any(|operation| TILING_REQUIRED.contains(operation))
        })
        .collect()
}

/// The groups the tiling minimum does not read.
fn optional_groups() -> Vec<&'static [BackendOperation]> {
    operation_groups()
        .into_iter()
        .filter(|group| {
            !group
                .iter()
                .any(|operation| TILING_REQUIRED.contains(operation))
        })
        .collect()
}

/// The operations of every group, as one set.
fn groups_set(groups: &[&[BackendOperation]]) -> OperationSet {
    let mut operations = Vec::new();
    for group in groups {
        operations.extend(group.iter().copied());
    }
    OperationSet::from_slice(&operations)
}

/// Every subset of the operation groups, as a declared operation set.
fn group_subsets() -> Vec<OperationSet> {
    let groups = operation_groups();
    let total = 1u32 << groups.len();
    let mut subsets = Vec::with_capacity(total as usize);
    for bits in 0..total {
        let mut operations = Vec::new();
        for (index, group) in groups.iter().enumerate() {
            if bits & (1 << index) != 0 {
                operations.extend(group.iter().copied());
            }
        }
        subsets.push(OperationSet::from_slice(&operations));
    }
    subsets
}

/// A fake that hands out fewer operations than it declares makes a capability
/// report lie, and one that hands out more makes the session serve an
/// operation the report calls unsupported.
#[test]
fn the_shared_fakes_expose_exactly_what_they_declare() {
    for declared in group_subsets() {
        let driver = FacetDriver::new(declared, test_snapshot());
        assert_eq!(
            tessera_backend_test_support::contract::declaration_mismatches(declared, &driver),
            Vec::<String>::new(),
            "declared {declared:?}"
        );
    }

    // `EmptyDriver` lies on purpose, for
    // `runtime_driver_missing_all_facets_returns_unsupported_operation`: the
    // check names every operation it claims and does not expose.
    assert_eq!(
        tessera_backend_test_support::contract::declaration_mismatches(
            OperationSet::all(),
            &EmptyDriver
        ),
        BackendOperation::ALL
            .map(|operation| format!("{operation}.declared-not-exposed"))
            .to_vec()
    );
    // The other way round: an operation handed out under a report that calls it
    // unsupported is named too; each operation dropped from the report is named.
    let everything = FacetDriver::new(
        OperationSet::from_slice(&FACET_DRIVER_OPERATIONS),
        test_snapshot(),
    );
    assert_eq!(
        tessera_backend_test_support::contract::declaration_mismatches(
            OperationSet::from_slice(&FACET_DRIVER_OPERATIONS)
                .without(BackendOperation::GlobalHotkeyRegister)
                .without(BackendOperation::GlobalHotkeyUnregister),
            &everything
        ),
        vec![
            "global_hotkey_register.exposed-not-declared".to_owned(),
            "global_hotkey_unregister.exposed-not-declared".to_owned(),
        ]
    );
}

#[test]
fn probe_keeps_window_inspect_permission_degradation() {
    let probe = Probe::available_degraded(
        OperationSet::all(),
        [(
            BackendOperation::WindowInspect,
            DegradedReason::InputControlPermissionMissing,
        )],
    );

    assert_eq!(
        probe.degraded_operations(),
        &[(
            BackendOperation::WindowInspect,
            DegradedReason::InputControlPermissionMissing
        )]
    );
}
#[test]
fn probe_and_report_keep_every_xfwm4_output_degradation() {
    let degraded = [
        (
            BackendOperation::OutputEnumerate,
            DegradedReason::PhysicalOutputsOnly,
        ),
        (
            BackendOperation::OutputGeometryRead,
            DegradedReason::PhysicalOutputsOnly,
        ),
        (
            BackendOperation::OutputObserve,
            DegradedReason::PhysicalOutputsOnly,
        ),
    ];
    let operations = OperationSet::all();
    let probe = Probe::available_degraded(operations, degraded.iter().cloned());

    assert_eq!(probe.degraded_operations(), &degraded);

    let report = CapabilityReport::from_operations_with_degradation(operations, &degraded);
    for (operation, reason) in degraded {
        assert_eq!(
            report.availability(operation).degraded_reason(),
            Some(&reason)
        );
    }
}

#[test]
fn probe_and_report_keep_xfwm4_shortcut_degradation() {
    let degraded = [(
        BackendOperation::GlobalHotkeyRegister,
        DegradedReason::ShortcutInventoryUnreadable,
    )];
    let operations = OperationSet::all();
    let probe = Probe::available_degraded(operations, degraded.iter().cloned());

    assert_eq!(probe.degraded_operations(), &degraded);

    let report = CapabilityReport::from_operations_with_degradation(operations, &degraded);
    assert_eq!(
        report
            .availability(BackendOperation::GlobalHotkeyRegister)
            .degraded_reason(),
        Some(&DegradedReason::ShortcutInventoryUnreadable)
    );
}

#[test]
fn probe_and_report_keep_macos_move_and_kwin_integration_degradations() {
    let degraded = [
        (
            BackendOperation::WindowMove,
            DegradedReason::InputControlPermissionMissing,
        ),
        (
            BackendOperation::WindowInspect,
            DegradedReason::InputControlPermissionMissing,
        ),
        (
            BackendOperation::GlobalHotkeyRegister,
            DegradedReason::IntegrationDrifted {
                kind: tessera_backend::IntegrationKind::CompositorScript,
            },
        ),
    ];
    let operations = OperationSet::all();
    let probe = Probe::available_degraded(operations, degraded.iter().cloned());

    assert_eq!(probe.degraded_operations(), &degraded);

    let report = CapabilityReport::from_operations_with_degradation(operations, &degraded);
    for (operation, reason) in degraded {
        assert_eq!(
            report.availability(operation).degraded_reason(),
            Some(&reason)
        );
    }
}
