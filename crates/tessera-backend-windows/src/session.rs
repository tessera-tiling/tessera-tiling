// SPDX-License-Identifier: GPL-3.0-or-later
//! Session driver and capability facets implementation for Windows User32/DWM.

mod desktops;
mod events;
mod focus;
pub(crate) mod fullscreen;
pub(crate) mod geometry;
mod hotkeys;
mod inspection;
mod outputs;
mod pick;
mod placement;
mod pointer;
mod snapshot;
mod wake;
mod window_state;
pub(crate) use wake::WindowsWake;
#[cfg_attr(windows, allow(unsafe_code))]
pub(crate) mod version_resource;

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

#[cfg(windows)]
use tessera_backend::WakeDescriptor;
use tessera_backend::capabilities::{BackendOperation, OperationSet};
use tessera_backend::facets::{
    ApplicationName, GeometryRequest, GlobalHotkeyRegister, GlobalHotkeyUnregister,
    OutputEnumeration, OutputGeometry, ScreenSpace, ShortcutAction, Snapshot, WindowFocusRead,
    WindowFocusRequest, WindowFullscreen, WindowMaximize, WindowMetadata, WindowMinimize,
    WorkspaceActivation, WorkspaceEnumeration,
};
use tessera_backend::inspection::InspectionFacet;
use tessera_backend::operation::{Clock, OperationResult};
use tessera_backend::pipeline::EventPipeline;
use tessera_backend::{
    BackendError, BackendEvent, BackendTick, Facet, PickDeadline, PickerFacet, PointerPosition,
    SessionDriver, SnapshotCache,
};
use tessera_core::WorkspaceId;
use tessera_core::layout::WindowId;
use tessera_core::workspace::WorkspaceRegistry;

use crate::client::Win32Client;
use crate::error::Win32CallError;
use crate::types::{DesktopGuid, Hwnd, MonitorInfoRecord};

/// The facets a Windows session hands out. The declared operations derive from this list, so a
/// declaration cannot claim a facet the session lacks.
const WINDOWS_FACETS: [Facet; 14] = [
    Facet::GeometryRequest,
    Facet::WindowMinimize,
    Facet::WindowMaximize,
    // Real OS fullscreen: the borderless monitor-covering mode the facet places.
    Facet::WindowFullscreen,
    Facet::WindowFocusRead,
    Facet::WindowFocusRequest,
    Facet::OutputEnumeration,
    Facet::OutputGeometry,
    Facet::HotkeyRegister,
    Facet::HotkeyUnregister,
    Facet::Inspection,
    Facet::PointerPosition,
    Facet::WindowSizeLimits,
    // Present only while the client can pick.
    Facet::Picker,
];

/// What a session over a client declares: the operations of the facets it hands out and of its
/// event stream (display changes arrive as `OutputsChanged`).
#[must_use]
pub fn declared_operations(client_picks: bool) -> OperationSet {
    let facets: Vec<Facet> = WINDOWS_FACETS
        .into_iter()
        .filter(|facet| client_picks || !matches!(facet, Facet::Picker))
        .collect();
    OperationSet::serving(&facets).with(BackendOperation::OutputObserve)
}

/// Session driver for Windows 10/11 using User32, DWM, and IVirtualDesktopManager.
pub struct WindowsUser32Session<C: Win32Client> {
    pub(crate) client: Arc<C>,
    pub(crate) clock: Arc<dyn Clock>,
    /// The desktop GUIDs windows named, with the workspace ids the core gave them.
    desktops: RefCell<WorkspaceRegistry<DesktopGuid>>,
    /// The desktops that have a window, and the one the user is on.
    live_desktops: RefCell<BTreeMap<WorkspaceId, DesktopGuid>>,
    /// Workspace of the virtual desktop the user is on, as the last snapshot that could tell.
    active_workspace: Cell<WorkspaceId>,
    /// Window metadata cache.
    metadata_cache: RefCell<HashMap<WindowId, WindowMetadata>>,
    /// Ordering, backlog, loss and epoch of the events the session reports.
    pipeline: EventPipeline,
    /// Hotkey ids Tessera registered, with the action each triggers.
    hotkeys: RefCell<Vec<(i32, ShortcutAction)>>,
    /// Cached monitor records, invalidated on `WinEvent::DisplayChanged` or `WinEvent::Lost`.
    monitors_cache: RefCell<Option<Vec<MonitorInfoRecord>>>,
    /// Windows the user's pointer holds in a move or resize loop (`DragStarted` to `DragEnded`).
    held: RefCell<tessera_backend::HeldDrags>,
    /// Saved styles of windows Tessera placed in the real fullscreen mode.
    pub(crate) fullscreen_styles: RefCell<fullscreen::FullscreenStyles>,
    /// When the running pick by click gives up; `None` while none runs.
    pick: Cell<Option<PickDeadline>>,
    /// The wake signal the hook thread sets when it queues events; `None` when the event
    /// cannot be created, which keeps the fixed poll. The loop sleeps on a duplicate.
    /// Only the Windows `wake_fd` override reads it; elsewhere the waker closure owns its copy.
    #[cfg_attr(not(windows), allow(dead_code))]
    wake: Option<Arc<WindowsWake>>,
    /// The last validated snapshot, reused for ticks whose events change no inventory.
    snapshot_cache: SnapshotCache,
}

impl<C: Win32Client + 'static> WindowsUser32Session<C> {
    #[must_use]
    pub fn new(client: Arc<C>, clock: Arc<dyn Clock>) -> Self {
        // Without the event the session keeps the fixed poll; the loop then never sleeps.
        let wake = WindowsWake::new().ok().map(Arc::new);
        // The hook thread signals the event whenever it queues, so a readiness-driven loop
        // wakes for the drain instead of polling.
        client.set_waker({
            let wake = wake.clone();
            move || {
                if let Some(wake) = wake.as_ref() {
                    wake.signal();
                }
            }
        });
        Self {
            client,
            clock,
            desktops: RefCell::new(WorkspaceRegistry::starting_at(WorkspaceId::FIRST)),
            live_desktops: RefCell::default(),
            active_workspace: Cell::new(WorkspaceId::FIRST),
            metadata_cache: RefCell::new(HashMap::new()),
            pipeline: EventPipeline::new(),
            hotkeys: RefCell::new(Vec::new()),
            monitors_cache: RefCell::new(None),
            pick: Cell::new(None),
            held: RefCell::default(),
            fullscreen_styles: RefCell::new(fullscreen::FullscreenStyles::new()),
            wake,
            snapshot_cache: SnapshotCache::default(),
        }
    }

    /// Runs a call that blocks until the window answers (`SetWindowPos`, `ShowWindow`), unless the
    /// window stopped answering: it runs on the UI thread, which would freeze with the window.
    fn unless_hung(
        &self,
        hwnd: Hwnd,
        call: impl FnOnce() -> Result<(), Win32CallError>,
    ) -> Result<(), Win32CallError> {
        if self.client.is_hung(hwnd) {
            return Err(Win32CallError::Unresponsive(hwnd));
        }
        call()
    }

    /// Translates `Win32CallError` into a `BackendError` or denial outcome.
    pub(crate) fn map_call_error<T>(
        &self,
        err: Win32CallError,
    ) -> Result<OperationResult<T>, BackendError> {
        match err {
            Win32CallError::AccessDenied => {
                tessera_backend::trace::log_handshake_refused(
                    crate::adapter::WINDOWS_SLUG,
                    &"operation refused: the target window outranks Tessera (UIPI)",
                );
                Ok(OperationResult::permission_required())
            }
            Win32CallError::Unresponsive(_) => Ok(OperationResult::refused()),
            err @ (Win32CallError::WindowGone(_) | Win32CallError::ApiError { .. }) => {
                Err(err.backend_error(BackendOperation::WindowObserve))
            }
        }
    }
}

impl<C: Win32Client + 'static> SessionDriver for WindowsUser32Session<C> {
    fn application_name_provider(&self) -> Option<&dyn ApplicationName> {
        Some(self)
    }

    /// The device name (`\\.\DISPLAY1`): the output's name now shows the display's own
    /// name, and saved choices stay keyed by the device.
    fn output_storage_key(
        &self,
        output: tessera_backend::facets::OutputId,
    ) -> Option<tessera_backend::OutputStorageKey> {
        let layout = self.desktop_layout().ok()?;
        let placed = layout.placed().iter().find(|p| p.output == output)?;
        Some(tessera_backend::OutputStorageKey {
            key: placed.monitor.name.clone(),
            legacy: Vec::new(),
            retired: Vec::new(),
        })
    }

    /// The device name (`\\.\DISPLAY1`), which every earlier build wrote as the key.
    fn output_handle(
        &self,
        output: tessera_backend::facets::OutputId,
    ) -> Option<tessera_backend::OutputHandle> {
        let layout = self.desktop_layout().ok()?;
        let placed = layout.placed().iter().find(|p| p.output == output)?;
        Some(tessera_backend::OutputHandle {
            handle: placed.monitor.name.clone(),
            retired_keys: Vec::new(),
            shared_keys: Vec::new(),
        })
    }

    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        self.read_snapshot()
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        self.read_events()
    }

    /// One polling transaction with the last validated snapshot reused when the drained
    /// events change no inventory (a hotkey, a pointer move): the full `EnumWindows` walk
    /// then runs only for structural change or an empty queue, which re-reads the ground
    /// truth in case a hook event was missed. Mutation confirmation never reads this: it
    /// re-reads round-trip through `RereadMutation`.
    fn tick(&self) -> Result<BackendTick, BackendError> {
        self.snapshot_cache
            .tick_with(|| self.read_events(), || self.read_snapshot())
    }

    /// A deadline-due order is judged against what the system holds now: the cache is
    /// dropped and the inventory re-read like any tick.
    fn tick_fresh(&self) -> Result<BackendTick, BackendError> {
        self.snapshot_cache.clear();
        self.tick()
    }

    /// The auto-reset event the hook thread signals when it queues: the loop sleeps on a
    /// duplicate instead of polling every 16 ms. `None` keeps the fixed poll when the event
    /// could not be created.
    #[cfg(windows)]
    fn wake_fd(&self) -> Option<WakeDescriptor<'_>> {
        self.wake
            .as_ref()
            .map(|wake| WakeDescriptor::borrow(wake.as_ref()))
    }
    fn restore_workspace_ids(
        &self,
        known: &BTreeMap<String, WorkspaceId>,
        next: WorkspaceId,
    ) -> bool {
        self.restore_desktops(known, next);
        true
    }

    fn held_windows(&self) -> HashSet<WindowId> {
        self.held.borrow().windows()
    }

    fn screen_space(&self) -> ScreenSpace {
        ScreenSpace::Root
    }

    fn session_operations(&self) -> OperationSet {
        OperationSet::serving(&[]).with(BackendOperation::OutputObserve)
    }

    /// The facts User32 and DWM read; the session reads no modal, fixed-size or off-Space state.
    fn observable_facts(&self) -> tessera_backend::WindowFactSet {
        use tessera_backend::WindowFact;
        tessera_backend::WindowFactSet::from_slice(&[
            WindowFact::Iconic,
            WindowFact::Fullscreen,
            WindowFact::Maximized,
            WindowFact::Sticky,
        ])
    }

    fn window_metadata(
        &self,
        window: WindowId,
        own_pid: Option<u32>,
    ) -> Result<Option<WindowMetadata>, BackendError> {
        Ok(self
            .metadata_cache
            .borrow()
            .get(&window)
            .cloned()
            .map(|metadata| metadata.with_own_process(own_pid, executable_of)))
    }

    fn geometry_request(&self) -> Option<&dyn GeometryRequest> {
        Some(self)
    }

    fn window_focus_read(&self) -> Option<&dyn WindowFocusRead> {
        Some(self)
    }

    fn window_focus_request(&self) -> Option<&dyn WindowFocusRequest> {
        Some(self)
    }

    fn window_minimize(&self) -> Option<&dyn WindowMinimize> {
        Some(self)
    }

    fn window_maximize(&self) -> Option<&dyn WindowMaximize> {
        Some(self)
    }

    fn window_fullscreen(&self) -> Option<&dyn WindowFullscreen> {
        Some(self)
    }

    fn workspace_enumeration(&self) -> Option<&dyn WorkspaceEnumeration> {
        None
    }

    fn workspace_activation(&self) -> Option<&dyn WorkspaceActivation> {
        None
    }

    fn output_enumeration(&self) -> Option<&dyn OutputEnumeration> {
        Some(self)
    }

    fn output_geometry(&self) -> Option<&dyn OutputGeometry> {
        Some(self)
    }

    fn pointer_position(&self) -> Option<&dyn PointerPosition> {
        Some(self)
    }

    fn window_size_limits(&self) -> Option<&dyn tessera_backend::WindowSizeLimitsRead> {
        Some(self)
    }

    fn hotkey_register(&self) -> Option<&dyn GlobalHotkeyRegister> {
        Some(self)
    }

    fn hotkey_unregister(&self) -> Option<&dyn GlobalHotkeyUnregister> {
        Some(self)
    }

    fn inspection(&self) -> Option<&dyn InspectionFacet> {
        Some(self)
    }

    /// Present only while the client can pick; otherwise the pick is reported as unsupported.
    fn picker(&self) -> Option<&dyn PickerFacet> {
        self.client.supports_pick().then_some(self)
    }
}
impl<C: Win32Client> ApplicationName for WindowsUser32Session<C> {
    fn application_name(&self, pid: Option<u32>, _app_id: &str) -> Option<String> {
        let pid = pid?;
        #[cfg(windows)]
        {
            crate::system::executable_display_name(pid)
        }
        #[cfg(not(windows))]
        {
            let _ = pid;
            None
        }
    }

    fn executable_name(&self, pid: u32) -> Option<String> {
        #[cfg(windows)]
        {
            let path = crate::system::executable_path(pid)?;
            tessera_backend::facets::executable_name(&path)
        }
        #[cfg(not(windows))]
        {
            let _ = pid;
            None
        }
    }
}

/// The executable of `pid`, for telling Tessera's own windows from other applications'.
fn executable_of(pid: u32) -> Option<std::path::PathBuf> {
    #[cfg(windows)]
    {
        crate::system::executable_path(pid).map(std::path::PathBuf::from)
    }
    #[cfg(not(windows))]
    {
        let _ = pid;
        None
    }
}
