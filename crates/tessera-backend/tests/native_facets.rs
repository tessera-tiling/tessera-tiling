// SPDX-License-Identifier: GPL-3.0-or-later
//! Native unit tests for the capability facet registry in `tessera-backend`.
//!
//! Validates:
//! (1) query for unsupported capabilities returns explicit `Unavailable` or `Degraded` without panics;
//! (2) capability set permutation operations preserve atomicity;
//! (3) static registration of backend capabilities matches declared compile-time facets;
//! (4) dynamic queries return truthful results without mock echoes.

use std::collections::HashSet;
use std::sync::Mutex;

use tessera_backend::{
    Availability, BackendError, BackendEvent, BackendFactory, BackendOperation, BackendRegistry,
    BackendSession, BackendSlug, CapabilityReport, Decorations, DegradedReason, FrameExtents,
    GeometryOutcome, GeometryRequest, GeometryStatus, OperationResult, OperationSet, OutputId,
    OutputInfo, Probe, ScreenSpace, SessionDriver, Snapshot, UnavailableReason, WindowId,
    WindowInfo,
};
use tessera_core::WorkspaceId;
use tessera_core::geometry::Rect;

use tessera_backend_test_support::FakeClock;
use tessera_backend_test_support::contract::fakes::{
    FACET_DRIVER_OPERATIONS, FacetDriver, PRIMARY, StubFactory, leaked, rect, required_operations,
};

const TEST_WIN: WindowId = WindowId::new(0x20_0001);
const TEST_WS: WorkspaceId = WorkspaceId::new(0);
const TEST_OUT: OutputId = OutputId::new(101);

fn make_test_snapshot() -> Snapshot {
    Snapshot {
        screen: rect(0, 0, 1920, 1080),
        active_window: Some(TEST_WIN),
        windows: vec![WindowInfo {
            window: TEST_WIN,
            frame: rect(0, 0, 960, 1080),
            client: rect(0, 0, 960, 1080),
            extents: Some(FrameExtents::default()),
            state: tessera_backend_test_support::ordinary(),
            membership: TEST_WS.into(),
            output: Some(TEST_OUT),
        }],
        workspace: TEST_WS,
        workspaces: vec![TEST_WS],
        elsewhere: tessera_core::observed::Observed::Known(Vec::new()),
        workspace_names: vec!["Workspace 1".to_owned()],
        workspace_keys: Vec::new(),
        outputs: vec![OutputInfo {
            identity: None,
            physical_size: tessera_core::PhysicalSize::Unknown(
                tessera_core::PhysicalUnknown::Unsupported,
            ),
            output: TEST_OUT,
            name: "eDP-1".to_owned(),
            frame: Some(rect(0, 0, 1920, 1080)),
            primary: true,
            connected: true,
            connector: None,
        }],
    }
}

fn open_session(id: BackendSlug, probe: Probe, driver: Box<dyn SessionDriver>) -> BackendSession {
    struct DynamicFactory {
        id: BackendSlug,
        probe: Probe,
        driver: Mutex<Option<Box<dyn SessionDriver>>>,
    }
    impl BackendFactory for DynamicFactory {
        fn id(&self) -> BackendSlug {
            self.id
        }
        fn probe(&self) -> Probe {
            self.probe.clone()
        }
        fn open(&self, _probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
            Ok(self
                .driver
                .lock()
                .unwrap()
                .take()
                .expect("open called once"))
        }
    }
    let factory = leaked(DynamicFactory {
        id,
        probe,
        driver: Mutex::new(Some(driver)),
    });
    BackendRegistry::new()
        .register(factory)
        .select(Some(id))
        .expect("select succeeds")
}

// ===========================================================================
// Requirement 1: Query for unsupported capabilities returns explicit
// Unavailable or Degraded without panics
// ===========================================================================

#[test]
fn unsupported_capability_query_returns_explicit_unsupported_without_panics() {
    let capabilities = CapabilityReport::from_operations(OperationSet::empty());

    assert_eq!(capabilities.operations(), OperationSet::empty());
    assert_eq!(
        capabilities.unavailable().len(),
        BackendOperation::ALL.len()
    );

    for operation in BackendOperation::ALL {
        assert!(!capabilities.is_available(operation));
        let status = capabilities.availability(operation);
        match status {
            Availability::Unavailable => {}
            other => panic!("expected Unavailable for {operation}, got {other:?}"),
        }
    }

    let description = capabilities.describe();
    for operation in BackendOperation::ALL {
        assert!(description.contains(operation.as_str()));
        assert!(description.contains("unavailable"));
    }
}

#[test]
fn degraded_capability_query_returns_explicit_degraded_without_panics() {
    let support = OperationSet::from_slice(&[
        BackendOperation::WindowGeometryRead,
        BackendOperation::OutputEnumerate,
        BackendOperation::GlobalHotkeyRegister,
    ]);
    // Each reason pairs with the operation it degrades.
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

    let capabilities = CapabilityReport::from_operations_with_degradation(support, &degraded_items);

    assert!(capabilities.is_available(BackendOperation::WindowGeometryRead));
    assert_eq!(
        capabilities.availability(BackendOperation::WindowGeometryRead),
        &Availability::Native
    );

    assert!(capabilities.is_available(BackendOperation::OutputEnumerate));
    match capabilities.availability(BackendOperation::OutputEnumerate) {
        Availability::Degraded(reason) => {
            assert_eq!(reason, &DegradedReason::PhysicalOutputsOnly);
        }
        other => panic!("expected Degraded for OutputEnumerate, got {other:?}"),
    }

    assert!(capabilities.is_available(BackendOperation::GlobalHotkeyRegister));
    match capabilities.availability(BackendOperation::GlobalHotkeyRegister) {
        Availability::Degraded(reason) => {
            assert_eq!(reason, &DegradedReason::ShortcutInventoryUnreadable);
        }
        other => panic!("expected Degraded for GlobalHotkeyRegister, got {other:?}"),
    }

    let desc = capabilities.describe();
    let expected = format!(
        "{}=degraded ({})",
        BackendOperation::OutputEnumerate.as_str(),
        DegradedReason::PhysicalOutputsOnly
    );
    assert!(desc.contains(&expected));
}

#[test]
fn unsupported_session_accessors_return_typed_error_without_panics() {
    let probe_operations = OperationSet::from_slice(&BackendOperation::TILING_REQUIRED)
        .with(BackendOperation::WorkspaceEnumerate)
        .with(BackendOperation::WorkspaceObserve);
    let driver_operations = probe_operations
        .without(BackendOperation::OutputEnumerate)
        .without(BackendOperation::OutputGeometryRead)
        .without(BackendOperation::OutputObserve);
    let driver = Box::new(required_operations().with_operations(driver_operations));
    let probe = Probe::available(probe_operations);
    let session = open_session(PRIMARY, probe, driver);

    assert!(session.geometry_request().is_ok());
    assert!(session.window_focus_read().is_ok());
    assert!(session.workspace_enumeration().is_ok());

    let outputs_err = session
        .output_enumeration()
        .err()
        .expect("outputs must fail");
    assert_eq!(
        outputs_err.operation(),
        Some(BackendOperation::OutputEnumerate)
    );
    assert!(matches!(
        outputs_err,
        BackendError::UnsupportedOperation {
            operation: BackendOperation::OutputEnumerate,
            ..
        }
    ));

    let shortcuts_err = session
        .hotkey_register()
        .err()
        .expect("shortcuts must fail");
    assert_eq!(
        shortcuts_err.operation(),
        Some(BackendOperation::GlobalHotkeyRegister)
    );

    let inspection_err = session.inspection().err().expect("inspection must fail");
    assert_eq!(
        inspection_err.operation(),
        Some(BackendOperation::WindowInspect)
    );

    let decorations_err = session.decorations().err().expect("decorations must fail");
    assert_eq!(
        decorations_err.operation(),
        Some(BackendOperation::DecorationSet)
    );

    let picker_err = session.picker().err().expect("picker must fail");
    assert_eq!(picker_err.operation(), Some(BackendOperation::WindowPick));
}

#[test]
fn probe_unavailable_query_returns_explicit_unavailable_without_panics() {
    let probe = Probe::unavailable(UnavailableReason::DisplayConnectionFailed);
    assert!(!probe.is_available());
    assert_eq!(probe.operations(), OperationSet::empty());
    assert_eq!(
        probe.reason(),
        Some(&UnavailableReason::DisplayConnectionFailed)
    );

    let factory = leaked(StubFactory { id: PRIMARY, probe });

    let registry = BackendRegistry::new().register(factory);
    let select_err = registry
        .select(Some(PRIMARY))
        .expect_err("unavailable probe must reject select");

    match select_err {
        BackendError::UnavailableBackend { id, reason } => {
            assert_eq!(id, PRIMARY);
            assert_eq!(reason, UnavailableReason::DisplayConnectionFailed);
        }
        other => panic!("expected UnavailableBackend, got {other:?}"),
    }
}

// ===========================================================================
// Requirement 2: Capability set permutation operations preserve atomicity
// ===========================================================================

#[test]
fn capability_set_with_and_without_preserve_atomicity() {
    let empty = OperationSet::empty();
    assert!(empty.is_empty());
    assert_eq!(empty.count(), 0);

    let with_geo = empty.with(BackendOperation::WindowGeometryRead);
    assert!(empty.is_empty(), "original empty set must remain untouched");
    assert_eq!(empty.count(), 0);
    assert!(!empty.contains(BackendOperation::WindowGeometryRead));

    assert!(!with_geo.is_empty());
    assert_eq!(with_geo.count(), 1);
    assert!(with_geo.contains(BackendOperation::WindowGeometryRead));

    let idempotent_geo = with_geo.with(BackendOperation::WindowGeometryRead);
    assert_eq!(idempotent_geo, with_geo);
    assert_eq!(idempotent_geo.count(), 1);

    let without_geo = with_geo.without(BackendOperation::WindowGeometryRead);
    assert_eq!(without_geo, empty);
    assert_eq!(without_geo.count(), 0);

    let idempotent_without = empty.without(BackendOperation::WindowGeometryRead);
    assert_eq!(idempotent_without, empty);
}

#[test]
fn capability_set_permutations_are_strictly_commutative() {
    let all = BackendOperation::ALL;
    for &k1 in &all {
        for &k2 in &all {
            let s1 = OperationSet::empty().with(k1).with(k2);
            let s2 = OperationSet::empty().with(k2).with(k1);
            assert_eq!(
                s1, s2,
                "addition permutation ({k1:?}, {k2:?}) must be commutative"
            );

            let r1 = OperationSet::all().without(k1).without(k2);
            let r2 = OperationSet::all().without(k2).without(k1);
            assert_eq!(
                r1, r2,
                "removal permutation ({k1:?}, {k2:?}) must be commutative"
            );
        }
    }
}

/// Every property one subset (bit `i` of `mask` = `ALL[i]` present) must satisfy.
fn assert_subset_roundtrip(mask: u32) {
    let all_kinds = BackendOperation::ALL;

    let mut forward_kinds = Vec::new();
    let mut reverse_kinds = Vec::new();

    for (i, kind) in all_kinds.iter().enumerate() {
        if (mask & (1 << i)) != 0 {
            forward_kinds.push(*kind);
        }
    }
    for (i, kind) in all_kinds.iter().enumerate().rev() {
        if (mask & (1 << i)) != 0 {
            reverse_kinds.push(*kind);
        }
    }

    let from_forward = OperationSet::from_slice(&forward_kinds);
    let from_reverse = OperationSet::from_slice(&reverse_kinds);

    let mut folded_forward = OperationSet::empty();
    for &k in &forward_kinds {
        folded_forward = folded_forward.with(k);
    }

    let mut folded_reverse = OperationSet::empty();
    for &k in &reverse_kinds {
        folded_reverse = folded_reverse.with(k);
    }

    assert_eq!(from_forward, from_reverse);
    assert_eq!(from_forward, folded_forward);
    assert_eq!(from_forward, folded_reverse);

    assert_eq!(from_forward.count(), forward_kinds.len());
    assert_eq!(from_forward.is_empty(), forward_kinds.is_empty());

    let iterated: Vec<BackendOperation> = from_forward.iter().collect();
    assert_eq!(iterated, forward_kinds);

    let caps = CapabilityReport::from_operations(from_forward);
    assert_eq!(caps.operations(), from_forward);

    let has_all_required = BackendOperation::TILING_REQUIRED
        .iter()
        .all(|req| from_forward.contains(*req));
    assert_eq!(
        from_forward.missing_tiling_requirements().is_empty(),
        has_all_required
    );

    let mut unwound = from_forward;
    for &k in &forward_kinds {
        unwound = unwound.without(k);
    }
    assert_eq!(unwound, OperationSet::empty());
}

#[test]
fn capability_set_roundtrip_edge_subsets() {
    // Empty, full, every single operation and every full-minus-one subset: the
    // boundaries of the bitset, without enumerating every mask.
    let n = BackendOperation::ALL.len();
    assert!(
        n < u32::BITS as usize,
        "a u32 subset mask must reach every operation, got {n}"
    );
    let all = (1u32 << n) - 1;
    for mask in [0, all]
        .into_iter()
        .chain((0..n).map(|i| 1 << i))
        .chain((0..n).map(|i| all & !(1 << i)))
    {
        assert_subset_roundtrip(mask);
    }
}

// ===========================================================================
// Requirement 3: Static registration of backend capabilities matches
// declared compile-time facets
// ===========================================================================

#[test]
fn static_registration_matches_declared_compile_time_facets() {
    static COMPILED_OPERATIONS: &[BackendOperation] = &FACET_DRIVER_OPERATIONS;
    static COMPILED_FACTORY: StubFactory = StubFactory {
        id: PRIMARY,
        probe: Probe::available(OperationSet::from_slice(COMPILED_OPERATIONS)),
    };

    let registry = BackendRegistry::new().register(&COMPILED_FACTORY);
    assert_eq!(registry.ids(), vec![PRIMARY]);

    let session = registry
        .select(Some(PRIMARY))
        .expect("static registered backend should be selectable");

    assert_eq!(session.id(), PRIMARY);
    let expected_operations = OperationSet::from_slice(COMPILED_OPERATIONS);
    assert_eq!(session.capabilities().operations(), expected_operations);

    for operation in BackendOperation::ALL {
        let declared = COMPILED_OPERATIONS.contains(&operation);
        assert_eq!(
            session.capabilities().is_available(operation),
            declared,
            "capability status for {operation} did not match static compile-time declaration"
        );
    }
}

// ===========================================================================
// Requirement 4: Dynamic queries return truthful results without mock echoes
// ===========================================================================

/// A driver that truthful exposes ONLY geometry, even if a mock probe claims
/// full support for all facets.
struct TruthfulSubsetDriver {
    snapshot: Snapshot,
    last_applied_rect: Mutex<Option<Rect>>,
    clock: FakeClock,
}

impl TruthfulSubsetDriver {
    fn new(snapshot: Snapshot) -> Self {
        Self {
            snapshot,
            last_applied_rect: Mutex::new(None),
            clock: FakeClock::new(),
        }
    }
}

impl SessionDriver for TruthfulSubsetDriver {
    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        Ok(self.snapshot.clone())
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        Ok(Vec::new())
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn screen_space(&self) -> ScreenSpace {
        ScreenSpace::OutputRelative
    }

    fn held_windows(&self) -> HashSet<WindowId> {
        let mut set = HashSet::new();
        set.insert(TEST_WIN);
        set
    }

    fn builtin_output(&self) -> Option<OutputId> {
        Some(TEST_OUT)
    }

    fn geometry_request(&self) -> Option<&dyn GeometryRequest> {
        Some(self)
    }
}

impl GeometryRequest for TruthfulSubsetDriver {
    fn request(
        &self,
        window: WindowId,
        target: Rect,
    ) -> Result<OperationResult<GeometryOutcome>, BackendError> {
        let mut guard = self.last_applied_rect.lock().unwrap();
        *guard = Some(target);
        Ok(OperationResult::applied(
            GeometryOutcome::new(window, target, target, GeometryStatus::Applied),
            &self.clock,
        ))
    }
}

#[test]
fn dynamic_queries_reflect_driver_truth_rejecting_false_probe_claims() {
    let probe_claiming_all = Probe::available(OperationSet::all());
    let truthful_driver = Box::new(TruthfulSubsetDriver::new(make_test_snapshot()));

    let session = open_session(PRIMARY, probe_claiming_all, truthful_driver);

    // Dynamic queries to driver properties must return driver's actual truth:
    assert_eq!(session.screen_space(), ScreenSpace::OutputRelative);
    assert_eq!(session.builtin_output(), Some(TEST_OUT));
    assert!(session.held_windows().contains(&TEST_WIN));

    // Geometry is implemented: calling it dynamically exercises real driver method
    let geom = session
        .geometry_request()
        .expect("geometry request is implemented");
    let target_rect = rect(10, 20, 500, 400);
    let OperationResult::Applied {
        observed: outcome, ..
    } = geom
        .request(TEST_WIN, target_rect)
        .expect("request should succeed")
    else {
        panic!("request should be applied");
    };
    assert_eq!(outcome.status, GeometryStatus::Applied);
    assert_eq!(outcome.requested, target_rect);
    assert_eq!(outcome.effective, target_rect);

    // Optional operations NOT implemented by driver MUST return UnsupportedOperation.
    assert!(matches!(
        session.window_focus_read(),
        Err(BackendError::UnsupportedOperation {
            operation: BackendOperation::WindowFocusRead,
            ..
        })
    ));
    assert!(matches!(
        session.workspace_enumeration(),
        Err(BackendError::UnsupportedOperation {
            operation: BackendOperation::WorkspaceEnumerate,
            ..
        })
    ));
    assert!(matches!(
        session.output_enumeration(),
        Err(BackendError::UnsupportedOperation {
            operation: BackendOperation::OutputEnumerate,
            ..
        })
    ));
    assert!(matches!(
        session.hotkey_register(),
        Err(BackendError::UnsupportedOperation {
            operation: BackendOperation::GlobalHotkeyRegister,
            ..
        })
    ));
    assert!(matches!(
        session.inspection(),
        Err(BackendError::UnsupportedOperation {
            operation: BackendOperation::WindowInspect,
            ..
        })
    ));
    assert!(matches!(
        session.decorations(),
        Err(BackendError::UnsupportedOperation {
            operation: BackendOperation::DecorationSet,
            ..
        })
    ));
    assert!(matches!(
        session.picker(),
        Err(BackendError::UnsupportedOperation {
            operation: BackendOperation::WindowPick,
            ..
        })
    ));
}

#[test]
fn dynamic_queries_reflect_live_driver_mutations_without_mock_caches() {
    let mut initial_snap = make_test_snapshot();
    let initial_rect = rect(0, 0, 1920, 1080);
    initial_snap.screen = initial_rect;

    let all_operations = OperationSet::all();
    let driver = Box::new(FacetDriver::new(all_operations, initial_snap));
    let probe = Probe::available(all_operations);
    let session = open_session(PRIMARY, probe, driver);

    let initial_read = session.snapshot().expect("snapshot must succeed");
    assert_eq!(initial_read.screen, initial_rect);

    // Exercise decorations mutation through dynamic facet accessor
    let dec = session.decorations().expect("decorations supported");
    assert!(dec.set_decorations(TEST_WIN, Decorations::Hidden).is_ok());

    // Exercise picker through dynamic facet accessor
    let pick = session.picker().expect("picker supported");
    assert!(pick.begin_pick().is_ok());
    assert!(pick.cancel_pick().is_ok());
}

#[test]
fn dynamic_multi_session_isolation_without_shared_mock_echoes() {
    let snap1 = make_test_snapshot();
    let mut snap2 = make_test_snapshot();
    let win2 = WindowId::new(0x99_0002);
    snap2.active_window = Some(win2);

    let required = OperationSet::from_slice(&BackendOperation::TILING_REQUIRED);
    let all_operations = OperationSet::all();
    let driver1 = Box::new(FacetDriver::new(required, snap1));
    let driver2 = Box::new(FacetDriver::new(all_operations, snap2));

    let probe1 = Probe::available(required);
    let probe2 = Probe::available(all_operations);

    let session1 = open_session(PRIMARY, probe1, driver1);
    let session2 = open_session(PRIMARY, probe2, driver2);

    assert_eq!(session1.snapshot().unwrap().active_window, Some(TEST_WIN));
    assert_eq!(session2.snapshot().unwrap().active_window, Some(win2));

    assert!(session1.decorations().is_err());
    assert!(session2.decorations().is_ok());
}
