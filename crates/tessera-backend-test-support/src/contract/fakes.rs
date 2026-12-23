// SPDX-License-Identifier: GPL-3.0-or-later
//! Test doubles shared by the integration tests of this crate.
//!
//! They live in the library because every test binary uses a different subset,
//! and library items are never reported as dead code.

use std::sync::{Arc, Mutex};
use std::time::Instant;
use tessera_backend::capabilities::{BackendOperation, OperationSet};
use tessera_backend::facets::{
    DecorationFacet, Decorations, FrameExtents, GeometryRequest, GlobalHotkeyRegister,
    GlobalHotkeyUnregister, OutputEnumeration, OutputGeometry, OutputId, PickerFacet,
    RequestStatus, WindowFocusRead, WindowFocusRequest, WindowFullscreen, WindowInfo,
    WindowStateOutcome, WindowWorkspaceMove, WorkspaceActivation, WorkspaceEnumeration,
};
use tessera_backend::inspection::InspectionFacet;
use tessera_backend::operation::{Clock, OperationResult, SystemClock};
use tessera_backend::registry::{BackendError, BackendEvent, SessionDriver};
use tessera_backend::{
    BackendFactory, BackendSlug, OutputInfo, Probe, Snapshot, UnavailableReason, WindowId,
};
use tessera_backend::{FACET_OPERATIONS, Facet};
use tessera_core::WorkspaceId;
use tessera_core::observed::WindowMembership;

use super::NativeFacts;
use super::monitors::{NativeMonitor, listed_monitors};
pub use super::rect;

mod populated;
pub use self::populated::{fault_events, populated};

/// Neutral slugs the fake adapters declare; this crate knows no real adapter.
pub const PRIMARY: BackendSlug = BackendSlug::new("primary");
pub const SECONDARY: BackendSlug = BackendSlug::new("secondary");

/// The operations a driver needs to be selectable, and nothing else, over a
/// one-window, one-workspace session.
///
/// A fake that tests something other than the required operations still has to
/// declare them to be selected; it forwards them to this driver instead of
/// claiming them without exposing them.
pub fn required_operations() -> FacetDriver {
    let window = WindowId::new(0x10_0001);
    let screen = rect(0, 0, 1920, 1080);
    FacetDriver::new(
        OperationSet::from_slice(&BackendOperation::TILING_REQUIRED),
        Snapshot {
            screen,
            active_window: Some(window),
            windows: vec![WindowInfo {
                window,
                frame: screen,
                client: screen,
                extents: Some(FrameExtents::default()),
                state: crate::ordinary(),
                membership: WindowMembership::One(WorkspaceId::new(0)),
                output: None,
            }],
            workspace: WorkspaceId::new(0),
            workspaces: vec![WorkspaceId::new(0)],
            elsewhere: tessera_core::observed::Observed::Known(Vec::new()),
            workspace_names: vec![String::new()],
            workspace_keys: Vec::new(),
            outputs: Vec::new(),
        },
    )
}

/// Registration only accepts `'static` factories, so a test factory has to be
/// leaked the same way a compiled-in one lives for the whole process.
pub fn leaked<T>(value: T) -> &'static T {
    Box::leak(Box::new(value))
}

/// The operations the shared registry factories declare for [`FacetDriver`].
///
/// The driver implements every operation and exposes exactly the set it is
/// built with, so a factory may declare any subset of these operations:
/// what it declares is what the session hands out.
pub const FACET_DRIVER_OPERATIONS: [BackendOperation; 21] = [
    BackendOperation::WindowEnumerate,
    BackendOperation::WindowObserve,
    BackendOperation::WindowGeometryRead,
    BackendOperation::WindowMove,
    BackendOperation::WindowResize,
    BackendOperation::WindowFocusRead,
    BackendOperation::WindowFocusRequest,
    BackendOperation::WorkspaceEnumerate,
    BackendOperation::WorkspaceObserve,
    BackendOperation::WorkspaceActivate,
    BackendOperation::WindowWorkspaceMove,
    BackendOperation::OutputEnumerate,
    BackendOperation::OutputGeometryRead,
    BackendOperation::OutputObserve,
    BackendOperation::GlobalHotkeyRegister,
    BackendOperation::GlobalHotkeyUnregister,
    BackendOperation::DecorationRead,
    BackendOperation::DecorationSet,
    BackendOperation::WindowPick,
    BackendOperation::WindowInspect,
    BackendOperation::WindowFullscreen,
];
/// Facets `FacetDriver` implements: every facet it does not list in
/// [`FACET_DRIVER_UNIMPLEMENTED_FACETS`]. The declared operations of its factories are
/// [`OperationSet::serving`] of these, so the two cannot drift
/// (`the_shared_fakes_declare_what_the_facet_table_derives`).
pub const FACET_DRIVER_FACETS: [Facet; 14] = [
    Facet::GeometryRequest,
    Facet::WindowFullscreen,
    Facet::WindowFocusRead,
    Facet::WindowFocusRequest,
    Facet::WorkspaceEnumeration,
    Facet::WorkspaceActivation,
    Facet::WindowWorkspaceMove,
    Facet::OutputEnumeration,
    Facet::OutputGeometry,
    Facet::HotkeyRegister,
    Facet::HotkeyUnregister,
    Facet::Inspection,
    Facet::Decorations,
    Facet::Picker,
];

/// The inventory operations `FacetDriver` always exposes.
pub const FACET_DRIVER_INVENTORY_OPERATIONS: &[BackendOperation] = &[
    BackendOperation::WindowEnumerate,
    BackendOperation::WindowGeometryRead,
    BackendOperation::WindowObserve,
];

/// Facets `FacetDriver` does not implement.
pub const FACET_DRIVER_UNIMPLEMENTED_FACETS: &[Facet] = &[
    Facet::GeometrySubmit,
    Facet::WindowMinimize,
    Facet::WindowMaximize,
    Facet::WindowSticky,
    Facet::WindowAbove,
    Facet::WindowBackground,
    Facet::PointerPosition,
    Facet::WindowSizeLimits,
];

/// Session driver that implements every operation in [`FACET_DRIVER_OPERATIONS`]
/// and exposes exactly the ones it is built with.
///
/// Its focused window, workspace, work area and inspection are all derived
/// from the snapshot it is built with. Pattern: none; a test double whose
/// only rule is that its declared operations and its exposed operations are one set
/// (`the_shared_fakes_expose_exactly_what_they_declare`).
pub struct FacetDriver {
    pub(super) operations: OperationSet,
    pub(super) snapshot: Snapshot,
    pub(super) decoration_requests: Mutex<Vec<(WindowId, Decorations)>>,
    pub(super) clock: Arc<dyn Clock>,
    pub(super) pipeline: tessera_backend::pipeline::EventPipeline,
    pub(super) facts: tessera_backend::WindowFactSet,
}

impl FacetDriver {
    pub fn new(operations: OperationSet, snapshot: Snapshot) -> Self {
        Self {
            operations,
            snapshot,
            decoration_requests: Mutex::new(Vec::new()),
            clock: Arc::new(SystemClock),
            pipeline: tessera_backend::pipeline::EventPipeline::new(),
            facts: tessera_backend::WindowFactSet::all(),
        }
    }

    /// The same driver, declaring it observes `facts` only.
    #[must_use]
    pub fn with_observable_facts(self, facts: tessera_backend::WindowFactSet) -> Self {
        Self { facts, ..self }
    }

    /// The same driver, stamping operation timestamps with `clock`.
    #[must_use]
    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    /// Current monotonic instant from the injected [`Clock`].
    pub(super) fn now(&self) -> Instant {
        self.clock.now()
    }

    /// The same driver, exposing `operations` instead.
    pub fn with_operations(self, operations: OperationSet) -> Self {
        Self { operations, ..self }
    }

    /// Every decorations request received, in order.
    pub fn decoration_requests(&self) -> Vec<(WindowId, Decorations)> {
        self.decoration_requests
            .lock()
            .expect("decoration requests")
            .clone()
    }

    /// What its snapshot, the platform of this double, holds for `window`. It has no pointer and
    /// no size limits facet, so neither has a native value.
    pub fn native(&self, window: WindowId) -> NativeFacts {
        let snapshot = &self.snapshot;
        NativeFacts {
            frame: snapshot.window(window).map(|info| info.frame),
            focused: Some(snapshot.active_window),
            pointer: None,
            size_limits: None,
            output_frames: Some(
                snapshot
                    .outputs
                    .iter()
                    .filter(|output| output.connected)
                    .filter_map(|output| output.frame)
                    .collect(),
            ),
            workspaces: Some(snapshot.workspaces.clone()),
            active_workspace: Some(snapshot.workspace),
        }
    }

    pub(super) fn window(&self) -> WindowId {
        self.snapshot
            .active_window
            .expect("the fixture snapshot has an active window")
    }

    /// Whether the double exposes `facet`: every operation of its
    /// [`FACET_OPERATIONS`] row is declared, since one handle cannot answer
    /// the operations of its row independently (the "all" meaning).
    fn exposes(&self, facet: Facet) -> bool {
        FACET_OPERATIONS
            .iter()
            .find(|(listed, _)| *listed == facet)
            .is_some_and(|(_, operations)| {
                operations
                    .iter()
                    .all(|operation| self.operations.contains(*operation))
            })
    }
}

impl WindowFullscreen for FacetDriver {
    /// The Real-capable double answers from the built snapshot: the request
    /// is recorded as executed, never re-read from a compositor.
    fn set_fullscreen(
        &self,
        window: WindowId,
        _fullscreen: bool,
    ) -> Result<OperationResult<WindowStateOutcome>, BackendError> {
        Ok(OperationResult::Applied {
            observed: WindowStateOutcome {
                window,
                status: RequestStatus::Executed,
            },
            at: self.now(),
        })
    }
}

impl SessionDriver for FacetDriver {
    fn observable_facts(&self) -> tessera_backend::WindowFactSet {
        self.facts
    }

    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        self.pipeline.snapshot_read();
        Ok(self.snapshot.clone())
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        self.pipeline
            .push(BackendEvent::ActiveWindowChanged(Some(self.window())));
        Ok(self.pipeline.drain())
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn session_operations(&self) -> OperationSet {
        // The session contract serves the inventory, the window geometry and the
        // window changes; it is one group, so it is exposed whole or not at all.
        let session = [
            BackendOperation::WindowEnumerate,
            BackendOperation::WindowGeometryRead,
            BackendOperation::WindowObserve,
        ];
        let contract = if session
            .iter()
            .all(|operation| self.operations.contains(*operation))
        {
            OperationSet::from_slice(&session)
        } else {
            OperationSet::empty()
        };
        // Output changes arrive through the event stream.
        if self.operations.contains(BackendOperation::OutputObserve) {
            contract.with(BackendOperation::OutputObserve)
        } else {
            contract
        }
    }

    fn geometry_request(&self) -> Option<&dyn GeometryRequest> {
        self.exposes(Facet::GeometryRequest).then_some(self)
    }

    // `geometry_submit`, `window_minimize`, `window_maximize` and `window_sticky`
    // stay absent: the double does not implement them, so it never hands them out.
    /// Real-capable doubles hand out the fullscreen facet; fallback doubles
    /// built without the operation keep it absent.
    fn window_fullscreen(&self) -> Option<&dyn WindowFullscreen> {
        self.exposes(Facet::WindowFullscreen).then_some(self)
    }

    fn window_focus_read(&self) -> Option<&dyn WindowFocusRead> {
        self.exposes(Facet::WindowFocusRead).then_some(self)
    }

    fn window_focus_request(&self) -> Option<&dyn WindowFocusRequest> {
        self.exposes(Facet::WindowFocusRequest).then_some(self)
    }

    fn workspace_enumeration(&self) -> Option<&dyn WorkspaceEnumeration> {
        self.exposes(Facet::WorkspaceEnumeration).then_some(self)
    }

    fn workspace_activation(&self) -> Option<&dyn WorkspaceActivation> {
        self.exposes(Facet::WorkspaceActivation).then_some(self)
    }

    fn window_workspace_move(&self) -> Option<&dyn WindowWorkspaceMove> {
        self.exposes(Facet::WindowWorkspaceMove).then_some(self)
    }

    fn output_enumeration(&self) -> Option<&dyn OutputEnumeration> {
        self.exposes(Facet::OutputEnumeration).then_some(self)
    }

    fn output_geometry(&self) -> Option<&dyn OutputGeometry> {
        self.exposes(Facet::OutputGeometry).then_some(self)
    }

    fn hotkey_register(&self) -> Option<&dyn GlobalHotkeyRegister> {
        self.exposes(Facet::HotkeyRegister).then_some(self)
    }

    fn hotkey_unregister(&self) -> Option<&dyn GlobalHotkeyUnregister> {
        self.exposes(Facet::HotkeyUnregister).then_some(self)
    }

    fn inspection(&self) -> Option<&dyn InspectionFacet> {
        self.exposes(Facet::Inspection).then_some(self)
    }

    fn decorations(&self) -> Option<&dyn DecorationFacet> {
        self.exposes(Facet::Decorations).then_some(self)
    }

    fn picker(&self) -> Option<&dyn PickerFacet> {
        self.exposes(Facet::Picker).then_some(self)
    }

    fn screen_space(&self) -> tessera_backend::ScreenSpace {
        tessera_backend::ScreenSpace::Root
    }
}

const STUB_WINDOW: WindowId = WindowId::new(0x4a00001);

const STUB_WORKSPACE: WorkspaceId = WorkspaceId::new(0);

const STUB_OUTPUT: OutputId = OutputId::new(7);

/// One window, one workspace, one output: the session every `StubFactory` opens.
/// The stub output less a 32-pixel top panel.
fn panel_work_area() -> tessera_core::geometry::Rect {
    rect(0, 32, 1920, 1048)
}

pub fn snapshot() -> Snapshot {
    Snapshot {
        screen: rect(0, 0, 1920, 1080),
        active_window: Some(STUB_WINDOW),
        windows: vec![WindowInfo {
            window: STUB_WINDOW,
            frame: rect(0, 0, 960, 1080),
            client: rect(0, 0, 960, 1080),
            extents: Some(FrameExtents::default()),
            state: crate::ordinary(),
            membership: WindowMembership::One(STUB_WORKSPACE),
            output: Some(STUB_OUTPUT),
        }],
        workspace: STUB_WORKSPACE,
        workspaces: vec![STUB_WORKSPACE],
        elsewhere: tessera_core::observed::Observed::Known(Vec::new()),
        workspace_names: vec!["Workspace 1".to_owned()],
        workspace_keys: Vec::new(),
        outputs: vec![OutputInfo {
            identity: None,
            physical_size: tessera_core::PhysicalSize::Unknown(
                tessera_core::PhysicalUnknown::Unsupported,
            ),
            output: STUB_OUTPUT,
            name: "HDMI-1".to_owned(),
            connector: Some("HDMI-1".to_owned()),
            frame: Some(rect(0, 0, 1920, 1080)),
            primary: true,
            connected: true,
        }],
    }
}

pub struct StubFactory {
    pub id: BackendSlug,
    pub probe: Probe,
}

impl StubFactory {
    pub fn available(id: BackendSlug, facets: OperationSet) -> Self {
        Self {
            id,
            probe: Probe::available(facets),
        }
    }

    pub fn unavailable(id: BackendSlug, reason: UnavailableReason) -> Self {
        Self {
            id,
            probe: Probe::unavailable(reason),
        }
    }
}

impl BackendFactory for StubFactory {
    fn id(&self) -> BackendSlug {
        self.id
    }

    fn probe(&self) -> Probe {
        self.probe.clone()
    }

    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(FacetDriver::new(probe.operations(), snapshot())))
    }

    fn open_inspection(&self) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(FacetDriver::new(
            self.probe.operations(),
            snapshot(),
        )))
    }
}

/// A session whose only window can be removed: the platform of the shared tombstone rule.
pub struct RemovableDriver {
    snapshot: Snapshot,
    removed: std::sync::atomic::AtomicBool,
}

impl RemovableDriver {
    pub fn new(snapshot: Snapshot) -> Self {
        Self {
            snapshot,
            removed: std::sync::atomic::AtomicBool::new(false),
        }
    }

    /// Removes every window from the next snapshot.
    pub fn remove(&self) {
        self.removed
            .store(true, std::sync::atomic::Ordering::Release);
    }
}

impl SessionDriver for RemovableDriver {
    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        let mut snapshot = self.snapshot.clone();
        if self.removed.load(std::sync::atomic::Ordering::Acquire) {
            snapshot.windows.clear();
            snapshot.active_window = None;
        }
        Ok(snapshot)
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        Ok(Vec::new())
    }

    fn tick_fresh(&self) -> Result<tessera_backend::BackendTick, BackendError> {
        self.tick()
    }

    fn session_operations(&self) -> OperationSet {
        OperationSet::empty()
    }

    fn screen_space(&self) -> tessera_backend::ScreenSpace {
        tessera_backend::ScreenSpace::Root
    }
}

/// The reference platform behind the output and tombstone inputs of a reference harness: one
/// output listed in either order with no rotation in its data, and one window the platform
/// removes during a resync (or, for a lying platform, keeps).
pub struct ReferenceInputs {
    tombstone: RemovableDriver,
    outputs: FacetDriver,
    panel: FacetDriver,
    removes: bool,
}

impl ReferenceInputs {
    /// `removes` is whether the platform really removes the tombstone window.
    pub fn new(removes: bool) -> Self {
        Self {
            tombstone: RemovableDriver::new(snapshot()),
            outputs: FacetDriver::new(
                OperationSet::from_slice(&[
                    BackendOperation::OutputEnumerate,
                    BackendOperation::OutputGeometryRead,
                ]),
                snapshot(),
            ),
            panel: FacetDriver::new(
                OperationSet::from_slice(&[
                    BackendOperation::OutputEnumerate,
                    BackendOperation::OutputGeometryRead,
                ]),
                Snapshot {
                    screen: panel_work_area(),
                    ..snapshot()
                },
            ),
            removes,
        }
    }

    /// The output under a 32-pixel top panel; `covered` reads it through a geometry that
    /// ignores the panel instead.
    pub fn reserved_edge(&self, covered: bool) -> super::conformance::ReservedEdge<'_> {
        super::conformance::ReservedEdge {
            geometry: if covered { &self.outputs } else { &self.panel },
            output: STUB_OUTPUT,
            native_work_area: panel_work_area(),
            native_source: tessera_backend::facets::WorkAreaSource::TesseraComputedFromReservations,
        }
    }

    pub fn output_transition(&self) -> super::conformance::OutputTransition<'_> {
        let outputs = snapshot().outputs;
        super::conformance::OutputTransition {
            before: outputs.clone(),
            after: outputs.iter().rev().cloned().collect(),
            geometry: &self.outputs,
            output: outputs[0].output,
            native_rotation: None,
        }
    }

    /// The reference platform reads the EDID of each monitor and keeps no other key.
    pub fn listed_monitors(
        &self,
        connected: &[NativeMonitor],
    ) -> Vec<(OutputInfo, tessera_backend::OutputHandle)> {
        let mut snapshot = snapshot();
        let output = snapshot.outputs.remove(0);
        snapshot.outputs = (1..)
            .zip(connected)
            .map(|(id, monitor)| OutputInfo {
                output: OutputId::new(id),
                connector: Some(monitor.port.to_owned()),
                identity: monitor
                    .edid
                    .as_deref()
                    .and_then(tessera_backend::parse_edid),
                ..output.clone()
            })
            .collect();
        listed_monitors(&RemovableDriver::new(snapshot))
    }

    pub fn tombstone_session(&self) -> super::conformance::TombstoneSession<'_> {
        super::conformance::TombstoneSession {
            session: &self.tombstone,
            window: STUB_WINDOW,
            remove: Box::new(move || {
                if self.removes {
                    self.tombstone.remove();
                }
            }),
        }
    }
}

#[test]
fn the_storage_key_follows_the_identity() {
    let mut output = snapshot().outputs.remove(0);
    let key = |output: &OutputInfo| {
        let handle = tessera_backend::OutputHandle::of(output);
        tessera_backend::output_storage_keys(&[(output, handle)])[0]
            .key
            .clone()
    };
    let without = key(&output);
    output.identity = tessera_backend::parse_edid(&super::monitors::edid("DEL", 0xa0b1, 7));
    assert_ne!(key(&output), without);
    let with = key(&output);
    output.connector = Some("another port".to_owned());
    assert_eq!(key(&output), with);
}
#[test]
fn elsewhere_never_includes_an_inventory_window() {
    let mut snap = snapshot();
    snap.set_elsewhere(Some(vec![STUB_WINDOW]));
    assert_eq!(snap.elsewhere.known(), Some(&vec![]));
}
