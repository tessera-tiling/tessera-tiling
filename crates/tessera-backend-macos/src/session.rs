// SPDX-License-Identifier: GPL-3.0-or-later
//! macOS Accessibility session driver and facet implementations.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::Instant;

use tessera_backend::BackendTick;
use tessera_backend::DragStep;
use tessera_backend::DragTracker;
use tessera_backend::ObservationFailure;
use tessera_backend::ObservationStage;
use tessera_backend::PickerFacet;
use tessera_backend::PointerPosition;
use tessera_backend::TrustWatch;
use tessera_backend::WarpOutcome;
use tessera_backend::WindowType;
use tessera_backend::capabilities::{BackendOperation, OperationSet};
use tessera_backend::confirm::{FrameRequestLedger, Signal, settle_pending};
use tessera_backend::facets::{
    ApplicationName, FocusOutcome, GeometryOutcome, GeometryRequest, OutputEnumeration,
    OutputGeometry, OutputId, OutputInfo, ScreenSpace, Snapshot, WindowFocusRead,
    WindowFocusRequest, WindowFullscreen, WindowInfo, WindowMetadata, WindowMinimize,
    WindowStateOutcome, WindowSticky, WindowWorkspaceMove, WorkspaceActivation,
    WorkspaceEnumeration,
};
use tessera_backend::facets::{
    BindingOwner, ConflictDetection, GlobalHotkeyRegister, GlobalHotkeyUnregister,
    HotkeyRegisterOutcome, HotkeyUnregisterOutcome, KeyBinding, ShortcutAction,
};
use tessera_backend::inspection::{
    AppDebugInfo, EnvironmentDebugInfo, InspectionFacet, MonitorDebugInfo, WindowDebugInfo,
};
use tessera_backend::inventory_events;
use tessera_backend::operation::{
    Clock, DiagnosticCode, OperationId, OperationResult, SystemClock,
};
use tessera_backend::pipeline::EventPipeline;
use tessera_backend::registry::{BackendError, BackendEvent, DropTarget, SessionDriver};
use tessera_backend::timing::{BackendTimings, FRAME_SETTLE_TIMEOUT, PICK_TIMEOUT};
use tessera_backend::{InspectionRequest, InspectionScope, TitleVisibility};
use tessera_core::WorkspaceId;
use tessera_core::geometry::{Point, Rect};
use tessera_core::layout::WindowId;
use tessera_core::observed::{Observed, ParentRelation, Unobserved};
use tessera_core::rules::{WindowRuleSet, transient_parent};

use crate::adapter::{MacOsFeatures, macos_supported_operations};
use crate::client::{
    AxAttribute, AxClient, AxDisplaySnapshot, AxNotification, AxObservation, AxWindowSnapshot,
    AxWindowState, PickSink, ScreenWindow,
};
use crate::contracts::MacOsKeymap;
use crate::error::{AxError, map_ax_error_to_backend_error, map_display_error, map_window_error};
use crate::error::{lock, recover};
use crate::hotkeys::{HotkeyError, HotkeyRegistration, HotkeySink};

mod events;
mod hotkeys;
mod hover;
mod inspection;
mod inventory;
mod outputs;
mod pointer;
pub(crate) mod write;

pub(crate) fn write<T>(lock: &RwLock<T>) -> RwLockWriteGuard<'_, T> {
    recover(lock.write())
}

use events::*;
use inventory::*;
use outputs::*;

// Both locks guard plain values that are replaced whole, so a panic while one is
// held cannot leave half-written state: a poisoned lock is read as it stands.
pub(crate) fn read<T>(lock: &RwLock<T>) -> RwLockReadGuard<'_, T> {
    recover(lock.read())
}

/// What the app classifies a window by. A rule names an app as the user knows it, so the
/// bundle id (`class`), the executable name (`instance`) and the localized name (`app_names`)
/// all match; the app reads them into the window rules.
fn window_metadata_of(window: &AxWindowSnapshot, all: &[AxWindowSnapshot]) -> WindowMetadata {
    let kind = window.kind.judged_kind(window.minimized);
    let window_type = WindowType::from(kind);
    // AX gives no parent link: a dialog or palette's parent is inferred as the standard window
    // of its own app; one with no such window is transient without a parent identity.
    let parent = if kind.is_child() {
        let inferred = transient_parent(
            window.window_id,
            window.pid,
            all.iter()
                .map(|other| (other.window_id, other.pid, other.kind.window_kind())),
        );
        if inferred == window.window_id {
            ParentRelation::TransientWithoutIdentity
        } else {
            ParentRelation::Parent(inferred)
        }
    } else {
        ParentRelation::KnownNone
    };
    WindowMetadata {
        title: window.title.clone(),
        instance: window.executable.clone(),
        class: window.app_id.clone(),
        app_names: vec![window.app_name.clone()],
        pid: window.pid,
        own_process: Observed::Unknown(Unobserved::Unread),
        parent,
        window_types: vec![window_type],
        accepts_input: None,
        minimum_size: None,
        maximum_size: None,
    }
}

/// Whether two frames are the same window's, within the rounding the window server and AX differ by.
// Event-window matching only; geometry confirmation remains exact.
fn same_frame(a: Rect, b: Rect) -> bool {
    a.x().abs_diff(b.x()) <= 2
        && a.y().abs_diff(b.y()) <= 2
        && a.width().abs_diff(b.width()) <= 2
        && a.height().abs_diff(b.height()) <= 2
}

/// Session driver for macOS Accessibility.
pub struct MacOsAxSession<C: AxClient> {
    pub(crate) client: Arc<C>,
    pub(crate) clock: Arc<dyn Clock>,
    /// Trust as last observed; a flip is announced once as a session invalidation.
    pub(crate) trust: TrustWatch,
    /// Source of the `OperationId`s of pending geometry writes.
    pub(crate) next_operation_id: AtomicU64,
    /// Cached displays snapshot, invalidated on display reconfiguration events or session invalidation.
    pub(crate) displays_cache: Arc<RwLock<Option<Vec<AxDisplaySnapshot>>>>,
    /// Last-seen window frames and queued events, drained by `events`.
    pub(crate) events: Arc<RwLock<EventState>>,
    /// Ordering, backlog, loss and epoch of the events: the same pipeline `events` feeds.
    pub(crate) pipeline: Arc<EventPipeline>,
    /// Metadata of the windows the last snapshot listed, replaced whole by every snapshot.
    pub(crate) metadata: RwLock<HashMap<WindowId, WindowMetadata>>,
    /// When the last snapshot was read; the idle heartbeat of `tick` counts from it.
    pub(crate) last_snapshot: Mutex<Option<Instant>>,
    /// Whether the last inventory read listed no other app at all; see
    /// [`AxClient::foreign_windows_unreadable`].
    pub(crate) window_lists_unreadable: AtomicBool,
    /// Live notification producers; `None` means `events` diffs snapshots instead.
    /// Dropping the session drops it, which stops the producers.
    pub(crate) observation: Option<AxObservation>,
    /// The worker that reads the window inventory off the calling thread; `None` when it
    /// could not start, and `tick` then reads on its own thread. Dropping it stops the worker.
    pub(crate) inventory: Option<InventoryHandle>,
    /// The chords Tessera holds; dropping a registration releases its chord.
    pub(crate) hotkeys: RwLock<Vec<HotkeyRegistration>>,
    /// Windows whose AX read keeps failing, for `held_windows`.
    pub(crate) stale_watch: Mutex<StaleWatch>,
    /// Keeps the keyboard layout watch alive; dropping it detaches the sink.
    pub(crate) _layout_watch: Option<AxObservation>,
    /// When the running pick by click gives up; `None` while none runs. The client ends a pick
    /// through its sink, which clears this.
    pub(crate) pick: Arc<Mutex<Option<Instant>>>,
    /// Wakes the loop when a hotkey press queues an event.
    #[cfg(unix)]
    pub(crate) hotkey_wake: Option<tessera_backend::WakeSender>,
    #[cfg(unix)]
    pub(crate) wake_pipe: Option<tessera_backend::WakePipe>,
}

impl<C: AxClient + 'static> MacOsAxSession<C> {
    /// Creates a new macOS Accessibility session driver with the default system clock.
    pub fn new(client: Arc<C>) -> Self {
        Self::with_clock(client, Arc::new(SystemClock))
    }

    /// Creates a new macOS Accessibility session driver with an injected monotonic clock.
    pub fn with_clock(client: Arc<C>, clock: Arc<dyn Clock>) -> Self {
        let trusted = client.is_process_trusted();
        let pipeline = Arc::new(EventPipeline::new());
        let events = Arc::new(RwLock::new(EventState {
            queue: Arc::clone(&pipeline),
            last: HashMap::new(),
            inventory: HashMap::new(),
            titles: HashMap::new(),
            observed_windows: None,
            last_windows: None,
            inventory_generation: 0,
            membership_generation: 0,
            // An app that clamps a write to its size limits answers it at once.
            frames: FrameRequestLedger::new(BackendTimings::DEFAULT, FRAME_SETTLE_TIMEOUT)
                .accepting_first_read_clamp(),
            arrived: HashMap::new(),
            drag: DragTracker::default(),
            hover: hover::HoverTracker::default(),
            hover_unlisted: None,
            inactive: false,
        }));
        let displays_cache = Arc::new(RwLock::new(None));
        #[cfg(unix)]
        let wake_pipe = tessera_backend::WakePipe::new().ok();
        #[cfg(unix)]
        let wake_sender = wake_pipe.as_ref().map(tessera_backend::WakePipe::sender);
        #[cfg(unix)]
        let hotkey_wake = wake_sender.clone();
        let inventory_refresh = Arc::new(InventoryRefresh::default());
        let observation = if trusted {
            let sink_state = events.clone();
            let sink_cache = displays_cache.clone();
            let sink_refresh = inventory_refresh.clone();
            let sink_clock = Arc::clone(&clock);
            client.observe(Arc::new(move |n| {
                if matches!(n, AxNotification::DisplaysReconfigured) {
                    *write(&sink_cache) = None;
                }
                let reads_windows = !matches!(
                    n,
                    AxNotification::LeftButtonDown(_) | AxNotification::LeftButtonUp
                );
                let inactive = {
                    let mut state = write(&sink_state);
                    state.apply(n, sink_clock.now());
                    state.inactive
                };
                // After `apply` bumped the generation: the read starts from the new state.
                if reads_windows && !inactive {
                    sink_refresh.request();
                }
                #[cfg(unix)]
                if let Some(sender) = &wake_sender {
                    sender.wake();
                }
            }))
        } else {
            None
        };
        let mut inventory = None;
        if observation.is_some() {
            // Producers only announce changes: seed what already exists. The same read is the
            // first inventory, so the first tick publishes it without reading again.
            if let Ok(windows) = client.windows() {
                write(&events).last = windows.iter().map(|w| (w.window_id, w.frame)).collect();
                let windows = Arc::new(windows);
                write(&events).last_windows = Some(Arc::clone(&windows));
                inventory_refresh.publish(InventoryRead::first(client.as_ref(), windows));
                // The first tick owes the app this inventory: the loop must run it.
                #[cfg(unix)]
                if let Some(wake) = &hotkey_wake {
                    wake.wake();
                }
            }
            inventory = spawn_inventory_worker(
                client.clone(),
                clock.clone(),
                events.clone(),
                inventory_refresh,
                #[cfg(unix)]
                hotkey_wake.clone(),
            );
        }
        // A layout switch moves the key codes the chords need: tell the app to register again.
        let layout_watch = if client.supports_hotkeys() {
            let layout_events = events.clone();
            #[cfg(unix)]
            let layout_wake = hotkey_wake.clone();
            client.watch_keyboard_layout(Arc::new(move || {
                write(&layout_events)
                    .queue
                    .push(BackendEvent::KeyboardLayoutChanged);
                #[cfg(unix)]
                if let Some(wake) = &layout_wake {
                    wake.wake();
                }
            }))
        } else {
            None
        };
        Self {
            client,
            clock,
            trust: TrustWatch::new(trusted),
            next_operation_id: AtomicU64::new(OperationId::FIRST.0),
            displays_cache,
            events,
            metadata: RwLock::new(HashMap::new()),
            last_snapshot: Mutex::new(None),
            window_lists_unreadable: AtomicBool::new(false),
            pipeline,
            observation,
            inventory,
            hotkeys: RwLock::new(Vec::new()),
            stale_watch: Mutex::new(StaleWatch::default()),
            _layout_watch: layout_watch,
            pick: Arc::new(Mutex::new(None)),
            #[cfg(unix)]
            hotkey_wake,
            #[cfg(unix)]
            wake_pipe,
        }
    }
}

impl<C: AxClient> SessionDriver for MacOsAxSession<C> {
    fn application_name_provider(&self) -> Option<&dyn ApplicationName> {
        Some(self)
    }

    fn snapshot(&self) -> Result<Snapshot, BackendError> {
        let snapshot = self.build_snapshot()?;
        self.note_read();
        // A read the worker finished before this one is older than it.
        if let Some(inventory) = &self.inventory {
            inventory.0.take();
        }
        Ok(snapshot)
    }

    /// Serves the observed inventory while it is under `IDLE_SNAPSHOT_INTERVAL` old. Not a
    /// heal read: it neither resets the heartbeat nor discards the worker's result.
    fn snapshot_reusing_inventory(&self) -> Result<Snapshot, BackendError> {
        self.build_snapshot_reusing(
            self.client.is_process_trusted(),
            InventoryReuse::ReuseObserved,
        )
    }

    /// With live notifications an idle tick reads no inventory: a full AX enumeration is an
    /// IPC round per app. The inventory worker reads it, one read for a burst of
    /// notifications, and the tick only publishes what the worker finished; the tick itself
    /// never enumerates windows. Other paths still touch AX on the calling thread: focused-window
    /// reads, the
    /// environment report and an explicit `snapshot()`. Inspection and
    /// `snapshot_reusing_inventory` only serve the worker's last inventory. The heartbeat that heals a missed
    /// notification asks the worker too.
    fn tick(&self) -> Result<BackendTick, BackendError> {
        let (events, read) = self.advance();
        let mut tick = match read {
            Some(read) => BackendTick::from_read(events, read),
            None => match &self.inventory {
                Some(inventory) if self.trust.trusted() => {
                    self.inventory_tick(events, &inventory.0)
                }
                _ if self.observation.is_some() && events.is_empty() && !self.snapshot_due() => {
                    BackendTick {
                        events,
                        snapshot: None,
                        no_inventory: false,
                        failures: Vec::new(),
                    }
                }
                // Untrusted (the displays alone), or observed without a worker and due.
                _ => BackendTick::from_read(events, self.snapshot()),
            },
        };
        // The state of the last inventory read, repeated on the ticks that read none.
        if self.trust.trusted() && self.window_lists_unreadable.load(Ordering::Relaxed) {
            tick.failures.push(ObservationFailure {
                stage: ObservationStage::WindowList,
                detail: String::new(),
            });
        }
        // The windows released from the hold keep being reported while they stay unreadable;
        // the app warns once per window.
        // The count runs on ticks too: an app that reconciles only on events would otherwise
        // start it late and learn of the release late.
        self.held_stale();
        let released = lock(&self.stale_watch).released();
        tick.failures
            .extend(released.into_iter().map(|window| ObservationFailure {
                stage: ObservationStage::WindowRead,
                detail: window.raw().to_string(),
            }));
        Ok(tick)
    }

    /// Asks the inventory worker for a read; its wake brings the tick that publishes it.
    fn tick_fresh(&self) -> Result<BackendTick, BackendError> {
        if let Some(inventory) = &self.inventory {
            inventory.0.request_if_idle();
        }
        self.tick()
    }
    fn window_metadata(
        &self,
        window: WindowId,
        own_pid: Option<u32>,
    ) -> Result<Option<WindowMetadata>, BackendError> {
        let executable_of = |pid| self.client.executable_path(pid).map(Into::into);
        let metadata = read(&self.metadata).get(&window).cloned();
        Ok(metadata.map(|metadata| metadata.with_own_process(own_pid, executable_of)))
    }

    fn builtin_output(&self) -> Option<OutputId> {
        self.cached_or_query_displays()
            .ok()?
            .into_iter()
            .find(|d| d.builtin)
            .map(|d| d.output_id)
    }

    /// The display UUID; the key older builds wrote was `Display <CGDirectDisplayID>`.
    fn output_storage_key(&self, output: OutputId) -> Option<tessera_backend::OutputStorageKey> {
        let display = self
            .cached_or_query_displays()
            .ok()?
            .into_iter()
            .find(|d| d.output_id == output)?;
        Some(tessera_backend::OutputStorageKey {
            key: display.uuid?,
            legacy: vec![format!("Display {}", output.raw())],
            retired: Vec::new(),
        })
    }

    /// The display UUID, or the localized name of a display without one. Earlier builds wrote
    /// the UUID and `Display <CGDirectDisplayID>`, which name one display, and the localized
    /// name, which equal displays share.
    fn output_handle(&self, output: OutputId) -> Option<tessera_backend::OutputHandle> {
        let display = self
            .cached_or_query_displays()
            .ok()?
            .into_iter()
            .find(|d| d.output_id == output)?;
        Some(tessera_backend::OutputHandle {
            handle: display.uuid.as_ref().unwrap_or(&display.name).clone(),
            retired_keys: display
                .uuid
                .into_iter()
                .chain([format!("Display {}", output.raw())])
                .collect(),
            shared_keys: vec![display.name],
        })
    }

    fn next_deadline(&self) -> Option<Instant> {
        read(&self.events).frames.next_deadline(self.clock.now())
    }

    fn events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        let (events, read) = self.advance_with(QueueOnError::Keep);
        match read {
            Some(Err(error)) => Err(error),
            _ => Ok(events),
        }
    }

    fn screen_space(&self) -> ScreenSpace {
        ScreenSpace::Root
    }

    /// `AXWindows` may leave out the windows of other Spaces, and a new process has not met
    /// them yet.
    fn lists_every_window(&self) -> bool {
        false
    }

    fn held_windows(&self) -> HashSet<WindowId> {
        let state = read(&self.events);
        // A window whose AX read fails is a last known state, not an observation: nothing judges
        // it, until the failure has lasted `STALE_HOLD_LIMIT`.
        let mut held: HashSet<WindowId> = state.drag.held_window().into_iter().collect();
        held.extend(self.held_stale());
        held
    }

    #[cfg(unix)]
    fn wake_fd(&self) -> Option<std::os::fd::BorrowedFd<'_>> {
        // Hotkey presses and the end of a pick queue events without any AX observer.
        (self.observation.is_some()
            || self.client.supports_hotkeys()
            || self.client.supports_pick())
        .then_some(self.wake_pipe.as_ref())
        .flatten()
        .map(tessera_backend::WakePipe::wake_fd)
    }

    fn native_drag_tiling(&self) -> bool {
        self.client.native_drag_tiling_enabled()
    }

    /// Only what the session contract serves itself: facet-served operations are exposed by
    /// their accessors, so `declaration_mismatches` can still report a declaration they do not back.
    fn session_operations(&self) -> OperationSet {
        let live = self.live_operations();
        [
            BackendOperation::WindowEnumerate,
            BackendOperation::WindowGeometryRead,
            BackendOperation::WindowObserve,
            BackendOperation::OutputObserve,
        ]
        .into_iter()
        .filter(|&operation| live.contains(operation))
        .fold(OperationSet::empty(), OperationSet::with)
    }

    /// Accessibility has no public attribute for a maximized or an all-Spaces window.
    fn observable_facts(&self) -> tessera_backend::WindowFactSet {
        use tessera_backend::WindowFact;
        tessera_backend::WindowFactSet::from_slice(&[
            WindowFact::Iconic,
            WindowFact::Fullscreen,
            WindowFact::Modal,
            WindowFact::OffSpace,
            WindowFact::FixedSize,
        ])
    }

    fn geometry_request(&self) -> Option<&dyn GeometryRequest> {
        tessera_backend::gate(self.declares(BackendOperation::WindowMove), self)
    }

    fn window_minimize(&self) -> Option<&dyn WindowMinimize> {
        tessera_backend::gate(self.declares(BackendOperation::WindowMinimize), self)
    }

    fn window_fullscreen(&self) -> Option<&dyn WindowFullscreen> {
        tessera_backend::gate(self.declares(BackendOperation::WindowFullscreen), self)
    }

    fn window_focus_read(&self) -> Option<&dyn WindowFocusRead> {
        tessera_backend::gate(self.declares(BackendOperation::WindowFocusRead), self)
    }

    fn window_focus_request(&self) -> Option<&dyn WindowFocusRequest> {
        tessera_backend::gate(self.declares(BackendOperation::WindowFocusRequest), self)
    }

    fn hotkey_register(&self) -> Option<&dyn GlobalHotkeyRegister> {
        tessera_backend::gate(self.declares(BackendOperation::GlobalHotkeyRegister), self)
    }

    fn hotkey_unregister(&self) -> Option<&dyn GlobalHotkeyUnregister> {
        tessera_backend::gate(
            self.declares(BackendOperation::GlobalHotkeyUnregister),
            self,
        )
    }

    fn output_enumeration(&self) -> Option<&dyn OutputEnumeration> {
        tessera_backend::gate(self.declares(BackendOperation::OutputEnumerate), self)
    }

    fn pointer_position(&self) -> Option<&dyn PointerPosition> {
        tessera_backend::gate(self.declares(BackendOperation::PointerRead), self)
    }

    fn output_geometry(&self) -> Option<&dyn OutputGeometry> {
        tessera_backend::gate(self.declares(BackendOperation::OutputGeometryRead), self)
    }

    fn inspection(&self) -> Option<&dyn InspectionFacet> {
        tessera_backend::gate(self.declares(BackendOperation::WindowInspect), self)
    }

    /// Present only while the pick can run: the client has an overlay and the grant for the
    /// hit-test under the click. Otherwise the pick is reported as unsupported.
    fn picker(&self) -> Option<&dyn PickerFacet> {
        tessera_backend::gate(self.declares(BackendOperation::WindowPick), self)
    }

    // Spaces facets are deliberately NOT provided (return None).
    // They are Unavailable / Unsupported by design on macOS.
    fn workspace_enumeration(&self) -> Option<&dyn WorkspaceEnumeration> {
        None
    }

    fn workspace_activation(&self) -> Option<&dyn WorkspaceActivation> {
        None
    }

    fn window_workspace_move(&self) -> Option<&dyn WindowWorkspaceMove> {
        None
    }

    fn window_sticky(&self) -> Option<&dyn WindowSticky> {
        None
    }
}
// ── InspectionFacet ─────────────────────────────────────────────────────────

impl<C: AxClient> MacOsAxSession<C> {
    /// `OutputObserve` needs a running producer and live TCC trust (`AXIsProcessTrusted`).
    pub(super) fn observes(&self, trusted: bool) -> bool {
        trusted && self.observation.is_some()
    }

    /// Operations the probe would declare right now: the one source of truth for the session.
    pub(super) fn live_operations(&self) -> OperationSet {
        macos_supported_operations(self.features(self.client.is_process_trusted()))
    }

    /// The host features the capability report and the probe are built from.
    pub(super) fn features(&self, trusted: bool) -> MacOsFeatures {
        MacOsFeatures {
            trusted,
            observes: self.observes(trusted),
            hotkeys: self.client.supports_hotkeys(),
            pick: self.client.supports_pick(),
            pointer: self.client.supports_pointer(),
        }
    }

    /// Whether the probe would declare `op` right now (live TCC trust).
    pub(super) fn declares(&self, op: BackendOperation) -> bool {
        self.live_operations().contains(op)
    }
}
impl<C: AxClient> ApplicationName for MacOsAxSession<C> {
    fn application_name(&self, _pid: Option<u32>, bundle_id: &str) -> Option<String> {
        self.client.application_name(bundle_id)
    }

    fn executable_name(&self, pid: u32) -> Option<String> {
        self.client
            .executable_path(pid)
            .as_deref()
            .and_then(tessera_backend::facets::executable_name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_poisoned_lock_is_read_and_written_as_it_stands() {
        let lock = RwLock::new(7);
        let _ = std::thread::scope(|scope| {
            scope
                .spawn(|| {
                    let _held = lock.write().expect("fresh lock");
                    panic!("interrupt the update");
                })
                .join()
        });
        assert_eq!(*read(&lock), 7);
        *write(&lock) = 8;
        assert_eq!(*read(&lock), 8);
    }
}
