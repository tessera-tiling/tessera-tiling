// SPDX-License-Identifier: GPL-3.0-or-later
//! An in-memory compositor behind the bridge: the conformance population on two outputs, with no
//! workspaces it reports, and one managed window whose frame and focus the client changes and
//! reads back. State-based and hand-written; it
//! lives here rather than in `tessera-backend-test-support`, which depends on this crate.

use std::collections::HashSet;
#[cfg(unix)]
use std::os::fd::BorrowedFd;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;
use tessera_backend::IpcFault;

use tessera_backend::Unanswered;
use tessera_backend::facets::{
    ConflictDetection, FrameExtents, HotkeyRegisterOutcome, HotkeyUnregisterOutcome, KeyBinding,
    OutputId, OutputInfo, Snapshot, WindowInfo, WindowMetadata,
};
use tessera_backend::operation::{
    Clock, DiagnosticCode, OperationId, OperationResult, SystemClock,
};
use tessera_backend::registry::{BackendError, BackendEvent, BackendTick};
use tessera_backend::{
    BackendOperation, EnvironmentDebugInfo, InspectionRequest, UnsupportedReason, WindowDebugInfo,
};
use tessera_backend_bridge::{
    BridgeCommand, BridgeMutationTransport, BridgeSessionCore, BridgeSignal,
    CompositorBridgeClient, CompositorPlatform, Observation, OperationReply, Page, WireRect,
};
use tessera_backend_test_support::contract::conformance::{Fault, Population, Role};
use tessera_backend_test_support::contract::fakes::{fault_events, populated};
use tessera_backend_test_support::contract::{NativeFacts, rect};
use tessera_core::geometry::{Point, RationalScale, Rect, Rotation};
use tessera_core::layout::WindowId;
use tessera_core::{SessionEpoch, WindowMembership, WindowRuleSet, WorkspaceId};

/// What the compositor announces: the tiling minimum and the focus request.
pub const SERVED: [BackendOperation; 10] = [
    BackendOperation::WindowEnumerate,
    BackendOperation::WindowObserve,
    BackendOperation::WindowGeometryRead,
    BackendOperation::WindowMove,
    BackendOperation::WindowResize,
    BackendOperation::WindowFocusRead,
    BackendOperation::WindowFocusRequest,
    BackendOperation::OutputEnumerate,
    BackendOperation::OutputGeometryRead,
    BackendOperation::OutputObserve,
];

/// The one window the compositor manages.
pub const MANAGED: WindowId = WindowId::new(7);
const WORKSPACE: WorkspaceId = WorkspaceId::new(1);
const EPOCH: u64 = 1;

/// The conformance population the compositor lists besides the managed window, its outputs and
/// its screen. The compositor reports no workspaces, so the roles that need them are left out.
fn population() -> (Snapshot, Population) {
    let (mut snapshot, mut population) = populated();
    population
        .windows
        .retain(|(role, _)| !role.needs_workspaces());
    population.workspaces.clear();
    snapshot.windows.retain(|info| {
        population
            .windows
            .iter()
            .any(|(_, window)| *window == info.window)
    });
    for info in &mut snapshot.windows {
        info.membership = WindowMembership::One(WORKSPACE);
    }
    (snapshot, population)
}

fn output() -> OutputId {
    population().1.outputs[0]
}

/// The output less the 32-pixel top bar the compositor reserves.
pub fn work_area() -> Rect {
    rect(0, 32, 1920, 1048)
}

/// The compositor's state, shared by the platform and the client it builds.
#[derive(Debug)]
struct World {
    frame: Rect,
    focused: Option<WindowId>,
    restored: bool,
    /// Whether the managed window is gone from the compositor.
    removed: bool,
    events: Vec<BackendEvent>,
    outputs: Vec<OutputInfo>,
}

type Shared = Arc<Mutex<World>>;

fn lock(world: &Shared) -> MutexGuard<'_, World> {
    world.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The compositor half of the shared driver.
pub struct FakeCompositor {
    world: Shared,
    clock: SystemClock,
}

impl FakeCompositor {
    pub fn new() -> Self {
        Self {
            world: Arc::new(Mutex::new(World {
                frame: rect(0, 0, 800, 600),
                focused: None,
                restored: false,
                removed: false,
                events: Vec::new(),
                outputs: population().0.outputs,
            })),
            clock: SystemClock,
        }
    }

    /// The compositor with these outputs in place of the ones of the population.
    pub fn with_outputs(outputs: Vec<OutputInfo>) -> Self {
        let compositor = Self::new();
        lock(&compositor.world).outputs = outputs;
        compositor
    }

    /// A handle that removes the managed window from the compositor, as a client closing it does.
    pub fn remover(&self) -> impl Fn() + 'static {
        let world = Arc::clone(&self.world);
        move || lock(&world).removed = true
    }

    /// A handle that performs a fault on the population, which the next drain reports.
    pub fn injector(&self) -> impl Fn(Fault) + 'static {
        let world = Arc::clone(&self.world);
        move |fault| {
            let (snapshot, population) = population();
            lock(&world)
                .events
                .extend(fault_events(fault, &snapshot, &population));
        }
    }

    /// The windows the compositor lists for each role of the conformance population.
    pub fn population() -> Population {
        population().1
    }

    /// What the compositor holds right now, read from its own state. It serves no pointer, size
    /// limits or workspace list.
    pub fn native(&self) -> NativeFacts {
        let world = lock(&self.world);
        NativeFacts {
            frame: (!world.removed).then_some(world.frame),
            focused: Some(world.focused),
            pointer: None,
            size_limits: None,
            output_frames: Some(
                population()
                    .0
                    .outputs
                    .iter()
                    .filter_map(|output| output.frame)
                    .collect(),
            ),
            workspaces: None,
            active_workspace: None,
        }
    }
}

/// The client the driver's core locks for every exchange.
pub struct FakeClient {
    world: Shared,
}

impl CompositorBridgeClient for FakeClient {
    type PagePayload = Snapshot;
    type Error = IpcFault;

    fn epoch(&self) -> u64 {
        EPOCH
    }

    fn drain_events(&mut self) -> Result<Vec<BackendEvent>, BackendError> {
        Ok(std::mem::take(&mut lock(&self.world).events))
    }

    fn link_up(&self) -> bool {
        true
    }

    fn fetch_snapshot_page(
        &mut self,
        epoch: u64,
        page_index: usize,
    ) -> Result<Page<Snapshot>, IpcFault> {
        if epoch != EPOCH {
            return Err(IpcFault::StaleEpoch {
                command_epoch: epoch,
                active_epoch: EPOCH,
            });
        }
        let world = lock(&self.world);
        let window = WindowInfo {
            window: MANAGED,
            frame: world.frame,
            client: world.frame,
            extents: Some(FrameExtents::default()),
            state: tessera_backend_test_support::ordinary(),
            membership: WindowMembership::One(WORKSPACE),
            output: Some(output()),
        };
        let (mut populated, roles) = population();
        if let Some(target) = roles.window(Role::Minimized)
            && world.restored
            && let Some(info) = populated
                .windows
                .iter_mut()
                .find(|info| info.window == target)
        {
            info.state.iconic = tessera_core::observed::Observed::Known(false);
        }
        let mut windows = if world.removed {
            Vec::new()
        } else {
            vec![window]
        };
        windows.extend(populated.windows);
        Ok(Page {
            epoch,
            page_index,
            total_pages: 1,
            window_count: windows.len(),
            payload: Snapshot {
                screen: populated.screen,
                active_window: world.focused,
                windows,
                workspace: WORKSPACE,
                workspaces: vec![WORKSPACE],
                elsewhere: tessera_core::observed::Observed::Known(Vec::new()),
                workspace_names: vec![String::new()],
                workspace_keys: Vec::new(),
                outputs: world.outputs.clone(),
            },
        })
    }

    fn assemble_snapshot(
        &self,
        _epoch: SessionEpoch,
        pages: Vec<Snapshot>,
    ) -> Result<Snapshot, IpcFault> {
        pages.into_iter().next().ok_or(IpcFault::ResnapshotRequired)
    }

    fn inspect_windows(
        &self,
        _: InspectionRequest,
        _: &WindowRuleSet,
    ) -> Result<Vec<WindowDebugInfo>, BackendError> {
        Ok(Vec::new())
    }

    fn inspect_environment(&self) -> Result<EnvironmentDebugInfo, BackendError> {
        Err(BackendError::malformed(
            "environment",
            "the in-memory compositor has none".to_owned(),
        ))
    }
}

impl BridgeMutationTransport for FakeClient {
    fn send_command(
        &mut self,
        _epoch: u64,
        _operation_id: OperationId,
        command: BridgeCommand,
    ) -> Result<Result<OperationReply, Unanswered>, IpcFault> {
        let reply = match command {
            BridgeCommand::SetGeometry { window, target } if window == MANAGED => {
                let mut world = lock(&self.world);
                world.frame = target;
                world.events.push(BackendEvent::WindowFrameChanged {
                    window,
                    frame: target,
                });
                OperationReply::Applied {
                    operation_id: 0,
                    observed_frame: Some(WireRect::from_rect(world.frame)),
                    signal_monotonic_us: None,
                }
            }
            BridgeCommand::Focus { window }
                if window == MANAGED
                    || FakeCompositor::population().window(Role::Minimized) == Some(window) =>
            {
                let mut world = lock(&self.world);
                let unchanged = world.focused == Some(window);
                world.focused = Some(window);
                world.restored |= window != MANAGED;
                if !unchanged {
                    world
                        .events
                        .push(BackendEvent::ActiveWindowChanged(Some(window)));
                }
                OperationReply::AppliedState {
                    operation_id: 0,
                    observed: Observation::Focus {
                        window_id: world.focused.map(WindowId::raw),
                    },
                    unchanged,
                }
            }
            // A request naming a window the compositor does not manage.
            BridgeCommand::SetGeometry { .. } | BridgeCommand::Focus { .. } => {
                OperationReply::Denied {
                    operation_id: 0,
                    reason: "window-not-found".to_owned(),
                }
            }
            _ => return Ok(Err(Unanswered::Unavailable)),
        };
        Ok(Ok(reply))
    }

    fn next_signal(&mut self, _until: Instant) -> Option<BridgeSignal> {
        None
    }

    fn denial_code(&self, _reason: &str) -> DiagnosticCode {
        DiagnosticCode::WindowNotFound
    }

    fn clock(&self) -> Arc<dyn Clock> {
        Arc::new(SystemClock)
    }

    fn previous_frame(&self, window: WindowId) -> Option<Rect> {
        (window == MANAGED).then(|| lock(&self.world).frame)
    }

    fn record_frame(&mut self, _window: WindowId, _frame: Rect) {}
}

/// What the platform answers for an operation the compositor never announced.
fn unannounced<T>(operation: BackendOperation) -> Result<T, BackendError> {
    Err(tessera_backend::unsupported_operation(
        operation,
        UnsupportedReason::NotImplemented,
    ))
}

impl CompositorPlatform for FakeCompositor {
    type Client = FakeClient;

    fn bridge_client(&self) -> FakeClient {
        FakeClient {
            world: Arc::clone(&self.world),
        }
    }

    fn declares(&self, operation: BackendOperation) -> bool {
        SERVED.contains(&operation)
    }

    fn clock(&self) -> &dyn Clock {
        &self.clock
    }

    fn work_area_source(&self) -> tessera_backend::facets::WorkAreaSource {
        tessera_backend::facets::WorkAreaSource::PlatformEnforcedReservation
    }

    fn held_windows(&self) -> HashSet<WindowId> {
        HashSet::new()
    }

    #[cfg(unix)]
    fn wake_fd(&self) -> Option<BorrowedFd<'_>> {
        None
    }

    fn tick(&self, core: &BridgeSessionCore<FakeClient>) -> Result<BackendTick, BackendError> {
        core.tick()
    }

    fn window_metadata(&self, window: WindowId) -> Option<WindowMetadata> {
        (window == MANAGED).then(|| WindowMetadata {
            title: "Window 7".to_owned(),
            ..WindowMetadata::default()
        })
    }

    fn outputs(&self, _: &BridgeSessionCore<FakeClient>) -> Result<Vec<OutputInfo>, BackendError> {
        Ok(lock(&self.world).outputs.clone())
    }

    // The top bar is on the first output only.
    fn work_area(&self, output: OutputId) -> Result<Rect, BackendError> {
        if output == self::output() {
            return Ok(work_area());
        }
        population()
            .0
            .outputs
            .into_iter()
            .find(|listed| listed.output == output)
            .and_then(|listed| listed.frame)
            .ok_or_else(|| tessera_backend::unknown_output(output))
    }

    fn scale(&self, output: OutputId) -> Result<RationalScale, BackendError> {
        self.work_area(output).map(|_| RationalScale::ONE)
    }

    fn rotation(&self, output: OutputId) -> Result<Rotation, BackendError> {
        self.work_area(output).map(|_| Rotation::Normal)
    }

    fn pointer(&self) -> Result<Point, BackendError> {
        unannounced(BackendOperation::PointerRead)
    }

    fn workspaces(&self) -> Result<Vec<WorkspaceId>, BackendError> {
        unannounced(BackendOperation::WorkspaceEnumerate)
    }

    fn active_workspace(&self) -> Result<WorkspaceId, BackendError> {
        unannounced(BackendOperation::WorkspaceEnumerate)
    }

    fn conflict_detection(&self) -> ConflictDetection {
        ConflictDetection::None
    }

    fn register_hotkeys(
        &self,
        _: &BridgeSessionCore<FakeClient>,
        _: &[KeyBinding],
    ) -> Result<OperationResult<HotkeyRegisterOutcome>, BackendError> {
        unannounced(BackendOperation::GlobalHotkeyRegister)
    }

    fn unregister_hotkeys(
        &self,
        _: &BridgeSessionCore<FakeClient>,
    ) -> Result<OperationResult<HotkeyUnregisterOutcome>, BackendError> {
        unannounced(BackendOperation::GlobalHotkeyUnregister)
    }
}
