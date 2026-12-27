// SPDX-License-Identifier: GPL-3.0-or-later
//! Registry, capability-report, and session-contract tests.
//!
//! These tests never touch a window system: they exercise the compiled-in registry seam with
//! stub factories, so backend selection, required-facet validation, and the
//! capability report are provable without a display server.

use tessera_backend::{
    Availability, BackendError, BackendEvent, BackendFactory, BackendOperation, BackendRegistry,
    BackendSlug, CapabilityReport, DegradedReason, FrameExtents, GeometryRequest, GeometryStatus,
    OperationSet, OutputEnumeration, OutputGeometry, Probe, SessionDriver, SessionFacts, Snapshot,
    UnavailableReason, WindowFocusRead, WindowId,
};
use tessera_backend_test_support::contract;
use tessera_core::WorkspaceId;

use tessera_backend_test_support::contract::fakes::{
    FACET_DRIVER_INVENTORY_OPERATIONS, FACET_DRIVER_OPERATIONS, FacetDriver, PRIMARY, SECONDARY,
    StubFactory, leaked, rect, required_operations, snapshot,
};

const WINDOW: WindowId = WindowId::new(0x4a00001);
const WORKSPACE: WorkspaceId = WorkspaceId::new(0);

static STUB_FACTORY: StubFactory = StubFactory {
    id: PRIMARY,
    probe: Probe::available(OperationSet::from_slice(&FACET_DRIVER_OPERATIONS)),
};
#[test]
fn successful_cache_retries_failures_and_reuses_only_successes() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let cache = tessera_backend::registry::SuccessfulCache::<u32>::default();
    let attempts = AtomicUsize::new(0);
    let failed = cache.get_or_try_init(|| -> Result<Arc<u32>, &'static str> {
        attempts.fetch_add(1, Ordering::SeqCst);
        Err("initial open failed")
    });
    assert_eq!(failed, Err("initial open failed"));

    let first = cache
        .get_or_try_init(|| -> Result<Arc<u32>, &'static str> {
            attempts.fetch_add(1, Ordering::SeqCst);
            Ok(Arc::new(42))
        })
        .expect("retry succeeds");
    let cached = cache
        .get_or_try_init(|| -> Result<Arc<u32>, &'static str> {
            panic!("a successful value is reused")
        })
        .expect("cached success");

    assert!(Arc::ptr_eq(&first, &cached));
    assert_eq!(attempts.load(Ordering::SeqCst), 2);
}

#[test]
fn factory_permission_status_defaults_to_not_required() {
    assert_eq!(
        STUB_FACTORY.permission_status(),
        tessera_backend::PermissionStatus::NotRequired
    );
}

/// A connected observer: its integration component is absent, so normal
/// selection never opens it, while inspection still works.
struct Connected;

impl BackendFactory for Connected {
    fn id(&self) -> BackendSlug {
        SECONDARY
    }
    fn probe(&self) -> Probe {
        Probe::unavailable(UnavailableReason::IntegrationAbsent {
            kind: tessera_backend::IntegrationKind::ShellExtension,
        })
    }
    fn open(&self, _: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        unreachable!("normal selection must not open an absent integration")
    }
    fn open_inspection(&self) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(FacetDriver::new(
            OperationSet::from_slice(&FACET_DRIVER_OPERATIONS),
            snapshot(),
        )))
    }
}

fn connected_observer_registry() -> BackendRegistry {
    BackendRegistry::new().register(leaked(Connected))
}

#[test]
fn a_connected_observer_asks_again_once_the_interval_passed_and_not_before() {
    use std::time::Duration;
    let registry = connected_observer_registry();

    // A long interval: one signal for the connection, none on the ticks after it.
    let held = registry
        .select_unreachable_with(
            Duration::from_secs(86_400),
            std::sync::Arc::new(tessera_backend::operation::SystemClock),
        )
        .expect("unreachable session");
    held.tick().unwrap();
    assert!(held.take_reconnected(), "the connection raises the signal");
    for _ in 0..5 {
        held.tick().unwrap();
    }
    assert!(!held.take_reconnected(), "no signal inside the interval");

    // An interval that has passed: the connected observer asks again on its next tick.
    let due = registry
        .select_unreachable_with(
            Duration::ZERO,
            std::sync::Arc::new(tessera_backend::operation::SystemClock),
        )
        .expect("unreachable session");
    for round in 0..3 {
        due.tick().unwrap();
        assert!(due.take_reconnected(), "round {round}: asked again");
    }
}

#[test]
fn unreachable_session_only_signals_that_its_observer_reconnected() {
    let session = connected_observer_registry()
        .select_unreachable()
        .expect("preferences can observe reconnection");
    assert!(session.capabilities().operations().is_empty());
    assert!(session.geometry_request().is_err());
    assert!(session.window_focus_request().is_err());
    assert!(
        matches!(session.snapshot(), Err(BackendError::NoInventory)),
        "an unreachable session invents no screen"
    );
    assert!(!session.take_reconnected(), "nothing observed yet");
    let tick = session.tick().expect("tick");
    assert!(
        tick.snapshot.is_none() && tick.events.is_empty(),
        "what the observer reads is never passed on"
    );
    assert!(session.take_reconnected(), "the observer saw the component");
    assert!(!session.take_reconnected(), "the signal is read once");
}

/// An adapter whose compositor script is not connected for `reason`, as KWin's is before its
/// script says hello: only its inspection session can dial it again.
struct ScriptRefused(UnavailableReason);

impl BackendFactory for ScriptRefused {
    fn id(&self) -> BackendSlug {
        SECONDARY
    }
    fn probe(&self) -> Probe {
        Probe::unavailable(self.0.clone())
    }
    fn open(&self, _: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        unreachable!("normal selection must not open a script that is not connected")
    }
    fn open_inspection(&self) -> Result<Box<dyn SessionDriver>, BackendError> {
        Connected.open_inspection()
    }
}

fn script_registry(reason: UnavailableReason) -> BackendRegistry {
    BackendRegistry::new().register(leaked(ScriptRefused(reason)))
}

#[test]
fn a_script_that_never_connected_leaves_a_session_that_waits_and_reselects_when_it_does() {
    let registry = script_registry(UnavailableReason::IntegrationAbsent {
        kind: tessera_backend::IntegrationKind::CompositorScript,
    });
    assert!(registry.select(None).is_err(), "the script is not there");
    let session = registry
        .select_unreachable()
        .expect("the daemon stays up without the script");
    assert!(
        session.capabilities().operations().is_empty(),
        "it claims nothing"
    );
    assert!(matches!(session.snapshot(), Err(BackendError::NoInventory)));
    assert!(!session.take_reconnected(), "nothing observed yet");
    session
        .tick()
        .expect("a tick without the script is not a failure");
    assert!(session.take_reconnected(), "the script came: select again");
}

#[test]
fn both_integrations_keep_the_daemon_waiting() {
    use tessera_backend::IntegrationKind::{CompositorScript, ShellExtension};
    for kind in [CompositorScript, ShellExtension] {
        for reason in [
            UnavailableReason::IntegrationAbsent { kind },
            UnavailableReason::IntegrationIncompatible {
                kind,
                detail: "old".into(),
            },
            UnavailableReason::PeerUnverified {
                kind,
                detail: "who".into(),
            },
            UnavailableReason::PeerRefused {
                kind,
                detail: "no".into(),
            },
        ] {
            assert!(
                script_registry(reason.clone()).select_unreachable().is_ok(),
                "{reason:?}"
            );
        }
    }
    assert!(
        script_registry(UnavailableReason::WindowManagerCheckAbsent)
            .select_unreachable()
            .is_err()
    );
}

#[test]
fn inspection_capabilities_include_real_adapter_operations() {
    let operations =
        OperationSet::from_slice(&FACET_DRIVER_OPERATIONS).with(BackendOperation::WindowInspect);
    let factory = leaked(StubFactory::available(PRIMARY, operations));
    let session = BackendRegistry::new()
        .register(factory)
        .select_inspection()
        .expect("inspection session opens without normal backend selection");

    assert_eq!(session.capabilities().operations(), operations);
}

/// An adapter that is not connected itself but can learn what a running peer offers: its normal
/// probe refuses, its inspection probe reports the peer's operations.
struct ReadsPeer;

impl BackendFactory for ReadsPeer {
    fn id(&self) -> BackendSlug {
        SECONDARY
    }
    fn probe(&self) -> Probe {
        Probe::unavailable(UnavailableReason::IntegrationAbsent {
            kind: tessera_backend::IntegrationKind::CompositorScript,
        })
    }
    fn probe_inspection(&self) -> Probe {
        Probe::available(OperationSet::from_slice(&[
            BackendOperation::WindowEnumerate,
        ]))
    }
    fn open(&self, _: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        unreachable!("normal selection must not open an absent integration")
    }
    fn open_inspection(&self) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(FacetDriver::new(
            OperationSet::from_slice(FACET_DRIVER_INVENTORY_OPERATIONS)
                .with(BackendOperation::WindowInspect),
            snapshot(),
        )))
    }
}

#[test]
fn inspection_reports_what_the_adapter_learned_from_a_running_peer() {
    let session = BackendRegistry::new()
        .register(leaked(ReadsPeer))
        .select_inspection()
        .expect("the inspection session opens");

    let capabilities = session.capabilities();
    assert!(capabilities.is_available(BackendOperation::WindowEnumerate));
    assert!(capabilities.is_available(BackendOperation::WindowInspect));
    assert!(!capabilities.is_available(BackendOperation::WindowMove));
}

#[test]
fn normal_selection_still_refuses_an_adapter_whose_own_probe_is_unavailable() {
    let registry = BackendRegistry::new().register(leaked(ReadsPeer));
    assert!(
        registry.select(None).is_err(),
        "the inspection probe must not leak into normal selection"
    );
}

#[test]
fn selects_the_compiled_in_backend() {
    let registry = BackendRegistry::new().register(&STUB_FACTORY);

    assert_eq!(registry.ids(), vec![PRIMARY]);

    let session = registry
        .select(None)
        .expect("the only compiled-in backend is available");
    assert_eq!(session.id(), PRIMARY);
    assert_eq!(session.id().as_str(), "primary");
    assert!(
        session
            .capabilities()
            .is_available(BackendOperation::WindowGeometryRead)
    );
}

#[test]
fn explicit_selection_uses_the_requested_backend() {
    let registry = BackendRegistry::new().register(&STUB_FACTORY);
    let session = registry
        .select(Some(PRIMARY))
        .expect("the stub backend is compiled in");
    assert_eq!(session.id(), PRIMARY);
}

#[test]
fn requested_backend_that_is_not_compiled_in_fails() {
    let registry = BackendRegistry::new();
    let error = registry
        .select(Some(PRIMARY))
        .expect_err("no factory is registered");
    assert_eq!(error, BackendError::UnsupportedBackend { id: PRIMARY });
    assert!(error.to_string().contains("primary"));
}

#[test]
fn unavailable_backend_reports_the_probe_reason() {
    let registry = BackendRegistry::new().register(leaked(StubFactory::unavailable(
        PRIMARY,
        UnavailableReason::WrongWindowManager {
            expected: "Stub",
            found: "openbox".to_owned(),
        },
    )));

    let error = registry
        .select(None)
        .expect_err("the probe rejected this session");
    match &error {
        BackendError::UnavailableBackend { id, reason } => {
            assert_eq!(*id, PRIMARY);
            assert!(
                matches!(reason, UnavailableReason::WrongWindowManager { found, .. } if found == "openbox"),
                "reason was {reason:?}"
            );
        }
        other => panic!("expected UnavailableBackend, got {other:?}"),
    }

    let error = registry
        .select(Some(PRIMARY))
        .expect_err("explicit selection must fail too");
    assert!(matches!(error, BackendError::UnavailableBackend { .. }));
}

#[test]
fn selection_without_any_registered_backend_reports_no_candidate() {
    let registry = BackendRegistry::new();
    let error = registry.select(None).expect_err("nothing to select");
    assert_eq!(error, BackendError::NoAvailableBackend { reasons: vec![] });
    assert!(registry.ids().is_empty());
}

#[test]
fn missing_required_facet_fails_with_an_explicit_reason() {
    let missing = BackendOperation::TILING_REQUIRED[0];
    let available = leaked(StubFactory::available(
        PRIMARY,
        OperationSet::from_slice(&BackendOperation::TILING_REQUIRED).without(missing),
    ));
    let registry = BackendRegistry::new().register(available);

    let error = registry
        .select(None)
        .expect_err("tiling operation is required");
    match &error {
        BackendError::UnavailableBackend {
            id,
            reason: tessera_backend::UnavailableReason::MissingRequiredOperation { operation },
        } => {
            assert_eq!(*id, PRIMARY);
            assert_eq!(*operation, missing);
        }
        other => panic!("expected MissingRequiredOperation, got {other:?}"),
    }
    assert_eq!(error.operation(), Some(missing));
    assert!(!error.to_string().is_empty());
}

#[test]
fn a_session_without_any_facet_is_never_returned() {
    let registry = BackendRegistry::new().register(leaked(StubFactory::available(
        PRIMARY,
        OperationSet::empty(),
    )));
    let error = registry
        .select(None)
        .expect_err("a session with no facets cannot tile");
    assert_eq!(
        error,
        BackendError::missing_required_operation(PRIMARY, BackendOperation::WindowEnumerate)
    );
}

#[test]
fn optional_facets_may_be_missing_without_failing_selection() {
    let minimal = leaked(StubFactory::available(
        PRIMARY,
        OperationSet::tiling_required(),
    ));
    let session = BackendRegistry::new()
        .register(minimal)
        .select(None)
        .expect("shortcuts are optional");

    assert!(
        !session
            .capabilities()
            .is_available(BackendOperation::WindowPick)
    );
    assert!(
        !session
            .capabilities()
            .is_available(BackendOperation::GlobalHotkeyRegister)
    );
    // Explicit unsupported result instead of a silent no-op.
    let error = session.picker().err().expect("picker is absent");
    assert_eq!(error.operation(), Some(BackendOperation::WindowPick));
    assert!(session.hotkey_register().is_err());
}

#[test]
fn degraded_supported_facets_stay_selectable_and_are_reported() {
    let degraded = leaked(StubFactory {
        id: PRIMARY,
        probe: Probe::available_degraded(
            OperationSet::from_slice(&FACET_DRIVER_OPERATIONS),
            [(
                BackendOperation::OutputEnumerate,
                DegradedReason::PhysicalOutputsOnly,
            )],
        ),
    });
    let session = BackendRegistry::new()
        .register(degraded)
        .select(None)
        .expect("degraded outputs remain usable");
    assert!(
        session
            .capabilities()
            .is_available(BackendOperation::OutputEnumerate)
    );
    assert_eq!(
        session
            .capabilities()
            .availability(BackendOperation::OutputEnumerate),
        &Availability::Degraded(DegradedReason::PhysicalOutputsOnly)
    );
}

#[test]
fn capability_report_matches_implemented_facets() {
    for offset in 0..BackendOperation::ALL.len() {
        for bits in 0u8..32 {
            let mut facets = OperationSet::empty();
            for index in 0..5 {
                if bits & (1 << index) != 0 {
                    facets = facets.with(
                        BackendOperation::ALL[(offset + index) % BackendOperation::ALL.len()],
                    );
                }
            }
            let capabilities = CapabilityReport::from_operations(facets);
            for kind in BackendOperation::ALL {
                assert_eq!(
                    capabilities.is_available(kind),
                    facets.contains(kind),
                    "{kind} mismatch for support bitmask {bits:05b} at {offset}"
                );
                match capabilities.availability(kind) {
                    Availability::Native => assert!(facets.contains(kind)),
                    Availability::Degraded(_) => {
                        assert!(facets.contains(kind));
                    }
                    Availability::Unavailable => {
                        assert!(!facets.contains(kind));
                    }
                }
            }
            assert_eq!(capabilities.operations(), facets);
        }
    }
}

#[test]
fn session_snapshot_and_events_delegate_to_the_driver() {
    let session = BackendRegistry::new()
        .register(&STUB_FACTORY)
        .select(None)
        .expect("available");

    let snapshot = session.snapshot().expect("stub snapshot");
    assert_eq!(snapshot.windows.len(), 1);
    assert_eq!(snapshot.active_window, Some(WINDOW));
    assert_eq!(snapshot.workspaces, vec![WORKSPACE]);
    assert_eq!(snapshot.outputs[0].name, "HDMI-1");
    assert!(snapshot.window(WINDOW).is_some());
    assert!(snapshot.window(WindowId::new(1)).is_none());

    let events = session.events().expect("stub events");
    assert_eq!(
        events,
        vec![BackendEvent::ActiveWindowChanged(Some(WINDOW))]
    );
}

#[test]
fn geometry_facet_reports_requested_and_effective_frames() {
    let session = BackendRegistry::new()
        .register(&STUB_FACTORY)
        .select(None)
        .expect("available");
    let geometry = session
        .geometry_request()
        .expect("geometry operation present");
    let target = rect(-1920, 0, 1280, 1024);
    let result = geometry.request(WINDOW, target).expect("stub accepts");
    let tessera_backend::OperationResult::Applied { observed, .. } = result else {
        panic!("exact frame should be applied");
    };
    assert_eq!(observed.requested, target);
    assert_eq!(observed.effective, target);
    assert_eq!(observed.status, GeometryStatus::Applied);
    assert!(observed.is_success());
    assert!(!observed.is_terminal_mismatch());
}

#[test]
fn facet_support_round_trips_and_formats() {
    let facets = OperationSet::all()
        .without(BackendOperation::GlobalHotkeyRegister)
        .with(BackendOperation::WindowMove);
    assert!(facets.contains(BackendOperation::WindowMove));
    assert!(!facets.contains(BackendOperation::GlobalHotkeyRegister));
    assert_eq!(
        facets.iter().collect::<Vec<_>>(),
        BackendOperation::ALL
            .into_iter()
            .filter(|op| *op != BackendOperation::GlobalHotkeyRegister)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        BackendOperation::OutputEnumerate.as_str(),
        "output_enumerate"
    );
    assert!(BackendOperation::TILING_REQUIRED.contains(&BackendOperation::WindowMove));
    assert!(!BackendOperation::TILING_REQUIRED.contains(&BackendOperation::GlobalHotkeyRegister));
    assert_eq!(
        OperationSet::from_slice(&BackendOperation::TILING_REQUIRED),
        OperationSet::empty()
            .with(BackendOperation::WindowEnumerate)
            .with(BackendOperation::WindowObserve)
            .with(BackendOperation::WindowGeometryRead)
            .with(BackendOperation::WindowMove)
            .with(BackendOperation::WindowResize)
            .with(BackendOperation::WindowFocusRead)
            .with(BackendOperation::OutputEnumerate)
            .with(BackendOperation::OutputGeometryRead)
            .with(BackendOperation::OutputObserve)
    );
    assert_eq!(OperationSet::all().count(), BackendOperation::ALL.len());
    assert!(OperationSet::all().missing_tiling_requirements().is_empty());
}

/// A backend whose windows report no frame extents, as one with no
/// server-side decoration to measure (a compositor-side or sandboxed one) would.
struct UnknownExtentsFactory;

impl BackendFactory for UnknownExtentsFactory {
    fn id(&self) -> BackendSlug {
        PRIMARY
    }

    fn probe(&self) -> Probe {
        Probe::available(OperationSet::from_slice(&FACET_DRIVER_OPERATIONS))
    }

    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        let mut unknown = snapshot();
        unknown.windows[0].extents = None;
        Ok(Box::new(FacetDriver::new(probe.operations(), unknown)))
    }
}

#[test]
fn unknown_extents_reach_the_session_consumers_unchanged() {
    // The only production code between a driver and a caller is the session
    // and the `Snapshot` accessors, and no production consumer reads
    // `WindowInfo::extents` yet (the inventory diff ignores it), so this
    // proves the pass-through: a window the backend could not measure is
    // still unknown, not zero, once it reaches the caller. The reading
    // itself is tested in its adapter.
    let session = BackendRegistry::new()
        .register(leaked(UnknownExtentsFactory))
        .select(None)
        .expect("the stub backend is available");
    let snapshot = session.snapshot().expect("stub snapshot");

    assert_eq!(snapshot.window(WINDOW).expect("window").extents, None);
    assert_eq!(snapshot.windows[0].extents, None);

    // A backend that measured a frame with no decoration says so explicitly.
    let measured = BackendRegistry::new()
        .register(&STUB_FACTORY)
        .select(None)
        .expect("the stub backend is available")
        .snapshot()
        .expect("stub snapshot");
    assert_eq!(
        measured.window(WINDOW).expect("window").extents,
        Some(FrameExtents::default())
    );
}

/// A driver whose coordinates are relative to each window's output, as a
/// compositor that places windows per output may report them.
struct RelativeDriver {
    required: FacetDriver,
}

impl SessionDriver for RelativeDriver {
    fn session_operations(&self) -> OperationSet {
        self.required.session_operations()
    }
    fn geometry_request(&self) -> Option<&dyn GeometryRequest> {
        self.required.geometry_request()
    }
    fn window_focus_read(&self) -> Option<&dyn WindowFocusRead> {
        self.required.window_focus_read()
    }
    fn output_enumeration(&self) -> Option<&dyn OutputEnumeration> {
        self.required.output_enumeration()
    }
    fn output_geometry(&self) -> Option<&dyn OutputGeometry> {
        self.required.output_geometry()
    }

    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        Ok(snapshot())
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        Ok(Vec::new())
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn screen_space(&self) -> tessera_backend::ScreenSpace {
        tessera_backend::ScreenSpace::OutputRelative
    }
}

struct RelativeFactory;

impl BackendFactory for RelativeFactory {
    fn id(&self) -> BackendSlug {
        PRIMARY
    }

    fn probe(&self) -> Probe {
        // Selection needs the required facets; the test reads only the
        // screen space.
        Probe::available(OperationSet::tiling_required())
    }

    fn open(&self, _probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(RelativeDriver {
            required: required_operations(),
        }))
    }
}

#[test]
fn the_backend_declares_its_screen_space() {
    // The session reports what its driver declares, not an assumption.
    let relative = BackendRegistry::new()
        .register(leaked(RelativeFactory))
        .select(None)
        .expect("the relative backend is available");
    assert_eq!(
        relative.screen_space(),
        tessera_backend::ScreenSpace::OutputRelative
    );
    assert_eq!(
        relative.driver().screen_space(),
        tessera_backend::ScreenSpace::OutputRelative
    );

    // A driver that declares the root window of the screen, as a real adapter
    // does, reports it as such.
    let root = BackendRegistry::new()
        .register(&STUB_FACTORY)
        .select(None)
        .expect("the stub backend is available");
    assert_eq!(root.screen_space(), tessera_backend::ScreenSpace::Root);
}

#[test]
fn shortcut_actions_round_trip_their_keys() {
    for action in [
        tessera_backend::ShortcutAction::CycleLayoutForward,
        tessera_backend::ShortcutAction::FocusCounterClockwise,
        tessera_backend::ShortcutAction::SwapMain,
        tessera_backend::ShortcutAction::ThrowToWorkspace(3),
        tessera_backend::ShortcutAction::FocusOutput(2),
        tessera_backend::ShortcutAction::SwapOutput(4),
        tessera_backend::ShortcutAction::ThrowToWorkspacePrevious,
    ] {
        let key = action.as_str();
        assert_eq!(
            tessera_backend::ShortcutAction::from_key(&key),
            Some(action),
            "round trip failed for {key}"
        );
    }
    // registers throw-space-1 through throw-space-16.
    for space in 1..=16 {
        let key = format!("throw-space-{space}");
        assert_eq!(
            tessera_backend::ShortcutAction::from_key(&key),
            Some(tessera_backend::ShortcutAction::ThrowToWorkspace(space))
        );
    }
    // `relaunch-controller` used to be asserted as `None`, which encoded the
    // defect that its default chord (the old default chord) never fired. It is a real action.
    assert_eq!(
        tessera_backend::ShortcutAction::from_key("relaunch-controller"),
        Some(tessera_backend::ShortcutAction::RelaunchController)
    );
    assert_eq!(
        tessera_backend::ShortcutAction::from_key("select-bsp-layout"),
        Some(tessera_backend::ShortcutAction::SelectLayout(
            tessera_core::layout::LayoutId::Bsp
        ))
    );
    for screen in 1..=5 {
        for (prefix, expected) in [
            (
                "focus-screen-",
                tessera_backend::ShortcutAction::FocusOutput(screen),
            ),
            (
                "swap-screen-",
                tessera_backend::ShortcutAction::SwapOutput(screen),
            ),
            (
                "throw-screen-",
                tessera_backend::ShortcutAction::SwapOutput(screen),
            ),
        ] {
            assert_eq!(
                tessera_backend::ShortcutAction::from_key(&format!("{prefix}{screen}")),
                Some(expected)
            );
        }
    }
    for key in [
        "focus-screen-0",
        "focus-screen-6",
        "focus-screen-10",
        "swap-screen-0",
        "swap-screen-6",
        "swap-screen-10",
        "throw-space-0",
        "throw-space-17",
        "throw-space-99",
        "unknown-action",
    ] {
        assert_eq!(
            tessera_backend::ShortcutAction::from_key(key),
            None,
            "{key}"
        );
    }
}

/// Every fixed `CommandKey` (default bindings /
/// at the pinned upstream commit), including the eight whose default chords
/// used to be configured but never fired.
const COMMAND_KEYS: &[&str] = &[
    "cycle-layout",
    "cycle-layout-backward",
    "shrink-main",
    "expand-main",
    "increase-main",
    "decrease-main",
    "command1",
    "command2",
    "command3",
    "command4",
    "focus-ccw",
    "focus-cw",
    "focus-main",
    "focus-screen-ccw",
    "focus-screen-cw",
    "swap-screen-ccw",
    "swap-screen-cw",
    "swap-ccw",
    "swap-cw",
    "swap-main",
    "throw-space-left",
    "throw-space-right",
    "toggle-float",
    "display-current-layout",
    "toggle-tiling",
    "enable-tiling",
    "disable-tiling",
    "reevaluate-windows",
    "restore-window-positions",
    "toggle-focus-follows-mouse",
    "toggle-new-windows-to-main",
    "relaunch-controller",
    "increase-window-max-count",
    "decrease-window-max-count",
    "select-tall-layout",
    "select-wide-layout",
    "select-maximized-layout",
    "select-column-layout",
];

#[test]
fn every_command_key_maps_to_a_shortcut_action() {
    for key in COMMAND_KEYS {
        let action = tessera_backend::ShortcutAction::from_key(key)
            .unwrap_or_else(|| panic!("`{key}` has no ShortcutAction, so its chord never fires"));
        assert_eq!(&action.as_str(), key, "`{key}` must round trip");
    }
}

#[test]
fn the_eight_default_chords_that_never_fired_now_map_to_actions() {
    use tessera_backend::ShortcutAction as Action;
    for (key, expected) in [
        ("toggle-tiling", Action::ToggleTiling),
        ("reevaluate-windows", Action::ReevaluateWindows),
        (
            "toggle-focus-follows-mouse",
            Action::ToggleFocusFollowsMouse,
        ),
        ("relaunch-controller", Action::RelaunchController),
        (
            "select-tall-layout",
            Action::SelectLayout(tessera_core::layout::LayoutId::Tall),
        ),
        (
            "select-wide-layout",
            Action::SelectLayout(tessera_core::layout::LayoutId::Wide),
        ),
        (
            "select-maximized-layout",
            Action::SelectLayout(tessera_core::layout::LayoutId::Maximized),
        ),
        (
            "select-column-layout",
            Action::SelectLayout(tessera_core::layout::LayoutId::Column),
        ),
    ] {
        assert_eq!(Action::from_key(key), Some(expected), "{key}");
    }
}
// ---------------------------------------------------------------------------
/// A driver whose window 7 is under a pointer drag.
struct HoldingDriver {
    required: FacetDriver,
}

impl SessionDriver for HoldingDriver {
    fn session_operations(&self) -> OperationSet {
        self.required.session_operations()
    }
    fn geometry_request(&self) -> Option<&dyn GeometryRequest> {
        self.required.geometry_request()
    }
    fn window_focus_read(&self) -> Option<&dyn WindowFocusRead> {
        self.required.window_focus_read()
    }
    fn output_enumeration(&self) -> Option<&dyn OutputEnumeration> {
        self.required.output_enumeration()
    }
    fn output_geometry(&self) -> Option<&dyn OutputGeometry> {
        self.required.output_geometry()
    }

    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        Ok(snapshot())
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        Ok(Vec::new())
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn held_windows(&self) -> std::collections::HashSet<WindowId> {
        std::iter::once(WindowId::new(7)).collect()
    }

    fn screen_space(&self) -> tessera_backend::ScreenSpace {
        tessera_backend::ScreenSpace::Root
    }
}

struct HoldingFactory;

impl BackendFactory for HoldingFactory {
    fn id(&self) -> BackendSlug {
        PRIMARY
    }

    fn probe(&self) -> Probe {
        // Only what selection needs, forwarded to the shared driver.
        Probe::available(OperationSet::tiling_required())
    }

    fn open(&self, _probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(HoldingDriver {
            required: required_operations(),
        }))
    }
}

#[test]
fn the_session_reports_the_windows_its_backend_holds() {
    let holding = BackendRegistry::new()
        .register(leaked(HoldingFactory))
        .select(None)
        .expect("the holding backend is available");
    assert_eq!(
        holding.held_windows(),
        std::iter::once(WindowId::new(7)).collect()
    );

    // A backend that sees no drags holds nothing.
    let default = BackendRegistry::new()
        .register(&STUB_FACTORY)
        .select(None)
        .expect("the stub backend is available");
    assert!(default.held_windows().is_empty());
}

/// Every factory of this file declares exactly the facets its driver
/// exposes, so no test here reads a capability report that lies.
#[test]
fn the_registry_fakes_expose_exactly_what_they_declare() {
    let factories: [(&str, &dyn BackendFactory); 5] = [
        ("STUB_FACTORY", &STUB_FACTORY),
        (
            "StubFactory (required only)",
            leaked(StubFactory::available(
                PRIMARY,
                OperationSet::tiling_required(),
            )),
        ),
        ("UnknownExtentsFactory", leaked(UnknownExtentsFactory)),
        ("RelativeFactory", leaked(RelativeFactory)),
        ("HoldingFactory", leaked(HoldingFactory)),
    ];
    for (name, factory) in factories {
        assert_eq!(
            contract::factory_declaration_mismatches(factory).expect("the fake opens"),
            Vec::<String>::new(),
            "{name}"
        );
    }
}

fn below_minimum(id: BackendSlug, missing: BackendOperation) -> &'static StubFactory {
    leaked(StubFactory::available(
        id,
        OperationSet::from_slice(&BackendOperation::TILING_REQUIRED).without(missing),
    ))
}

fn meets_minimum(id: BackendSlug) -> &'static StubFactory {
    leaked(StubFactory::available(
        id,
        OperationSet::from_slice(&BackendOperation::TILING_REQUIRED),
    ))
}

#[test]
fn tiling_selection_with_several_sub_minimum_candidates_aggregates_every_reason() {
    let first_missing = BackendOperation::TILING_REQUIRED[0];
    let second_missing = BackendOperation::TILING_REQUIRED[1];
    let registry = BackendRegistry::new()
        .register(below_minimum(PRIMARY, first_missing))
        .register(below_minimum(SECONDARY, second_missing));

    let error = registry
        .select(None)
        .expect_err("no candidate meets the tiling minimum");
    assert_eq!(
        error,
        BackendError::NoAvailableBackend {
            reasons: vec![
                (
                    PRIMARY,
                    UnavailableReason::MissingRequiredOperation {
                        operation: first_missing
                    }
                ),
                (
                    SECONDARY,
                    UnavailableReason::MissingRequiredOperation {
                        operation: second_missing
                    }
                ),
            ]
        }
    );
}

#[test]
fn diagnostic_selection_opens_a_lone_sub_minimum_backend() {
    let session = BackendRegistry::new()
        .register(below_minimum(PRIMARY, BackendOperation::TILING_REQUIRED[0]))
        .select_diagnostic()
        .expect("diagnostic mode opens below the tiling minimum");
    assert_eq!(session.id(), PRIMARY);
}

#[test]
fn diagnostic_selection_keeps_the_first_sub_minimum_backend() {
    let session = BackendRegistry::new()
        .register(below_minimum(PRIMARY, BackendOperation::TILING_REQUIRED[0]))
        .register(below_minimum(
            SECONDARY,
            BackendOperation::TILING_REQUIRED[1],
        ))
        .select_diagnostic()
        .expect("diagnostic mode opens below the tiling minimum");
    assert_eq!(session.id(), PRIMARY);
}

#[test]
fn diagnostic_selection_prefers_a_later_backend_that_meets_the_minimum() {
    let session = BackendRegistry::new()
        .register(below_minimum(PRIMARY, BackendOperation::TILING_REQUIRED[0]))
        .register(meets_minimum(SECONDARY))
        .select_diagnostic()
        .expect("a conforming backend exists");
    assert_eq!(session.id(), SECONDARY);
}

#[test]
fn the_unsupported_detail_names_the_desktop_and_session_type() {
    let facts = SessionFacts::default()
        .with_desktop(Some("LXDE"))
        .with_session_type(Some("x11"));
    assert_eq!(
        facts.unsupported_detail(),
        "XDG_CURRENT_DESKTOP=LXDE XDG_SESSION_TYPE=x11"
    );
    assert_eq!(
        SessionFacts::default().unsupported_detail(),
        "XDG_CURRENT_DESKTOP= XDG_SESSION_TYPE="
    );
}
#[test]
fn native_session_facts_are_optional_and_use_first_reporting_factory() {
    static FACTS_FACTORY: FactsFactory = FactsFactory;

    let facts = tessera_backend::NativeSessionFacts::MacosAqua {
        major: 15,
        minor: 1,
        patch: 0,
        build: Some("24B83".to_owned()),
    };
    assert_eq!(
        BackendRegistry::new()
            .register(&STUB_FACTORY)
            .native_session_facts(),
        None
    );
    assert_eq!(
        BackendRegistry::new()
            .register(&STUB_FACTORY)
            .register(&FACTS_FACTORY)
            .native_session_facts(),
        Some(facts)
    );
}

struct FactsFactory;

impl BackendFactory for FactsFactory {
    fn id(&self) -> BackendSlug {
        SECONDARY
    }

    fn probe(&self) -> Probe {
        Probe::unavailable(UnavailableReason::IntegrationAbsent {
            kind: tessera_backend::IntegrationKind::ShellExtension,
        })
    }

    fn open(&self, _: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        unreachable!("native session facts do not open a backend session")
    }

    fn native_session_facts(&self) -> Option<tessera_backend::NativeSessionFacts> {
        Some(tessera_backend::NativeSessionFacts::MacosAqua {
            major: 15,
            minor: 1,
            patch: 0,
            build: Some("24B83".to_owned()),
        })
    }
}
