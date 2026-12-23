// SPDX-License-Identifier: GPL-3.0-or-later
//! A session driver that forwards every call to the driver it wraps, except
//! what a test overrides.

use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use tessera_backend::facets::{WindowFullscreen, WindowMetadata};
use tessera_backend::{
    BackendError, BackendEvent, BackendOperation, BackendTick, DecorationFacet, GeometryRequest,
    GlobalHotkeyRegister, InspectionFacet, OperationSet, OutputId, PickerFacet, ScreenSpace,
    SessionDriver, Snapshot, WindowFocusRequest, WindowId, WindowWorkspaceMove,
    WorkspaceActivation,
};

type SnapshotHook = Box<dyn Fn(&dyn SessionDriver) -> Result<Snapshot, BackendError> + Send + Sync>;
type EventsHook =
    Box<dyn Fn(&dyn SessionDriver) -> Result<Vec<BackendEvent>, BackendError> + Send + Sync>;
type TickHook = Box<dyn Fn(&dyn SessionDriver) -> Result<BackendTick, BackendError> + Send + Sync>;
type MetadataHook = Box<
    dyn Fn(&dyn SessionDriver, WindowId) -> Result<Option<WindowMetadata>, BackendError>
        + Send
        + Sync,
>;

/// How many times the session called each polling method of a driver.
///
/// Pattern: none; plain counters [`Decorated::counting`] fills.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct DriverCalls {
    pub events: usize,
    pub snapshot: usize,
    pub tick: usize,
}

impl DriverCalls {
    /// Inventory reads: every `snapshot()`, plus every `tick()`, which
    /// captures one inventory by contract.
    pub fn inventory_reads(self) -> usize {
        self.snapshot + self.tick
    }
}

/// Forwards every call to the wrapped driver, including the readiness
/// methods (`wake_fd`, `next_deadline`), and overrides only what a test sets.
///
/// Test decorator: a hook gets the wrapped driver and answers in its place.
/// A facet a test hands over replaces the wrapped driver's; every other facet
/// is the wrapped driver's own. `tick()` is the wrapped driver's own, unless
/// `snapshot` or `events` is overridden: then it reads through those
/// overrides, as the trait default does. [`without`](Self::without) hides one
/// workspace facet, and [`with_picker_when`](Self::with_picker_when) shows the
/// picker only once a flag is set.
pub struct Decorated {
    inner: Box<dyn SessionDriver>,
    snapshot: Option<SnapshotHook>,
    events: Option<EventsHook>,
    tick: Option<TickHook>,
    window_metadata: Option<MetadataHook>,
    geometry_request: Option<Arc<dyn GeometryRequest>>,
    decorations: Option<Arc<dyn DecorationFacet>>,
    picker: Option<Arc<dyn PickerFacet>>,
    picker_granted: Option<Arc<AtomicBool>>,
    inspection: Option<Arc<dyn InspectionFacet>>,
    window_focus_request: Option<Arc<dyn WindowFocusRequest>>,
    workspace_activation: Option<Arc<dyn WorkspaceActivation>>,
    fullscreen: Option<Arc<dyn WindowFullscreen>>,
    withheld: Option<BackendOperation>,
}

impl Decorated {
    pub fn new(inner: Box<dyn SessionDriver>) -> Self {
        Self {
            inner,
            snapshot: None,
            events: None,
            tick: None,
            window_metadata: None,
            geometry_request: None,
            decorations: None,
            picker: None,
            picker_granted: None,
            inspection: None,
            window_focus_request: None,
            workspace_activation: None,
            fullscreen: None,
            withheld: None,
        }
    }

    /// Counts the polling calls the session makes into `calls` and forwards
    /// each one. The calls that `tick()` makes inside the wrapped driver are
    /// not counted again.
    pub fn counting(inner: Box<dyn SessionDriver>, calls: Arc<Mutex<DriverCalls>>) -> Self {
        let count = |calls: &Arc<Mutex<DriverCalls>>, call: fn(&mut DriverCalls) -> &mut usize| {
            let calls = Arc::clone(calls);
            move || *call(&mut calls.lock().unwrap()) += 1
        };
        let on_snapshot = count(&calls, |calls| &mut calls.snapshot);
        let on_events = count(&calls, |calls| &mut calls.events);
        let on_tick = count(&calls, |calls| &mut calls.tick);
        Self::new(inner)
            .on_snapshot(move |inner| {
                on_snapshot();
                inner.snapshot()
            })
            .on_events(move |inner| {
                on_events();
                inner.events()
            })
            .on_tick(move |inner| {
                on_tick();
                inner.tick()
            })
    }

    pub fn on_snapshot(
        mut self,
        hook: impl Fn(&dyn SessionDriver) -> Result<Snapshot, BackendError> + Send + Sync + 'static,
    ) -> Self {
        self.snapshot = Some(Box::new(hook));
        self
    }

    pub fn on_events(
        mut self,
        hook: impl Fn(&dyn SessionDriver) -> Result<Vec<BackendEvent>, BackendError>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        self.events = Some(Box::new(hook));
        self
    }

    pub fn on_tick(
        mut self,
        hook: impl Fn(&dyn SessionDriver) -> Result<BackendTick, BackendError> + Send + Sync + 'static,
    ) -> Self {
        self.tick = Some(Box::new(hook));
        self
    }

    pub fn on_window_metadata(
        mut self,
        hook: impl Fn(&dyn SessionDriver, WindowId) -> Result<Option<WindowMetadata>, BackendError>
        + Send
        + Sync
        + 'static,
    ) -> Self {
        self.window_metadata = Some(Box::new(hook));
        self
    }

    pub fn with_geometry_request(mut self, facet: Arc<dyn GeometryRequest>) -> Self {
        self.geometry_request = Some(facet);
        self
    }

    pub fn with_decorations(mut self, facet: Arc<dyn DecorationFacet>) -> Self {
        self.decorations = Some(facet);
        self
    }

    pub fn with_picker(mut self, facet: Arc<dyn PickerFacet>) -> Self {
        self.picker = Some(facet);
        self
    }

    /// The picker facet appears once `granted` is set, as a permission arrives.
    pub fn with_picker_when(
        mut self,
        facet: Arc<dyn PickerFacet>,
        granted: Arc<AtomicBool>,
    ) -> Self {
        self.picker = Some(facet);
        self.picker_granted = Some(granted);
        self
    }

    pub fn with_window_focus_request(mut self, facet: Arc<dyn WindowFocusRequest>) -> Self {
        self.window_focus_request = Some(facet);
        self
    }

    pub fn with_window_fullscreen(mut self, facet: Arc<dyn WindowFullscreen>) -> Self {
        self.fullscreen = Some(facet);
        self
    }

    /// Hides the facet of `operation` (workspace activation, global hotkey
    /// registration or window-workspace move), as a backend without it does.
    pub fn without(mut self, operation: BackendOperation) -> Self {
        self.withheld = Some(operation);
        self
    }

    pub fn with_inspection(mut self, facet: Arc<dyn InspectionFacet>) -> Self {
        self.inspection = Some(facet);
        self
    }

    pub fn with_workspace_activation(mut self, facet: Arc<dyn WorkspaceActivation>) -> Self {
        self.workspace_activation = Some(facet);
        self
    }
}

impl SessionDriver for Decorated {
    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        match &self.snapshot {
            Some(hook) => hook(self.inner.as_ref()),
            None => self.inner.snapshot(),
        }
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        match &self.events {
            Some(hook) => hook(self.inner.as_ref()),
            None => self.inner.events(),
        }
    }

    fn tick(&self) -> Result<BackendTick, BackendError> {
        match &self.tick {
            Some(hook) => hook(self.inner.as_ref()),
            None if self.snapshot.is_some() || self.events.is_some() => {
                Ok(BackendTick::from_read(self.events()?, self.snapshot()))
            }
            None => self.inner.tick(),
        }
    }

    fn tick_fresh(&self) -> Result<BackendTick, BackendError> {
        self.tick()
    }

    fn window_metadata(
        &self,
        window: WindowId,
        own_pid: Option<u32>,
    ) -> Result<Option<WindowMetadata>, BackendError> {
        let metadata = match &self.window_metadata {
            Some(hook) => hook(self.inner.as_ref(), window)?,
            None => self.inner.window_metadata(window, own_pid)?,
        };
        Ok(metadata.map(|metadata| {
            metadata.with_own_process(own_pid, tessera_core::own_processes::proc_executable)
        }))
    }

    fn builtin_output(&self) -> Option<OutputId> {
        self.inner.builtin_output()
    }

    fn output_storage_key(&self, output: OutputId) -> Option<tessera_backend::OutputStorageKey> {
        self.inner.output_storage_key(output)
    }

    fn output_handle(&self, output: OutputId) -> Option<tessera_backend::OutputHandle> {
        self.inner.output_handle(output)
    }

    fn screen_space(&self) -> ScreenSpace {
        self.inner.screen_space()
    }

    fn held_windows(&self) -> HashSet<WindowId> {
        self.inner.held_windows()
    }

    fn lists_every_window(&self) -> bool {
        self.inner.lists_every_window()
    }

    fn native_drag_tiling(&self) -> bool {
        self.inner.native_drag_tiling()
    }

    #[cfg(unix)]
    fn wake_fd(&self) -> Option<std::os::fd::BorrowedFd<'_>> {
        self.inner.wake_fd()
    }

    fn next_deadline(&self) -> Option<Instant> {
        self.inner.next_deadline()
    }

    fn session_operations(&self) -> OperationSet {
        self.inner.session_operations()
    }

    fn geometry_request(&self) -> Option<&dyn GeometryRequest> {
        self.geometry_request
            .as_deref()
            .or_else(|| self.inner.geometry_request())
    }

    fn decorations(&self) -> Option<&dyn DecorationFacet> {
        self.decorations
            .as_deref()
            .or_else(|| self.inner.decorations())
    }

    fn picker(&self) -> Option<&dyn PickerFacet> {
        if let Some(granted) = &self.picker_granted
            && !granted.load(Ordering::SeqCst)
        {
            return None;
        }
        self.picker.as_deref().or_else(|| self.inner.picker())
    }

    fn window_focus_request(&self) -> Option<&dyn WindowFocusRequest> {
        self.window_focus_request
            .as_deref()
            .or_else(|| self.inner.window_focus_request())
    }

    fn window_fullscreen(&self) -> Option<&dyn WindowFullscreen> {
        self.fullscreen
            .as_deref()
            .or_else(|| self.inner.window_fullscreen())
    }

    fn hotkey_register(&self) -> Option<&dyn GlobalHotkeyRegister> {
        (self.withheld != Some(BackendOperation::GlobalHotkeyRegister))
            .then(|| self.inner.hotkey_register())
            .flatten()
    }

    fn window_workspace_move(&self) -> Option<&dyn WindowWorkspaceMove> {
        (self.withheld != Some(BackendOperation::WindowWorkspaceMove))
            .then(|| self.inner.window_workspace_move())
            .flatten()
    }

    fn inspection(&self) -> Option<&dyn InspectionFacet> {
        self.inspection
            .as_deref()
            .or_else(|| self.inner.inspection())
    }

    fn workspace_activation(&self) -> Option<&dyn WorkspaceActivation> {
        if self.withheld == Some(BackendOperation::WorkspaceActivate) {
            return None;
        }
        self.workspace_activation
            .as_deref()
            .or_else(|| self.inner.workspace_activation())
    }

    fn wrapped(&self) -> Option<&dyn SessionDriver> {
        Some(self.inner.as_ref())
    }
}

/// Forwards parts of [`SessionDriver`] to the driver in field `$inner`, for a
/// decorator that overrides only what it changes: name what to forward.
///
/// * `snapshot`, `window_metadata`, `session_operations`: that one method;
/// * `tick`: the wrapped driver's own `tick()` and `tick_fresh()`; leave it out when the wrapper
///   overrides `snapshot`, so the trait default reads through that override;
/// * `observation`: `events`, `builtin_output`, `output_storage_key`, `output_handle`,
///   `screen_space`, `held_windows`, `native_drag_tiling`, `wake_fd` and `next_deadline`.
///
/// `wrapped` stays with the caller: a decorator may refuse to hand out the
/// wrapped driver's facets.
#[macro_export]
macro_rules! forward_session {
    ($inner:ident; $($part:ident),+ $(,)?) => {
        $( $crate::forward_session!(@part $inner $part); )+
    };
    (@part $inner:ident snapshot) => {
        fn snapshot(&self) -> Result<tessera_backend::Snapshot, tessera_backend::BackendError> {
            self.$inner.snapshot()
        }
    };
    (@part $inner:ident window_metadata) => {
        fn window_metadata(
            &self,
            window: tessera_backend::WindowId,
            own_pid: Option<u32>,
        ) -> Result<Option<tessera_backend::facets::WindowMetadata>, tessera_backend::BackendError>
        {
            self.$inner.window_metadata(window, own_pid)
        }
    };
    (@part $inner:ident session_operations) => {
        fn session_operations(&self) -> tessera_backend::OperationSet {
            self.$inner.session_operations()
        }
    };
    (@part $inner:ident tick) => {
        fn tick(&self) -> Result<tessera_backend::BackendTick, tessera_backend::BackendError> {
            self.$inner.tick()
        }

        fn tick_fresh(
            &self,
        ) -> Result<tessera_backend::BackendTick, tessera_backend::BackendError> {
            self.$inner.tick_fresh()
        }
    };
    (@part $inner:ident observation) => {
        fn events(
            &self,
        ) -> Result<Vec<tessera_backend::BackendEvent>, tessera_backend::BackendError> {
            self.$inner.events()
        }

        fn builtin_output(&self) -> Option<tessera_backend::OutputId> {
            self.$inner.builtin_output()
        }

        fn output_storage_key(
            &self,
            output: tessera_backend::OutputId,
        ) -> Option<tessera_backend::OutputStorageKey> {
            self.$inner.output_storage_key(output)
        }

        fn output_handle(
            &self,
            output: tessera_backend::OutputId,
        ) -> Option<tessera_backend::OutputHandle> {
            self.$inner.output_handle(output)
        }

        fn screen_space(&self) -> tessera_backend::ScreenSpace {
            self.$inner.screen_space()
        }

        fn held_windows(&self) -> std::collections::HashSet<tessera_backend::WindowId> {
            self.$inner.held_windows()
        }

        fn lists_every_window(&self) -> bool {
            self.$inner.lists_every_window()
        }

        fn native_drag_tiling(&self) -> bool {
            self.$inner.native_drag_tiling()
        }

        #[cfg(unix)]
        fn wake_fd(&self) -> Option<std::os::fd::BorrowedFd<'_>> {
            self.$inner.wake_fd()
        }

        fn next_deadline(&self) -> Option<std::time::Instant> {
            self.$inner.next_deadline()
        }
    };
}
