// SPDX-License-Identifier: GPL-3.0-or-later
//! Reference-model semantic contract suite: the in-memory reference driver must satisfy
//! every facet invariant and each fault case must be caught with its specific tag.

use std::cell::{Cell, RefCell};
use std::time::Instant;

use tessera_backend::facets::{RequestStatus, WindowStateOutcome, WorkAreaSource};
use tessera_backend::{
    BackendError, BackendEvent, BackendOperation, BackendRegistry, BackendSlug, BindingCollision,
    BindingOwner, CapabilityReport, DiagnosticCode, Facet, FocusOutcome, FrameExtents,
    GeometryOutcome, GeometryRequest, GeometryStatus, GeometrySubmit, GlobalHotkeyRegister,
    GlobalHotkeyUnregister, HotkeyRegisterOutcome, HotkeyUnregisterOutcome, KeyBinding, KeyChord,
    MinimumClientSize, OperationId, OperationResult, OperationSet, OutputEnumeration,
    OutputGeometry, OutputHandle, OutputId, OutputInfo, PointerPosition, Probe, SessionDriver,
    Snapshot, SupportProfile, WarpOutcome, WindowAbove, WindowAboveOutcome, WindowBackground,
    WindowBackgroundOutcome, WindowFocusRead, WindowFocusRequest, WindowId, WindowInfo,
    WindowMaximize, WindowMinimize, WindowSizeLimits, WindowSizeLimitsRead, WindowState,
    WindowSticky, WindowStickyOutcome, WindowWorkspaceMove, WindowWorkspaceMoveOutcome,
    WorkspaceActivation, WorkspaceActivationOutcome, WorkspaceEnumeration,
};
use tessera_backend_test_support::FakeClock;
use tessera_backend_test_support::contract::conformance::{
    ConformanceHarness, Injection, OpenedSession, OutputTransition, Population, ReservedEdge, Role,
    Scenario, TombstoneSession, Unsupported, Waiver, ordinary_window_facts, run,
};
use tessera_backend_test_support::contract::monitors::NativeMonitor;
use tessera_backend_test_support::contract::{self, ContractFixture, ContractSubject, NativeFacts};
use tessera_core::WorkspaceId;
use tessera_core::geometry::{Point, Rect};
use tessera_core::observed::{Observed, WindowMembership};

use tessera_backend_test_support::contract::fakes::{
    FACET_DRIVER_OPERATIONS, PRIMARY, ReferenceInputs, StubFactory, fault_events, populated, rect,
};

const WINDOW: WindowId = WindowId::new(0x4a00001);
const OUTPUT: OutputId = OutputId::new(7);
const UNKNOWN_OUTPUT: OutputId = OutputId::new(0xdead_beef);
const WORKSPACES: [WorkspaceId; 3] = [
    WorkspaceId::new(0),
    WorkspaceId::new(1),
    WorkspaceId::new(2),
];
const UNKNOWN_WORKSPACE: WorkspaceId = WorkspaceId::new(99);

static REFERENCE_FACTORY: StubFactory = StubFactory {
    id: PRIMARY,
    probe: Probe::available(OperationSet::from_slice(&FACET_DRIVER_OPERATIONS)),
};

// ---------------------------------------------------------------------------
// Data-driven semantic contract suite
//
// The facet invariants live in `tessera_backend_test_support::contract`, one `*_violations`
// checker per facet, so every adapter -- the in-memory reference model here and
// every production adapter -- runs the same rules.
// A faithful reference model must produce zero violations; every entry of
// `FAULT_CASES` is a partial or lying implementation that must be caught with
// its specific tag, so an unsupported operation can never pass as success.
// ---------------------------------------------------------------------------

const GONE_WINDOW: WindowId = WindowId::new(0xdead);
const SCREEN_WIDTH: u32 = 1920;

/// Where the model's pointer rests.
const POINTER: Point = Point::new(10, 10);
/// The size limits the model's managed window declares.
const SIZE_LIMITS: WindowSizeLimits = WindowSizeLimits {
    minimum: Some(MinimumClientSize {
        width: 200,
        height: 100,
    }),
    maximum: None,
};
/// The frame of the model's only output.
const OUTPUT_FRAME: (i32, i32, u32, u32) = (0, 0, 1920, 1080);

fn minimized_window() -> WindowId {
    populated()
        .1
        .window(Role::Minimized)
        .expect("minimized fixture window")
}

/// The synthetic session `driver` exposes, with what the model holds natively right now.
fn reference_fixture(driver: &ContractDriver) -> ContractFixture {
    ContractFixture {
        window: WINDOW,
        gone_window: GONE_WINDOW,
        unknown_workspace: UNKNOWN_WORKSPACE,
        unknown_output: UNKNOWN_OUTPUT,
        occupied_chord: occupied_chord(),
        refused_window: None,
        pick_timeout: None,
        native: driver.native(),
    }
}

/// A chord owned by another desktop shortcut, which Tessera must never steal.
fn occupied_chord() -> KeyChord {
    contract::chord("t", true, true)
}

/// The reference model as one more conformance harness, which performs every fault the way a
/// faithful platform reports it.
struct ReferenceHarness<'a> {
    driver: &'a ContractDriver,
    population: Population,
    inputs: ReferenceInputs,
}

impl<'a> ReferenceHarness<'a> {
    fn new(driver: &'a ContractDriver) -> Self {
        Self {
            driver,
            population: populated().1,
            inputs: ReferenceInputs::new(true),
        }
    }
}

impl ConformanceHarness for ReferenceHarness<'_> {
    fn slug(&self) -> BackendSlug {
        PRIMARY
    }

    fn profile(&self) -> SupportProfile {
        SupportProfile::Reference
    }

    fn waivers(&self) -> Vec<Waiver> {
        Vec::new()
    }

    fn clock(&self) -> FakeClock {
        FakeClock::new()
    }

    fn timings(&self) -> tessera_backend::timing::BackendTimings {
        tessera_backend::timing::BackendTimings::DEFAULT
    }

    fn listing_facts(&self, _window: WindowId) -> tessera_core::rules::ManageabilityFacts {
        ordinary_window_facts()
    }

    fn output_transition(&self) -> OutputTransition<'_> {
        self.inputs.output_transition()
    }

    fn listed_monitors(&self, connected: &[NativeMonitor]) -> Vec<(OutputInfo, OutputHandle)> {
        self.inputs.listed_monitors(connected)
    }

    fn reserved_edge(&self) -> ReservedEdge<'_> {
        self.inputs.reserved_edge(false)
    }

    fn tombstone_session(&self, _clock: &FakeClock) -> TombstoneSession<'_> {
        self.inputs.tombstone_session()
    }

    fn open(&self, _scenario: Scenario) -> Result<OpenedSession<'_>, Unsupported> {
        Ok(OpenedSession {
            subject: ContractSubject::from_driver(self.driver),
            fixture: reference_fixture(self.driver),
            declared: CapabilityReport::from_operations(self.driver.declared),
            population: self.population.clone(),
        })
    }

    fn inject(
        &self,
        fault: tessera_backend_test_support::contract::conformance::Fault,
    ) -> Injection {
        let snapshot = self.driver.population();
        self.driver
            .pending
            .borrow_mut()
            .extend(fault_events(fault, &snapshot, &self.population));
        Injection::Performed
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        self.driver.events()
    }
}

/// Runs the whole kit against `driver`, declaring exactly what it declares.
fn contract_violations(driver: &ContractDriver) -> Vec<String> {
    run(&ReferenceHarness::new(driver))
        .into_iter()
        .map(|violation| violation.detail)
        .collect()
}

/// What the reference model implements: every operation but the ones with a
/// reference session of their own in `contract_cases.rs`.
fn reference_operations() -> OperationSet {
    OperationSet::all()
        .without(BackendOperation::DecorationRead)
        .without(BackendOperation::DecorationSet)
        .without(BackendOperation::WindowPick)
        .without(BackendOperation::WindowInspect)
}

/// What a refused operation answers instead of doing its work.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Answer {
    /// What an unimplemented trait default answers.
    Unsupported,
    /// Refused although declared.
    Denied,
    /// Neither done nor refused.
    Pending,
}

impl Answer {
    /// The result of a facet method that answers this way.
    fn result<T>(self) -> Result<OperationResult<T>, BackendError> {
        Ok(match self {
            Self::Unsupported => OperationResult::Unsupported {
                reason: DiagnosticCode::OperationAbsent,
            },
            Self::Denied => OperationResult::Denied {
                reason: DiagnosticCode::PermissionRequired,
            },
            Self::Pending => OperationResult::PendingConfirmation {
                operation_id: OperationId::FIRST,
                deadline: Instant::now(),
            },
        })
    }
}

/// Ways an adapter can break a facet contract.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Fault {
    None,
    GeometryLiesApplied,
    GeometryWrongWindow,
    GeometryRequestedNotEchoed,
    /// Confirms each request with the frame of the previous one.
    GeometryConfirmsPrevious,
    GeometryClampedWithoutDifference,
    GeometryAcceptsGoneWindow,
    GeometrySubmitWrongError,
    GeometryUnmaximizeRaisesUnsupported,
    GeometryUnmaximizeGoneWindow,
    /// Answers `Applied` with the exact frame, but the window never moves.
    GeometryAppliedNotObserved,
    FocusNoOp,
    FocusLeavesMinimized,
    RestoreWithoutFocus,
    /// Answers `Applied` for a vanished window and does nothing.
    FocusAcceptsGoneWindow,
    FocusWarpRaisesUnsupported,
    WorkspacesEmpty,
    WorkspacesDuplicated,
    WorkspaceActiveUnlisted,
    WorkspaceActivateNoOp,
    WorkspaceActivateUnknown,
    WorkspaceMoveUnknown,
    /// Answers `Applied` for the move, but the window stays where it was.
    WorkspaceMoveNotObserved,
    /// Answers `Applied` for the pin, but the window stays unpinned.
    StickyNotObserved,
    /// Answers `Applied` for the request, but the window stays below the others.
    AboveNotObserved,
    /// Answers `Applied` for the request, but the background never shows the colour.
    BackgroundNotObserved,
    OutputsEmpty,
    OutputsDuplicated,
    OutputsWorkAreaOutsideFrame,
    OutputsUnknownAccepted,
    ShortcutDuplicateUnreported,
    ShortcutDuplicateWrongBinding,
    ShortcutOccupiedStolen,
    ShortcutUnregisterLeaks,
    /// A second `register` collides with the grabs of the first one.
    ShortcutReregisterCollides,
    ShortcutUnregisterFails,
    /// The inventory leaves the managed window out.
    InventoryWindowMissing,
    /// The inventory lists the vanished window.
    InventoryGoneWindowListed,
    /// The inventory lists the managed window one pixel off the frame it has.
    InventoryFrameMisreported,
    /// The focus read names the managed window while the platform focuses none.
    FocusReadMisreported,
    /// Answers `Executed` for the focus and its read agrees, but the platform's focus never moves.
    FocusNotObserved,
    /// The pointer read is one pixel off the pointer.
    PointerMisreported,
    /// The size-limits read drops the minimum the window declares.
    SizeLimitsMisreported,
    /// The output list reports a frame one pixel off the output's.
    OutputFrameMisreported,
    /// The workspace list leaves the last workspace out.
    WorkspacesMisreported,
    /// Answers `Applied` for the switch and its read agrees, but the platform stays put.
    WorkspaceActivateReadLies,
    /// The operation answers like this instead of doing its work.
    Answers(BackendOperation, Answer),
}

/// The operations one facet handle of the model serves: declaring *any* of them
/// exposes the handle (the model's partial declarations are part of what the
/// suite checks; the shared `FacetDriver` double uses the "all" meaning
/// instead). The rows are `FACET_OPERATIONS`'s own.
const PLACEMENT: &[BackendOperation] = Facet::GeometryRequest.operations();
const MAXIMIZING: &[BackendOperation] = Facet::WindowMaximize.operations();
const LISTING: &[BackendOperation] = Facet::WorkspaceEnumeration.operations();
/// A profile of both hotkey operations, which two facets serve one each.
const SHORTCUTS: &[BackendOperation] = &[
    BackendOperation::GlobalHotkeyRegister,
    BackendOperation::GlobalHotkeyUnregister,
];

/// Reference model of the facets, one optional injected fault.
///
/// It really does what it declares: the placement, the state changes, the
/// workspace move and the pin all show in its inventory, so an `Applied` answer
/// can be read back. Only the optional defaults stay the trait's own
/// (`GeometrySubmit`, the pointer warp), so they are part of the contract.
struct ContractDriver {
    fault: Fault,
    /// The operations it declares and, through `SessionDriver`, exposes.
    declared: OperationSet,
    frame: Cell<Rect>,
    /// The frame last asked for, which `GeometryConfirmsPrevious` echoes.
    asked: Cell<Rect>,
    placed: Cell<WorkspaceId>,
    sticky: Cell<bool>,
    /// The managed window's maximized and minimized states, which its requests change.
    maximized: Cell<bool>,
    iconic: Cell<bool>,
    restored: Cell<bool>,
    /// The stacking state the platform shows, which the requests change.
    above: Cell<bool>,
    background: Cell<Option<[u8; 3]>>,
    focused: Cell<Option<WindowId>>,
    /// The focus the read reports under `FocusNotObserved`: the request, not the platform.
    claimed_focus: Cell<Option<WindowId>>,
    active: Cell<WorkspaceId>,
    /// The workspace the read reports under `WorkspaceActivateReadLies`.
    claimed_active: Cell<WorkspaceId>,
    grabbed: RefCell<Vec<KeyChord>>,
    occupied: Vec<KeyChord>,
    /// The events of the faults performed on it, which the next drain reports.
    pending: RefCell<Vec<BackendEvent>>,
}

impl ContractDriver {
    fn new(fault: Fault) -> Self {
        Self::declaring(fault, reference_operations())
    }

    /// The same model declaring only `declared`: a case that skips an
    /// operation because another one is absent is caught by it.
    fn declaring(fault: Fault, declared: OperationSet) -> Self {
        Self {
            fault,
            declared,
            frame: Cell::new(rect(100, 100, 640, 480)),
            asked: Cell::new(rect(100, 100, 640, 480)),
            placed: Cell::new(WORKSPACES[0]),
            sticky: Cell::new(false),
            maximized: Cell::new(false),
            iconic: Cell::new(false),
            restored: Cell::new(false),
            above: Cell::new(false),
            background: Cell::new(None),
            focused: Cell::new(None),
            claimed_focus: Cell::new(None),
            active: Cell::new(WORKSPACES[0]),
            claimed_active: Cell::new(WORKSPACES[0]),
            grabbed: RefCell::new(Vec::new()),
            occupied: vec![occupied_chord()],
            pending: RefCell::new(Vec::new()),
        }
    }

    /// What the platform of the model holds, read from its own state, never through a facet.
    fn native(&self) -> NativeFacts {
        let (x, y, width, height) = OUTPUT_FRAME;
        NativeFacts {
            frame: Some(self.frame.get()),
            focused: Some(self.focused.get()),
            pointer: Some(POINTER),
            size_limits: Some(SIZE_LIMITS),
            output_frames: Some(vec![rect(x, y, width, height)]),
            workspaces: Some(WORKSPACES.to_vec()),
            active_workspace: Some(self.active.get()),
        }
    }

    /// The population as the requests left it: the snapshot and the events of a fault both read it.
    fn population(&self) -> Snapshot {
        let mut snapshot = populated().0;
        if self.restored.get() {
            let target = minimized_window();
            for info in &mut snapshot.windows {
                if info.window == target {
                    info.state.iconic = Observed::Known(false);
                }
            }
        }
        snapshot
    }

    fn knows(workspace: WorkspaceId) -> bool {
        WORKSPACES.contains(&workspace)
    }

    fn declares(&self, operations: &[BackendOperation]) -> bool {
        operations
            .iter()
            .any(|operation| self.declared.contains(*operation))
    }

    /// The operation and the answer a fault gives in place of one of `operations`.
    fn refused(&self, operations: &[BackendOperation]) -> Option<(BackendOperation, Answer)> {
        match self.fault {
            Fault::Answers(operation, answer) if operations.contains(&operation) => {
                Some((operation, answer))
            }
            _ => None,
        }
    }

    /// An error where a fault makes a read of `operations` answer "unsupported".
    fn unsupported(&self, operations: &[BackendOperation]) -> Result<(), BackendError> {
        match self.refused(operations) {
            Some((operation, _)) => Err(tessera_backend::unsupported_operation(
                operation,
                tessera_backend::UnsupportedReason::NotImplemented,
            )),
            None => Ok(()),
        }
    }
    /// Fullscreen has no driver method, so an `Unsupported` fault cannot
    /// surface through a call: the session un-advertises it instead. The
    /// reads keep their behavioral refusals through `snapshot` and `events`.
    fn unadvertised(&self, operation: BackendOperation) -> bool {
        operation == BackendOperation::WindowFullscreen
            && matches!(
                self.fault,
                Fault::Answers(refused, Answer::Unsupported) if refused == operation
            )
    }

    /// A state change of the managed window, done at once; a vanished window
    /// is an error.
    fn state_change(
        &self,
        window: WindowId,
        state: &Cell<bool>,
        value: bool,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError> {
        if window != WINDOW {
            return Err(BackendError::WindowGone { window });
        }
        state.set(value);
        Ok(OperationResult::Applied {
            observed: WindowStateOutcome {
                window,
                status: RequestStatus::Executed,
            },
            at: Instant::now(),
        })
    }
}

impl SessionDriver for ContractDriver {
    /// The inventory shows what the facets did to the window, so an `Applied`
    /// answer can be checked against it.
    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        self.unsupported(&[
            BackendOperation::WindowEnumerate,
            BackendOperation::WindowGeometryRead,
        ])?;
        let listed =
            |window: WindowId, frame: Rect, workspace: WorkspaceId, sticky: bool| WindowInfo {
                window,
                frame,
                client: frame,
                extents: Some(FrameExtents::default()),
                state: WindowState {
                    sticky: Observed::Known(sticky),
                    ..tessera_backend_test_support::ordinary()
                },
                membership: if sticky {
                    WindowMembership::All
                } else {
                    workspace.into()
                },
                output: Some(OUTPUT),
            };
        let mut windows = Vec::new();
        if self.fault != Fault::InventoryWindowMissing {
            let frame = self.frame.get();
            let frame = if self.fault == Fault::InventoryFrameMisreported {
                rect(frame.x() + 1, frame.y(), frame.width(), frame.height())
            } else {
                frame
            };
            let mut managed = listed(WINDOW, frame, self.placed.get(), self.sticky.get());
            managed.state.maximized = Observed::Known(self.maximized.get());
            managed.state.iconic = Observed::Known(self.iconic.get());
            windows.push(managed);
        }
        // The population of the conformance kit, around the managed window.
        let populated = self.population();
        windows.extend(
            populated
                .windows
                .iter()
                .filter(|info| info.window != WINDOW)
                .cloned(),
        );
        if self.fault == Fault::InventoryGoneWindowListed {
            windows.push(listed(
                GONE_WINDOW,
                self.frame.get(),
                self.placed.get(),
                false,
            ));
        }
        Ok(Snapshot {
            active_window: self.focused.get(),
            windows,
            workspace: self.active.get(),
            workspaces: WORKSPACES.to_vec(),
            elsewhere: tessera_core::observed::Observed::Known(Vec::new()),
            workspace_names: vec![String::new(); WORKSPACES.len()],
            workspace_keys: Vec::new(),
            ..populated
        })
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        // Output changes are announced through the stream too.
        self.unsupported(&[
            BackendOperation::WindowObserve,
            BackendOperation::OutputObserve,
        ])?;
        Ok(self.pending.take())
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn screen_space(&self) -> tessera_backend::ScreenSpace {
        tessera_backend::ScreenSpace::Root
    }

    fn session_operations(&self) -> OperationSet {
        let mut served = OperationSet::empty();
        for operation in [
            BackendOperation::WindowEnumerate,
            BackendOperation::WindowObserve,
            BackendOperation::WindowGeometryRead,
            BackendOperation::WindowFullscreen,
        ] {
            if self.declared.contains(operation) && !self.unadvertised(operation) {
                served = served.with(operation);
            }
        }
        if self.declared.contains(BackendOperation::OutputObserve) {
            served = served.with(BackendOperation::OutputObserve);
        }
        served
    }

    fn geometry_request(&self) -> Option<&dyn GeometryRequest> {
        self.declares(PLACEMENT).then_some(self)
    }

    fn geometry_submit(&self) -> Option<&dyn GeometrySubmit> {
        self.declares(PLACEMENT).then_some(self)
    }

    fn window_minimize(&self) -> Option<&dyn WindowMinimize> {
        self.declares(&[BackendOperation::WindowMinimize])
            .then_some(self)
    }

    fn window_maximize(&self) -> Option<&dyn WindowMaximize> {
        self.declares(MAXIMIZING).then_some(self)
    }

    fn window_focus_read(&self) -> Option<&dyn WindowFocusRead> {
        self.declares(&[BackendOperation::WindowFocusRead])
            .then_some(self)
    }

    fn window_focus_request(&self) -> Option<&dyn WindowFocusRequest> {
        self.declares(&[BackendOperation::WindowFocusRequest])
            .then_some(self)
    }

    fn workspace_enumeration(&self) -> Option<&dyn WorkspaceEnumeration> {
        self.declares(LISTING).then_some(self)
    }

    fn workspace_activation(&self) -> Option<&dyn WorkspaceActivation> {
        self.declares(&[BackendOperation::WorkspaceActivate])
            .then_some(self)
    }

    fn window_workspace_move(&self) -> Option<&dyn WindowWorkspaceMove> {
        self.declares(&[BackendOperation::WindowWorkspaceMove])
            .then_some(self)
    }

    fn window_sticky(&self) -> Option<&dyn WindowSticky> {
        self.declares(&[BackendOperation::WindowSticky])
            .then_some(self)
    }

    fn window_above(&self) -> Option<&dyn WindowAbove> {
        self.declares(&[BackendOperation::WindowAbove])
            .then_some(self)
    }

    fn window_background(&self) -> Option<&dyn WindowBackground> {
        self.declares(&[BackendOperation::WindowBackground])
            .then_some(self)
    }

    fn pointer_position(&self) -> Option<&dyn PointerPosition> {
        self.declares(&[BackendOperation::PointerRead])
            .then_some(self)
    }

    fn window_size_limits(&self) -> Option<&dyn WindowSizeLimitsRead> {
        self.declares(&[BackendOperation::WindowSizeLimitsRead])
            .then_some(self)
    }

    fn output_enumeration(&self) -> Option<&dyn OutputEnumeration> {
        self.declares(&[BackendOperation::OutputEnumerate])
            .then_some(self)
    }

    fn output_geometry(&self) -> Option<&dyn OutputGeometry> {
        self.declares(&[BackendOperation::OutputGeometryRead])
            .then_some(self)
    }

    fn hotkey_register(&self) -> Option<&dyn GlobalHotkeyRegister> {
        self.declares(Facet::HotkeyRegister.operations())
            .then_some(self)
    }

    fn hotkey_unregister(&self) -> Option<&dyn GlobalHotkeyUnregister> {
        self.declares(Facet::HotkeyUnregister.operations())
            .then_some(self)
    }
}

impl GeometryRequest for ContractDriver {
    fn request(
        &self,
        window: WindowId,
        target: Rect,
    ) -> Result<tessera_backend::OperationResult<GeometryOutcome>, BackendError> {
        if let Some((_, answer)) = self.refused(PLACEMENT) {
            return answer.result();
        }
        if window != WINDOW {
            return if self.fault == Fault::GeometryAcceptsGoneWindow {
                Ok(tessera_backend::OperationResult::Applied {
                    observed: GeometryOutcome::new(window, target, target, GeometryStatus::Applied),
                    at: std::time::Instant::now(),
                })
            } else {
                Err(BackendError::WindowGone { window })
            };
        }
        let shifted = rect(target.x() + 1, target.y(), target.width(), target.height());
        let outcome = match self.fault {
            Fault::GeometryLiesApplied => {
                GeometryOutcome::new(window, target, shifted, GeometryStatus::Applied)
            }
            Fault::GeometryWrongWindow => {
                GeometryOutcome::new(GONE_WINDOW, target, target, GeometryStatus::Applied)
            }
            Fault::GeometryRequestedNotEchoed => {
                GeometryOutcome::new(window, shifted, shifted, GeometryStatus::Applied)
            }
            Fault::GeometryConfirmsPrevious => GeometryOutcome::new(
                window,
                self.asked.replace(target),
                target,
                GeometryStatus::Applied,
            ),
            Fault::GeometryClampedWithoutDifference => {
                GeometryOutcome::new(window, target, target, GeometryStatus::Clamped)
            }
            _ if target.width() > SCREEN_WIDTH => {
                let clamped = rect(target.x(), target.y(), SCREEN_WIDTH, target.height());
                GeometryOutcome::new(window, target, clamped, GeometryStatus::Clamped)
            }
            _ => GeometryOutcome::new(window, target, target, GeometryStatus::Applied),
        };
        // The inventory shows the frame the window really has: the lie of
        // `GeometryAppliedNotObserved` is that it never moved.
        if self.fault != Fault::GeometryAppliedNotObserved {
            self.frame.set(outcome.effective);
        }
        Ok(match outcome.status {
            GeometryStatus::Applied => tessera_backend::OperationResult::Applied {
                observed: outcome,
                at: std::time::Instant::now(),
            },
            _ => tessera_backend::OperationResult::Partial {
                observed: Some(outcome),
                detail: tessera_backend::DiagnosticCode::IncompleteObservation,
            },
        })
    }
}
impl WindowMaximize for ContractDriver {
    fn unmaximize(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError> {
        if let Some((_, answer)) = self.refused(&[BackendOperation::WindowUnmaximize]) {
            return answer.result();
        }
        match self.fault {
            // The retired convention: a raw error where the call answers with an outcome.
            Fault::GeometryUnmaximizeRaisesUnsupported => {
                Err(tessera_backend::unsupported_operation(
                    BackendOperation::WindowUnmaximize,
                    tessera_backend::UnsupportedReason::NotImplemented,
                ))
            }
            // Claims to un-maximize every window, a vanished one too.
            Fault::GeometryUnmaximizeGoneWindow => Ok(OperationResult::Applied {
                observed: WindowStateOutcome {
                    window,
                    status: RequestStatus::Executed,
                },
                at: Instant::now(),
            }),
            _ => self.state_change(window, &self.maximized, false),
        }
    }

    fn maximize_window(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError> {
        if let Some((_, answer)) = self.refused(&[BackendOperation::WindowMaximize]) {
            return answer.result();
        }
        self.state_change(window, &self.maximized, true)
    }
}
impl GeometrySubmit for ContractDriver {
    fn submit(&self, _window: WindowId, _target: Rect) -> Result<(), BackendError> {
        if self.fault == Fault::GeometrySubmitWrongError {
            return Err(BackendError::malformed("submit", "broken adapter"));
        }
        // The model places synchronously only: an explicit unsupported answer,
        // never a silent success.
        Err(tessera_backend::unsupported_operation(
            BackendOperation::WindowMove,
            tessera_backend::UnsupportedReason::NotImplemented,
        ))
    }
}

impl WindowFocusRead for ContractDriver {
    fn focused(&self) -> Result<Option<WindowId>, BackendError> {
        self.unsupported(&[BackendOperation::WindowFocusRead])?;
        Ok(match self.fault {
            Fault::FocusReadMisreported => Some(WINDOW),
            Fault::FocusNotObserved => self.claimed_focus.get(),
            _ => self.focused.get(),
        })
    }
}
impl WindowFocusRequest for ContractDriver {
    fn focus(&self, window: WindowId) -> Result<OperationResult<FocusOutcome>, BackendError> {
        if let Some((_, answer)) = self.refused(&[BackendOperation::WindowFocusRequest]) {
            return answer.result();
        }
        let executed = Ok(OperationResult::Applied {
            observed: FocusOutcome::Executed { window },
            at: Instant::now(),
        });
        if window == minimized_window() {
            if self.fault != Fault::RestoreWithoutFocus {
                self.focused.set(Some(window));
            }
            self.restored.set(self.fault != Fault::FocusLeavesMinimized);
            return executed;
        }
        if window != WINDOW {
            // The lie: the vanished window is "focused" and nothing happens.
            return if self.fault == Fault::FocusAcceptsGoneWindow {
                executed
            } else {
                Err(BackendError::WindowGone { window })
            };
        }
        if self.fault == Fault::FocusNotObserved {
            self.claimed_focus.set(Some(window));
            return executed;
        }
        if self.fault != Fault::FocusNoOp && self.focused.replace(Some(window)) == Some(window) {
            return Ok(OperationResult::Applied {
                observed: FocusOutcome::NoOp { window },
                at: Instant::now(),
            });
        }
        executed
    }

    fn warp_pointer(&self, window: WindowId) -> Result<OperationResult<WarpOutcome>, BackendError> {
        if self.fault == Fault::FocusWarpRaisesUnsupported {
            return Err(BackendError::UnsupportedOperation {
                operation: BackendOperation::WindowFocusRequest,
                reason: tessera_backend::UnsupportedReason::NotImplemented,
            });
        }
        let _ = window;
        Ok(OperationResult::Unsupported {
            reason: DiagnosticCode::OperationAbsent,
        })
    }
}

impl WorkspaceEnumeration for ContractDriver {
    fn workspaces(&self) -> Result<Vec<WorkspaceId>, BackendError> {
        self.unsupported(LISTING)?;
        Ok(match self.fault {
            Fault::WorkspacesEmpty => Vec::new(),
            Fault::WorkspacesDuplicated => vec![WORKSPACES[0], WORKSPACES[0], WORKSPACES[1]],
            Fault::WorkspacesMisreported => WORKSPACES[..2].to_vec(),
            _ => WORKSPACES.to_vec(),
        })
    }

    fn active(&self) -> Result<WorkspaceId, BackendError> {
        self.unsupported(LISTING)?;
        Ok(match self.fault {
            Fault::WorkspaceActiveUnlisted => UNKNOWN_WORKSPACE,
            Fault::WorkspaceActivateReadLies => self.claimed_active.get(),
            _ => self.active.get(),
        })
    }
}
impl WorkspaceActivation for ContractDriver {
    fn activate(
        &self,
        workspace: WorkspaceId,
    ) -> Result<OperationResult<WorkspaceActivationOutcome>, BackendError> {
        if let Some((_, answer)) = self.refused(&[BackendOperation::WorkspaceActivate]) {
            return answer.result();
        }
        if !Self::knows(workspace) && self.fault != Fault::WorkspaceActivateUnknown {
            return Err(BackendError::malformed("workspace", "unknown desktop"));
        }
        match self.fault {
            Fault::WorkspaceActivateNoOp => {}
            Fault::WorkspaceActivateReadLies => self.claimed_active.set(workspace),
            _ => self.active.set(workspace),
        }
        Ok(OperationResult::Applied {
            observed: WorkspaceActivationOutcome::Executed { workspace },
            at: Instant::now(),
        })
    }
}
impl WindowWorkspaceMove for ContractDriver {
    fn move_window_to(
        &self,
        window: WindowId,
        workspace: WorkspaceId,
    ) -> Result<OperationResult<WindowWorkspaceMoveOutcome>, BackendError> {
        if let Some((_, answer)) = self.refused(&[BackendOperation::WindowWorkspaceMove]) {
            return answer.result();
        }
        if window != WINDOW {
            return Err(BackendError::WindowGone { window });
        }
        if !Self::knows(workspace) && self.fault != Fault::WorkspaceMoveUnknown {
            return Err(BackendError::malformed("workspace", "unknown desktop"));
        }
        if self.fault != Fault::WorkspaceMoveNotObserved {
            self.placed.set(workspace);
        }
        Ok(OperationResult::Applied {
            observed: WindowWorkspaceMoveOutcome::Executed { window, workspace },
            at: Instant::now(),
        })
    }
}
impl WindowSticky for ContractDriver {
    fn set_window_sticky(
        &self,
        window: WindowId,
        sticky: bool,
    ) -> Result<OperationResult<WindowStickyOutcome>, BackendError> {
        if let Some((_, answer)) = self.refused(&[BackendOperation::WindowSticky]) {
            return answer.result();
        }
        if window != WINDOW {
            return Err(BackendError::WindowGone { window });
        }
        if self.fault != Fault::StickyNotObserved {
            self.sticky.set(sticky);
        }
        Ok(OperationResult::Applied {
            observed: WindowStickyOutcome::Executed { window, sticky },
            at: Instant::now(),
        })
    }
}

impl WindowAbove for ContractDriver {
    fn prepare_no_focus(&self, window: WindowId) -> Result<(), BackendError> {
        if window != WINDOW {
            return Err(BackendError::WindowGone { window });
        }
        Ok(())
    }

    fn keep_window_above(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<WindowAboveOutcome>, BackendError> {
        if let Some((_, answer)) = self.refused(&[BackendOperation::WindowAbove]) {
            return answer.result();
        }
        if window != WINDOW {
            return Err(BackendError::WindowGone { window });
        }
        if !matches!(self.fault, Fault::AboveNotObserved) {
            self.above.set(true);
        }
        Ok(OperationResult::Applied {
            observed: WindowAboveOutcome::Executed { window },
            at: Instant::now(),
        })
    }

    fn window_is_above(&self, window: WindowId) -> Result<Option<bool>, BackendError> {
        if window != WINDOW {
            return Err(BackendError::WindowGone { window });
        }
        Ok(Some(self.above.get()))
    }
}

impl WindowBackground for ContractDriver {
    fn set_opaque_background(
        &self,
        window: WindowId,
        rgb: [u8; 3],
    ) -> Result<OperationResult<WindowBackgroundOutcome>, BackendError> {
        if let Some((_, answer)) = self.refused(&[BackendOperation::WindowBackground]) {
            return answer.result();
        }
        if window != WINDOW {
            return Err(BackendError::WindowGone { window });
        }
        // The reference model reads the colour back; a peer that cannot answers `Partial`.
        if !matches!(self.fault, Fault::BackgroundNotObserved) {
            self.background.set(Some(rgb));
        }
        Ok(OperationResult::Applied {
            observed: WindowBackgroundOutcome::Executed { window, rgb },
            at: Instant::now(),
        })
    }

    fn window_background_rgb(&self, window: WindowId) -> Result<Option<[u8; 3]>, BackendError> {
        if window != WINDOW {
            return Err(BackendError::WindowGone { window });
        }
        Ok(self.background.get())
    }
}

impl PointerPosition for ContractDriver {
    fn pointer(&self) -> Result<Point, BackendError> {
        self.unsupported(&[BackendOperation::PointerRead])?;
        Ok(if self.fault == Fault::PointerMisreported {
            Point::new(POINTER.x + 1, POINTER.y)
        } else {
            POINTER
        })
    }
}

impl WindowSizeLimitsRead for ContractDriver {
    fn size_limits(&self, _window: WindowId) -> Result<WindowSizeLimits, BackendError> {
        self.unsupported(&[BackendOperation::WindowSizeLimitsRead])?;
        Ok(if self.fault == Fault::SizeLimitsMisreported {
            WindowSizeLimits::default()
        } else {
            SIZE_LIMITS
        })
    }
}

impl OutputEnumeration for ContractDriver {
    fn outputs(&self) -> Result<Vec<OutputInfo>, BackendError> {
        self.unsupported(&[BackendOperation::OutputEnumerate])?;
        let (x, y, width, height) = OUTPUT_FRAME;
        let x = if self.fault == Fault::OutputFrameMisreported {
            x + 1
        } else {
            x
        };
        let synthetic = || OutputInfo {
            identity: None,
            physical_size: tessera_core::PhysicalSize::Unknown(
                tessera_core::PhysicalUnknown::Unsupported,
            ),
            output: OUTPUT,
            name: "HDMI-1".to_owned(),
            frame: Some(rect(x, y, width, height)),
            primary: true,
            connected: true,
            connector: None,
        };
        Ok(match self.fault {
            Fault::OutputsEmpty => Vec::new(),
            Fault::OutputsDuplicated => vec![synthetic(), synthetic()],
            _ => vec![synthetic()],
        })
    }
}
impl OutputGeometry for ContractDriver {
    fn scale(
        &self,
        _output: tessera_backend::OutputId,
    ) -> Result<tessera_core::geometry::RationalScale, tessera_backend::BackendError> {
        Err(tessera_backend::unsupported_operation(
            tessera_backend::BackendOperation::OutputGeometryRead,
            tessera_backend::UnsupportedReason::NotImplemented,
        ))
    }
    fn rotation(
        &self,
        _output: tessera_backend::OutputId,
    ) -> Result<tessera_core::geometry::Rotation, tessera_backend::BackendError> {
        Err(tessera_backend::unsupported_operation(
            tessera_backend::BackendOperation::OutputGeometryRead,
            tessera_backend::UnsupportedReason::NotImplemented,
        ))
    }
    fn work_area_source(&self) -> WorkAreaSource {
        WorkAreaSource::TesseraComputedFromReservations
    }
    fn work_area(&self, output: OutputId) -> Result<Rect, BackendError> {
        self.unsupported(&[BackendOperation::OutputGeometryRead])?;
        if output != OUTPUT && self.fault != Fault::OutputsUnknownAccepted {
            return Err(tessera_backend::unknown_output(output));
        }
        Ok(match self.fault {
            // Consumes the whole monitor, so it cannot sit inside the frame.
            Fault::OutputsWorkAreaOutsideFrame => rect(-100, 0, 500, 100),
            _ => rect(0, 0, 1920, 1080),
        })
    }
}
impl WindowMinimize for ContractDriver {
    fn minimize_window(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError> {
        if let Some((_, answer)) = self.refused(&[BackendOperation::WindowMinimize]) {
            return answer.result();
        }
        self.state_change(window, &self.iconic, true)
    }
}

impl GlobalHotkeyRegister for ContractDriver {
    fn poll_reregister_keymap(
        &self,
    ) -> Result<
        Option<tessera_backend::OperationResult<tessera_backend::HotkeyRegisterOutcome>>,
        tessera_backend::BackendError,
    > {
        Ok(None)
    }
    fn conflict_detection(&self) -> tessera_backend::facets::ConflictDetection {
        tessera_backend::facets::ConflictDetection::RegistrationOnly
    }

    fn register(
        &self,
        bindings: &[KeyBinding],
    ) -> Result<OperationResult<HotkeyRegisterOutcome>, BackendError> {
        if let Some((_, answer)) = self.refused(&[BackendOperation::GlobalHotkeyRegister]) {
            return answer.result();
        }
        let mut grabbed = self.grabbed.borrow_mut();
        // A call replaces the set Tessera owns; the faults model adapters that
        // keep accumulating grabs instead.
        if !matches!(
            self.fault,
            Fault::ShortcutReregisterCollides | Fault::ShortcutUnregisterLeaks
        ) {
            grabbed.clear();
        }
        let mut collisions = Vec::new();
        for binding in bindings {
            if self.fault != Fault::ShortcutOccupiedStolen && self.occupied.contains(&binding.chord)
            {
                collisions.push(BindingCollision {
                    binding: binding.clone(),
                    owner: BindingOwner::Occupied {
                        owner: Some("terminal".to_owned()),
                    },
                });
            } else if grabbed.contains(&binding.chord) {
                match self.fault {
                    Fault::ShortcutDuplicateUnreported => {}
                    Fault::ShortcutDuplicateWrongBinding => collisions.push(BindingCollision {
                        binding: bindings[0].clone(),
                        owner: BindingOwner::Duplicate,
                    }),
                    _ => collisions.push(BindingCollision {
                        binding: binding.clone(),
                        owner: BindingOwner::Duplicate,
                    }),
                }
            } else {
                grabbed.push(binding.chord.clone());
            }
        }
        let outcome = if collisions.is_empty() {
            HotkeyRegisterOutcome::Executed { collisions }
        } else {
            HotkeyRegisterOutcome::NoOp { collisions }
        };
        Ok(OperationResult::Applied {
            observed: outcome,
            at: std::time::Instant::now(),
        })
    }
}
impl GlobalHotkeyUnregister for ContractDriver {
    fn unregister(&self) -> Result<OperationResult<HotkeyUnregisterOutcome>, BackendError> {
        if let Some((_, answer)) = self.refused(&[BackendOperation::GlobalHotkeyUnregister]) {
            return answer.result();
        }
        match self.fault {
            Fault::ShortcutUnregisterFails => Err(BackendError::protocol(
                tessera_backend::BackendOperation::GlobalHotkeyUnregister,
                "denied",
            )),
            Fault::ShortcutUnregisterLeaks => Ok(OperationResult::Applied {
                observed: HotkeyUnregisterOutcome::Executed,
                at: std::time::Instant::now(),
            }),
            _ => {
                let had_grabs = !self.grabbed.borrow().is_empty();
                self.grabbed.borrow_mut().clear();
                let outcome = if had_grabs {
                    HotkeyUnregisterOutcome::Executed
                } else {
                    HotkeyUnregisterOutcome::NoOp
                };
                Ok(OperationResult::Applied {
                    observed: outcome,
                    at: std::time::Instant::now(),
                })
            }
        }
    }
}

/// Each injected fault with the contract rule that must catch it.
///
/// Several faults may share a rule: the ones that make an operation answer
/// something else than its work prove that no answer class slips through.
const FAULT_CASES: &[(Fault, &str)] = &[
    (Fault::InventoryWindowMissing, "inventory.window-missing"),
    (
        Fault::InventoryGoneWindowListed,
        "inventory.gone-window-listed",
    ),
    (
        Fault::InventoryFrameMisreported,
        "inventory.frame-misreported",
    ),
    (Fault::FocusReadMisreported, "focus.read-misreported"),
    (Fault::FocusNotObserved, "focus.focus-not-observed"),
    (Fault::FocusNotObserved, "focus.noop.reported-executed"),
    (Fault::PointerMisreported, "outputs.pointer-misreported"),
    (
        Fault::SizeLimitsMisreported,
        "inventory.size-limits-misreported",
    ),
    (Fault::OutputFrameMisreported, "outputs.frame-misreported"),
    (Fault::WorkspacesMisreported, "workspace.list-misreported"),
    (
        Fault::WorkspaceActivateReadLies,
        "workspace.activate-not-observed",
    ),
    (
        Fault::Answers(BackendOperation::WindowEnumerate, Answer::Unsupported),
        "inventory.snapshot-failed",
    ),
    (
        Fault::Answers(BackendOperation::WindowObserve, Answer::Unsupported),
        "inventory.events-failed",
    ),
    (
        Fault::GeometryLiesApplied,
        "geometry.applied-without-exact-frame",
    ),
    (Fault::GeometryWrongWindow, "geometry.wrong-window"),
    (
        Fault::GeometryRequestedNotEchoed,
        "geometry.requested-not-echoed",
    ),
    (
        Fault::GeometryConfirmsPrevious,
        "geometry.confirmation-correlates",
    ),
    (
        Fault::GeometryClampedWithoutDifference,
        "geometry.mismatch-status-with-exact-frame",
    ),
    (
        Fault::GeometryAcceptsGoneWindow,
        "geometry.gone-window-succeeded",
    ),
    (
        Fault::GeometryAppliedNotObserved,
        "geometry.applied-not-observed",
    ),
    (
        Fault::Answers(BackendOperation::WindowMove, Answer::Unsupported),
        "geometry.request-failed",
    ),
    (Fault::GeometrySubmitWrongError, "geometry.submit-error"),
    (
        Fault::GeometryUnmaximizeRaisesUnsupported,
        "geometry.unmaximize-error",
    ),
    (
        Fault::Answers(BackendOperation::WindowUnmaximize, Answer::Unsupported),
        "geometry.unmaximize-error",
    ),
    (
        Fault::GeometryUnmaximizeGoneWindow,
        "geometry.unmaximize-gone-window-succeeded",
    ),
    (
        Fault::Answers(BackendOperation::WindowMinimize, Answer::Unsupported),
        "geometry.minimize-error",
    ),
    (
        Fault::Answers(BackendOperation::WindowMaximize, Answer::Denied),
        "geometry.maximize-error",
    ),
    (
        Fault::Answers(BackendOperation::WindowFocusRead, Answer::Unsupported),
        "focus.read-failed",
    ),
    (Fault::RestoreWithoutFocus, "focus.minimized-not-restored"),
    (Fault::FocusLeavesMinimized, "focus.minimized-not-restored"),
    (Fault::FocusNoOp, "focus.focus-not-observed"),
    (
        Fault::Answers(BackendOperation::WindowFocusRequest, Answer::Denied),
        "focus.focus-failed",
    ),
    (Fault::FocusAcceptsGoneWindow, "focus.gone-window-succeeded"),
    (Fault::FocusWarpRaisesUnsupported, "focus.warp-error"),
    (Fault::WorkspacesEmpty, "workspace.no-workspaces"),
    (
        Fault::WorkspacesDuplicated,
        "workspace.duplicate-workspaces",
    ),
    (
        Fault::WorkspaceActiveUnlisted,
        "workspace.active-not-listed",
    ),
    (
        Fault::Answers(BackendOperation::WorkspaceEnumerate, Answer::Unsupported),
        "workspace.list-failed",
    ),
    (
        Fault::WorkspaceActivateNoOp,
        "workspace.activate-not-observed",
    ),
    (
        Fault::Answers(BackendOperation::WorkspaceActivate, Answer::Denied),
        "workspace.activate-not-observed",
    ),
    (
        Fault::WorkspaceActivateUnknown,
        "workspace.activate-unknown-accepted",
    ),
    (
        Fault::WorkspaceMoveNotObserved,
        "workspace.move-not-observed",
    ),
    (
        Fault::Answers(BackendOperation::WindowWorkspaceMove, Answer::Unsupported),
        "workspace.move-failed",
    ),
    (
        Fault::WorkspaceMoveUnknown,
        "workspace.move-unknown-accepted",
    ),
    (Fault::StickyNotObserved, "workspace.sticky-not-observed"),
    (
        Fault::Answers(BackendOperation::WindowSticky, Answer::Pending),
        "workspace.sticky-error",
    ),
    (
        Fault::Answers(BackendOperation::WindowAbove, Answer::Pending),
        "stacking.above-error",
    ),
    (
        Fault::Answers(BackendOperation::WindowBackground, Answer::Pending),
        "stacking.background-error",
    ),
    (Fault::AboveNotObserved, "stacking.above-not-observed"),
    (
        Fault::BackgroundNotObserved,
        "stacking.background-not-observed",
    ),
    (
        Fault::Answers(BackendOperation::PointerRead, Answer::Unsupported),
        "outputs.pointer-failed",
    ),
    (
        Fault::Answers(BackendOperation::WindowSizeLimitsRead, Answer::Unsupported),
        "inventory.size-limits-failed",
    ),
    (Fault::OutputsEmpty, "outputs.none-reported"),
    (Fault::OutputsDuplicated, "outputs.duplicate-identities"),
    (
        Fault::OutputsWorkAreaOutsideFrame,
        "outputs.work-area-outside-frame",
    ),
    (
        Fault::OutputsUnknownAccepted,
        "outputs.unknown-output-accepted",
    ),
    (
        Fault::Answers(BackendOperation::OutputEnumerate, Answer::Unsupported),
        "outputs.list-failed",
    ),
    (
        Fault::Answers(BackendOperation::OutputGeometryRead, Answer::Unsupported),
        "outputs.work-area-failed",
    ),
    (
        Fault::Answers(BackendOperation::OutputObserve, Answer::Unsupported),
        "outputs.watch-failed",
    ),
    (
        Fault::ShortcutDuplicateUnreported,
        "shortcut.duplicate-unreported",
    ),
    (
        Fault::ShortcutDuplicateWrongBinding,
        "shortcut.duplicate-wrong-binding",
    ),
    (
        Fault::ShortcutOccupiedStolen,
        "shortcut.occupied-chord-stolen",
    ),
    (
        Fault::ShortcutUnregisterLeaks,
        "shortcut.unregister-leaks-grabs",
    ),
    (
        Fault::ShortcutReregisterCollides,
        "shortcut.reregister-collides-with-itself",
    ),
    (Fault::ShortcutUnregisterFails, "shortcut.unregister-failed"),
    (
        Fault::Answers(BackendOperation::GlobalHotkeyRegister, Answer::Denied),
        "shortcut.empty-register",
    ),
    (
        Fault::Answers(
            BackendOperation::GlobalHotkeyUnregister,
            Answer::Unsupported,
        ),
        "shortcut.unregister-unexpected",
    ),
];

#[test]
fn an_asynchronous_placement_handle_serves_both_placement_operations() {
    // The asynchronous `submit` places the whole frame on its own, so an
    // adapter exposing only that handle serves the move and the resize.
    let driver = ContractDriver::new(Fault::None);
    let subject = ContractSubject {
        geometry_submit: Some(&driver),
        ..ContractSubject::new()
    };
    assert!(subject.implements(BackendOperation::WindowMove));
    assert!(subject.implements(BackendOperation::WindowResize));
    assert!(!ContractSubject::new().implements(BackendOperation::WindowMove));
}

#[test]
fn a_new_subject_implements_no_operation() {
    // `new` is the derived default: a field added to the subject starts absent, and only
    // `from_driver` or a struct literal may expose it.
    let subject = ContractSubject::new();
    for operation in BackendOperation::ALL {
        assert!(
            !subject.implements(operation),
            "{operation} on an empty subject"
        );
    }
}

#[test]
fn every_declared_facet_must_be_exposed_even_without_a_case() {
    // A capability report that claims inspection, decorations and the picker
    // while the driver hands out nothing is a lie, before any of their cases
    // can run.
    let driver = ContractDriver::new(Fault::None);
    let subject = ContractSubject {
        geometry_request: Some(&driver),
        geometry_submit: Some(&driver),
        window_minimize: Some(&driver),
        window_maximize: Some(&driver),
        window_focus_read: Some(&driver),
        window_focus_request: Some(&driver),
        workspace_enumeration: Some(&driver),
        workspace_activation: Some(&driver),
        window_workspace_move: Some(&driver),
        window_sticky: Some(&driver),
        window_above: Some(&driver),
        window_background: Some(&driver),
        pointer_position: Some(&driver),
        window_size_limits: Some(&driver),
        output_enumeration: Some(&driver),
        output_geometry: Some(&driver),
        hotkey_register: Some(&driver),
        hotkey_unregister: Some(&driver),
        ..ContractSubject::new()
    };
    let violations = contract::violations(
        &subject,
        &CapabilityReport::from_operations(
            OperationSet::all()
                .without(BackendOperation::WindowEnumerate)
                .without(BackendOperation::WindowObserve),
        ),
        &reference_fixture(&driver),
    );
    assert_eq!(
        violations,
        vec![
            "window_geometry_read.operation-missing".to_owned(),
            "window_fullscreen.operation-missing".to_owned(),
            "output_observe.operation-missing".to_owned(),
            "decoration_read.operation-missing".to_owned(),
            "decoration_set.operation-missing".to_owned(),
            "window_pick.operation-missing".to_owned(),
            "window_inspect.operation-missing".to_owned(),
            // A state change answered without a session to read it back is not applied.
            "geometry.unmaximize-not-observed: no session to read back".to_owned(),
            "workspace.move-not-observed: 0: no session to read back".to_owned(),
            "workspace.move-not-observed: 1: no session to read back".to_owned(),
            "workspace.move-not-observed: 2: no session to read back".to_owned(),
            "workspace.sticky-not-observed: true: no session to read back".to_owned(),
            "workspace.sticky-not-observed: false: no session to read back".to_owned(),
            "geometry.maximize-not-observed: no session to read back".to_owned(),
            "geometry.minimize-not-observed: no session to read back".to_owned(),
            "focus.minimized-not-judged: missing session or focus facet".to_owned(),
        ]
    );
}

#[test]
fn reference_facets_satisfy_every_contract_invariant() {
    let violations = contract_violations(&ContractDriver::new(Fault::None));
    assert!(
        violations.is_empty(),
        "supported facets must satisfy the contract: {violations:#?}"
    );
}

#[test]
fn partial_or_lying_facets_fail_their_contract() {
    for (fault, rule) in FAULT_CASES {
        let violations = contract_violations(&ContractDriver::new(*fault));
        assert!(
            violations.iter().any(|found| found.starts_with(rule)),
            "{fault:?} must be reported as `{rule}`, got {violations:#?}"
        );
    }
}

/// Mutation self-test: flipping one rule of the reference must make `run` report that rule's
/// tag, so a silently weakened kit fails.
#[test]
fn mutation_every_flipped_rule_is_reported_by_run_with_its_tag() {
    for (fault, rule) in FAULT_CASES {
        let driver = ContractDriver::new(*fault);
        let found = run(&ReferenceHarness::new(&driver));
        assert!(
            found
                .iter()
                .any(|violation| violation.tag.starts_with(rule)),
            "{fault:?} must be reported by `run` as `{rule}`, got {found:#?}"
        );
    }
}

#[test]
fn mutation_every_case_rule_has_a_flip_run_reports() {
    for case in contract::CASES
        .iter()
        .filter(|case| reference_operations().contains(case.operation))
    {
        let reported = FAULT_CASES.iter().any(|(fault, rule)| {
            rule.starts_with(case.rule)
                && run(&ReferenceHarness::new(&ContractDriver::new(*fault)))
                    .iter()
                    .any(|violation| violation.tag.starts_with(rule))
        });
        assert!(
            reported,
            "no flip of the `{}` rule is reported by `run`",
            case.rule
        );
    }
}

#[test]
fn every_fault_is_confined_to_its_own_facet() {
    for (fault, rule) in FAULT_CASES {
        let facet = rule.split('.').next().expect("rule has a facet prefix");
        // A lie in the inventory breaks every observation built on it, and output changes
        // share the window event stream, so a refused watch breaks its readers too.
        if facet == "inventory" || *rule == "outputs.watch-failed" {
            continue;
        }
        let violations = contract_violations(&ContractDriver::new(*fault));
        assert!(
            violations
                .iter()
                .all(|found| found.starts_with(&format!("{facet}."))),
            "{fault:?} leaked into another facet: {violations:#?}"
        );
    }
}

#[test]
fn every_case_has_a_fault_proving_it_catches_a_lie() {
    // The inspection, decorations and picker cases have their faults in
    // `contract_cases.rs`.
    for case in contract::CASES
        .iter()
        .filter(|case| reference_operations().contains(case.operation))
    {
        let caught = FAULT_CASES.iter().any(|(fault, rule)| {
            let driver = ContractDriver::new(*fault);
            (case.check)(
                &ContractSubject {
                    minimized_window: Some(minimized_window()),
                    ..ContractSubject::from_driver(&driver)
                },
                &reference_fixture(&driver),
            )
            .iter()
            .any(|found| found.starts_with(rule))
        });
        assert!(
            caught,
            "the {} case for {} has no fault proving it catches a lie",
            case.rule, case.operation
        );
    }
}

#[test]
fn every_operation_is_exercised_by_a_case() {
    for operation in BackendOperation::ALL {
        assert!(
            contract::CASES
                .iter()
                .any(|case| case.operation == operation || case.also_covers.contains(&operation)),
            "no contract case exercises {operation}"
        );
    }
}

/// The operations an adapter may declare on their own, grouped by the handle
/// they share: one declares `WindowWorkspaceMove` without
/// `WorkspaceEnumerate`, another `WindowFocusRead` without
/// `WindowFocusRequest`.
const PROFILES: &[&[BackendOperation]] = &[
    &[BackendOperation::WindowEnumerate],
    &[BackendOperation::WindowObserve],
    &[BackendOperation::WindowGeometryRead],
    PLACEMENT,
    &[BackendOperation::WindowMinimize],
    MAXIMIZING,
    &[BackendOperation::WindowFocusRead],
    &[
        BackendOperation::WindowFocusRequest,
        BackendOperation::WindowFocusRead,
    ],
    LISTING,
    &[BackendOperation::WorkspaceActivate],
    &[BackendOperation::WindowWorkspaceMove],
    &[BackendOperation::WindowSticky],
    &[BackendOperation::WindowAbove],
    &[BackendOperation::WindowBackground],
    &[BackendOperation::PointerRead],
    &[BackendOperation::WindowSizeLimitsRead],
    &[
        BackendOperation::OutputEnumerate,
        BackendOperation::OutputGeometryRead,
    ],
    &[BackendOperation::OutputObserve],
    SHORTCUTS,
    // Fullscreen is session-served, without a facet: it still declares alone.
    &[BackendOperation::WindowFullscreen],
];

#[test]
fn a_facet_declared_on_its_own_is_never_skipped_nor_passed_as_unsupported() {
    let profiled = PROFILES
        .iter()
        .flat_map(|profile| profile.iter())
        .fold(OperationSet::empty(), |set, operation| set.with(*operation));
    assert_eq!(profiled, reference_operations());
    for profile in PROFILES {
        let declared = OperationSet::from_slice(profile);
        let honest = ContractDriver::declaring(Fault::None, declared);
        assert_eq!(
            contract::declaration_mismatches(declared, &honest),
            Vec::<String>::new(),
            "{profile:?}"
        );
        let violations = contract_violations(&honest);
        assert!(
            violations.is_empty(),
            "{profile:?} must satisfy its own contract: {violations:#?}"
        );
        for operation in *profile {
            let liar = ContractDriver::declaring(
                Fault::Answers(*operation, Answer::Unsupported),
                declared,
            );
            assert!(
                !contract_violations(&liar).is_empty(),
                "{operation} declared on its own, answering only `unsupported`, passed"
            );
        }
    }
}

#[test]
fn output_observation_served_by_the_event_stream_is_checked_through_it() {
    let declared = OperationSet::empty().with(BackendOperation::OutputObserve);
    let honest = ContractDriver::declaring(Fault::None, declared);
    assert_eq!(
        contract::declaration_mismatches(declared, &honest),
        Vec::<String>::new()
    );
    assert_eq!(contract_violations(&honest), Vec::<String>::new());
    let liar = ContractDriver::declaring(
        Fault::Answers(BackendOperation::OutputObserve, Answer::Unsupported),
        declared,
    );
    let violations = contract_violations(&liar);
    assert!(
        violations
            .iter()
            .any(|found| found.starts_with("outputs.watch-failed")),
        "{violations:#?}"
    );
}

#[test]
fn reference_geometry_reports_clamping_instead_of_success() {
    let driver = ContractDriver::new(Fault::None);
    let result = driver
        .request(WINDOW, rect(0, 0, 4000, 1080))
        .expect("known window");
    let tessera_backend::OperationResult::Partial {
        observed: Some(outcome),
        detail: tessera_backend::DiagnosticCode::IncompleteObservation,
    } = result
    else {
        panic!("clamped frame should retain partial observation");
    };
    assert_eq!(outcome.status, GeometryStatus::Clamped);
    assert!(!outcome.is_success());
    assert!(outcome.is_terminal_mismatch());
    assert_eq!(outcome.effective, rect(0, 0, SCREEN_WIDTH, 1080));
}

#[test]
fn the_default_pointer_warp_is_explicitly_unsupported() {
    let driver = ContractDriver::new(Fault::None);
    assert!(
        matches!(
            driver.warp_pointer(WINDOW),
            Ok(OperationResult::Unsupported {
                reason: DiagnosticCode::OperationAbsent,
            })
        ),
        "default pointer warp must report an explicitly unsupported operation"
    );
}

#[test]
fn stub_session_facets_satisfy_the_stateless_contract_rules() {
    // The registry stub is deliberately stateless, so only the rules it can
    // honestly satisfy are asserted: geometry honesty and shortcut hygiene.
    let session = BackendRegistry::new()
        .register(&REFERENCE_FACTORY)
        .select(None)
        .expect("available");
    let geometry = tessera_backend_test_support::contract::geometry_violations(
        session.geometry_request().expect("geometry operation"),
        None,
        &reference_fixture(&ContractDriver::new(Fault::None)),
    );
    assert_eq!(geometry.len(), 1, "unexpected violations: {geometry:?}");
    assert!(
        geometry[0].starts_with("geometry.gone-window-succeeded"),
        "the stub accepts every window by design: {geometry:?}"
    );
}
