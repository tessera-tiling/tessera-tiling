// SPDX-License-Identifier: GPL-3.0-or-later
//! The Xfwm4 session: one X client connection that observes the window manager and drives its facets.

pub(crate) mod drain;
pub(crate) mod driver;
pub(crate) mod inventory;
pub(crate) mod mouse_focus;

use drain::failed_at;
use tessera_core::WorkspaceId;

use crate::contracts::outputs::changes_outputs;
use crate::hotkeys::RegisteredGrab;
use inventory::RootReads;
use mouse_focus::{MouseFocusConfig, MouseFocusFilter};
use tessera_core::ops::LIFECYCLE_DEBOUNCE;
use tessera_core::ops::SAFETY_REFRESH;

use std::os::fd::BorrowedFd;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use std::{cell::RefCell, collections::HashMap, time::Instant};

use tessera_backend::facets::WindowFullscreen;
use tessera_backend::operation::{Clock, OperationId, OperationTrace, SystemClock, TraceStage};
use tessera_backend::{
    BackendError, BackendEvent, BackendFactory, BackendOperation, GeometryRequest, GeometrySubmit,
    GlobalHotkeyRegister, GlobalHotkeyUnregister, InspectionFacet, ObservationFailure,
    ObservationStage, OperationResult, OperationSet, OutputEnumeration, OutputGeometry, OutputId,
    OutputInfo, PickerFacet, SessionDriver, Snapshot, WindowAbove, WindowBackground,
    WindowFocusRead, WindowFocusRequest, WindowId, WindowInfo, WindowMaximize, WindowMetadata,
    WindowMinimize, WindowSticky, WindowWorkspaceMove, WorkspaceActivation, WorkspaceEnumeration,
};
use tessera_core::geometry::Rect;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt as XprotoExt, Window};
use x11rb::rust_connection::RustConnection;

use crate::adapter::Xfwm4BackendFactory;
use crate::client::raw_window;
use crate::client::{batch, controller};
use crate::error::protocol_error;
use crate::hotkeys::{
    ShortcutInventory, ShortcutWorkerSpawner, ThreadWorkerSpawner, XfconfQueryInventory,
};
use crate::xfwm4::ewmh::{self, Atoms};
use crate::xfwm4::mouse_filter::button_mask_for_detail;
use crate::xfwm4::randr;
use crate::xfwm4::{keyboard, mouse_filter};
#[cfg(test)]
use drain::EventDrain;
#[cfg(test)]
use tessera_backend::timing::PICK_TIMEOUT;

/// Optional read-only observation callbacks for X11 server round-trips.
pub trait X11Observer: Send + Sync {
    /// Called whenever the session issues a root `QueryPointer` request.
    fn on_pointer_query(&self) {}
    /// Called whenever a tick-scoped root `GetGeometry` or `GetProperty` request hits the server.
    fn on_root_read(&self) {}
}

/// Injectable runtime collaborators for opening an Xfwm4 session.
#[derive(Clone)]
pub struct SessionOptions {
    pub clock: Arc<dyn Clock>,
    pub read_cache_refresh: Duration,
    pub shortcut_inventory: Arc<dyn ShortcutInventory>,
    pub shortcut_spawner: Arc<dyn ShortcutWorkerSpawner>,
    pub observer: Option<Arc<dyn X11Observer>>,
}

impl Default for SessionOptions {
    fn default() -> Self {
        Self {
            clock: Arc::new(SystemClock),
            read_cache_refresh: SAFETY_REFRESH,
            shortcut_inventory: Arc::new(XfconfQueryInventory),
            shortcut_spawner: Arc::new(ThreadWorkerSpawner),
            observer: None,
        }
    }
}

impl SessionOptions {
    /// Replaces the session's operation and trace clock.
    #[must_use]
    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    /// Sets the periodic full-read safety refresh interval for the per-window read cache.
    #[must_use]
    pub fn with_read_cache_refresh(mut self, interval: Duration) -> Self {
        self.read_cache_refresh = interval;
        self
    }

    /// Replaces the XFCE shortcut-inventory reader port.
    #[must_use]
    pub fn with_shortcut_inventory(mut self, inventory: Arc<dyn ShortcutInventory>) -> Self {
        self.shortcut_inventory = inventory;
        self
    }

    /// Replaces the background shortcut-worker spawner port.
    #[must_use]
    pub fn with_shortcut_spawner(mut self, spawner: Arc<dyn ShortcutWorkerSpawner>) -> Self {
        self.shortcut_spawner = spawner;
        self
    }

    /// Installs a round-trip observer for pointer queries and root reads.
    #[must_use]
    pub fn with_observer(mut self, observer: Arc<dyn X11Observer>) -> Self {
        self.observer = Some(observer);
        self
    }
}

/// One X client connection that drives the window manager: the type the scripted-server tests
/// of `tests/src_units` build over an injected connection. Not part of the adapter's API.
#[doc(hidden)]
pub struct Xfwm4Session {
    pub connection: RustConnection,
    pub root: Window,
    pub atoms: Atoms,
    /// The time source of the `Applied.at` stamps, injected so a harness
    /// advances time instead of sleeping.
    ///
    /// Stamps operation traces and results; event-loop timing uses `Instant::now()`
    /// because `poll(2)` waits on real time.
    pub(crate) clock: Arc<dyn Clock>,
    pub(crate) outputs_enabled: bool,
    /// The names of the atoms the window types use.
    ///
    /// A window type names the same atoms in every tick, so the names are
    /// asked once and reused: a steady tick then costs two round trips, not
    /// three.
    pub(crate) atom_names: RefCell<HashMap<x11rb::protocol::xproto::Atom, String>>,
    /// An event `next_deadline` took out of the connection's buffer to learn
    /// that the buffer was not empty; the next drain decodes it first.
    pub(crate) peeked: RefCell<Option<x11rb::protocol::Event>>,
    /// The `request-id → reread/event → final` trail of this session's mutating
    /// operations, stamped by the injected [`Clock`].
    pub(crate) operation_trace: RefCell<OperationTrace>,
    /// Generates a unique [`OperationId`] for each mutating operation.
    pub(crate) next_operation_id: AtomicU64,
    /// Every mutable field of the session lives here, behind one borrow. A
    /// single owner makes a borrow conflict visible at the call site instead
    /// of hiding it across nine independent `RefCell`s.
    pub inner: RefCell<SessionInner>,
    pub(crate) shortcut_worker: Arc<crate::hotkeys::ShortcutWorker>,
    pub(crate) observer: Option<Arc<dyn X11Observer>>,
}

/// Mutable Xfwm4 observer state: what we observed, what we asked for, and the
/// filters that turn protocol notifications into semantic events.
#[doc(hidden)]
pub struct SessionInner {
    pub controller: controller::GeometryController,
    /// The session's events and epoch: kept events are bounded (a loss is reported as an
    /// invalidation owed a snapshot), and a window-manager restart bumps the epoch.
    pub(crate) pipeline: tessera_backend::pipeline::EventPipeline,
    /// The window `_NET_SUPPORTING_WM_CHECK` names: another one is a restarted window manager.
    pub(crate) wm_check: tessera_backend::link::IdentityWatch<u32>,
    pub(crate) tick_snapshot: Option<Snapshot>,
    pub observation_failures: Vec<ObservationFailure>,
    pub observed: HashMap<WindowId, WindowInfo>,
    pub mouse: MouseFocusFilter,
    /// The pointer drag, shared with every backend; fed by frame changes no request explains.
    pub drag: tessera_backend::DragTracker,
    /// The frame each managed window last had: the drag's hit-test and its last frame.
    pub frames: HashMap<WindowId, Rect>,
    /// Whether the drop is polled: raw button releases are not selected.
    pub(crate) drag_polled: bool,
    pub(crate) lifecycle: tessera_backend::events::lifecycle::WindowLifecycle,
    pub(crate) grabs: Vec<RegisteredGrab>,
    pub(crate) frame_to_client: HashMap<Window, WindowId>,
    /// The metadata of every client of the last snapshot.
    ///
    /// The snapshot reads the properties the metadata is made of, so the
    /// session answers the metadata from here instead of asking the server
    /// once more per window.
    pub(crate) metadata: HashMap<WindowId, WindowMetadata>,
    /// Whether the last inventory read met a modal window holding its application's input:
    /// unlisted (it is unmanaged), yet it suspends pointer focus.
    pub modal_holds_input: bool,
    pub(crate) pressed_buttons: u16,
    guide_key: drain::GuideKey,
    /// The output that drives the display built into the machine, as of the
    /// last output snapshot.
    ///
    /// It is cached there because the RandR monitors are already read for the
    /// snapshot: asking for the built-in display must not cost another round
    /// trip to the server.
    pub(crate) builtin_output: Option<OutputId>,
    /// The RandR monitors of the last output read, until a RandR event.
    pub outputs: randr::OutputCache,
    /// What the last ticks read from every client, until an event says it
    /// changed: an idle tick sends no per-window request.
    pub(crate) read_cache: batch::ReadCache,
    /// The running pick by click, with the grabs it holds.
    pub(crate) pick: Option<crate::contracts::picker::ActivePick>,
    /// Keymap requests answered `PendingConfirmation` and not yet concluded;
    /// their trace ends with `Final` when the worker's outcome is polled.
    pub(crate) pending_keymap_ops: Vec<OperationId>,
    /// What this tick read from the root window.
    pub(crate) root_reads: RootReads,
}

impl Default for SessionInner {
    fn default() -> Self {
        Self::with_read_cache_refresh(SAFETY_REFRESH)
    }
}

impl SessionInner {
    /// Forgets the cached outputs when `event` can change them.
    pub fn observe_event(
        &mut self,
        event: &x11rb::protocol::Event,
        root: Window,
        edid: x11rb::protocol::xproto::Atom,
    ) {
        if changes_outputs(event, root, edid) {
            self.outputs.invalidate();
        }
    }

    pub(crate) fn with_read_cache_refresh(refresh: Duration) -> Self {
        Self {
            controller: controller::GeometryController::default(),
            pipeline: tessera_backend::pipeline::EventPipeline::new(),
            wm_check: tessera_backend::link::IdentityWatch::new(),
            tick_snapshot: None,
            observation_failures: Vec::new(),
            observed: HashMap::new(),
            mouse: MouseFocusFilter::new(MouseFocusConfig::default()),
            drag: tessera_backend::DragTracker::default(),
            frames: HashMap::new(),
            drag_polled: false,
            lifecycle: tessera_backend::events::lifecycle::WindowLifecycle::new(LIFECYCLE_DEBOUNCE),
            grabs: Vec::new(),
            frame_to_client: HashMap::new(),
            metadata: HashMap::new(),
            modal_holds_input: false,
            pressed_buttons: 0,
            guide_key: Default::default(),
            builtin_output: None,
            outputs: randr::OutputCache::default(),
            read_cache: batch::ReadCache::with_refresh(refresh),
            pick: None,
            pending_keymap_ops: Vec::new(),
            root_reads: RootReads::default(),
        }
    }

    /// The nearest timed job of the session as of `now`: the lifecycle
    /// debounce, the hover delay, the settle deadline of a request in flight,
    /// the timeout of an armed pick, and the read cache's safety refresh.
    /// A drag whose drop is polled adds a 16 ms pointer poll: `QueryPointer`
    /// is the only source of its button release.
    pub(crate) fn timed_deadline(&self, now: Instant) -> Option<Instant> {
        let dragging = (self.drag_polled && self.drag.held_window().is_some())
            .then(|| now + tessera_core::ops::DRAG_POLL);
        [
            self.lifecycle.next_deadline(),
            self.mouse.next_deadline(),
            self.controller.next_deadline(now),
            self.pick.as_ref().map(|pick| pick.input.deadline()),
            self.read_cache.next_refresh(),
            dragging,
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// Puts the failures a drain took back in front of the ones staged while
    /// it ran (a refused event mask found by its refresh), so none is
    /// overwritten.
    pub(crate) fn restore_drain_failures(&mut self, mut drained: Vec<ObservationFailure>) {
        drained.append(&mut self.observation_failures);
        self.observation_failures = drained;
    }

    /// A tick this session delivers always has its inventory. If the final
    /// inventory read fails, its events and failures are kept for the next
    /// attempt and the error is returned, so no drained event is lost and the
    /// next tick delivers them with the inventory they describe.
    pub(crate) fn complete_tick(
        &mut self,
        events: Vec<BackendEvent>,
        failures: Vec<ObservationFailure>,
        snapshot: Result<Snapshot, BackendError>,
    ) -> Result<tessera_backend::BackendTick, BackendError> {
        match snapshot {
            Ok(snapshot) => Ok(tessera_backend::BackendTick {
                events,
                snapshot: Some(snapshot),
                no_inventory: false,
                failures,
            }),
            Err(error) => {
                self.keep_events(events);
                self.observation_failures.extend(failures);
                Err(error)
            }
        }
    }
}

impl Xfwm4Session {
    /// Request sent, outcome not yet observable: a later read decides it.
    pub(crate) fn unconfirmed<T>() -> Result<OperationResult<T>, BackendError> {
        Ok(OperationResult::Partial {
            observed: None,
            detail: tessera_backend::DiagnosticCode::IncompleteObservation,
        })
    }

    /// Nothing to do: the window is already in the requested state.
    pub(crate) fn window_state_noop(
        &self,
        window: WindowId,
    ) -> Result<OperationResult<tessera_backend::facets::WindowStateOutcome>, BackendError> {
        Ok(OperationResult::Applied {
            observed: tessera_backend::facets::WindowStateOutcome {
                window,
                status: tessera_backend::facets::RequestStatus::NoOp,
            },
            at: self.clock.now(),
        })
    }
}

impl Xfwm4Session {
    /// The session the scripted-server tests drive, built the way `factory` builds one:
    /// its operation ids start at [`OperationId::FIRST`].
    #[doc(hidden)]
    pub fn for_tests(
        connection: RustConnection,
        root: Window,
        clock: Arc<dyn Clock>,
        outputs_enabled: bool,
    ) -> Self {
        Self::for_tests_with_inventory(
            connection,
            root,
            clock,
            outputs_enabled,
            Arc::new(XfconfQueryInventory),
        )
    }

    /// [`Self::for_tests`] whose shortcut inventory is `inventory`: a scripted test needs no
    /// desktop's `xfconf-query` to answer the hotkey path.
    #[doc(hidden)]
    pub fn for_tests_with_inventory(
        connection: RustConnection,
        root: Window,
        clock: Arc<dyn Clock>,
        outputs_enabled: bool,
        inventory: Arc<dyn crate::hotkeys::ShortcutInventory>,
    ) -> Self {
        let atoms = Atoms::intern(&connection).expect("atoms");
        let shortcut_worker = Arc::new(
            crate::hotkeys::ShortcutWorker::with_ports(
                std::os::fd::AsFd::as_fd(connection.stream()),
                Arc::clone(&clock),
                inventory,
                Arc::new(ThreadWorkerSpawner),
            )
            .expect("shortcut worker"),
        );
        Self {
            connection,
            root,
            atoms,
            clock,
            outputs_enabled,
            atom_names: RefCell::new(HashMap::new()),
            peeked: RefCell::new(None),
            operation_trace: RefCell::new(OperationTrace::new()),
            next_operation_id: AtomicU64::new(OperationId::FIRST.0),
            inner: RefCell::new(SessionInner::default()),
            shortcut_worker,
            observer: None,
        }
    }
}

impl Xfwm4Session {
    /// `QueryPointer` on the root, counted for the tests that pin how often
    /// a drain asks.
    pub(crate) fn query_pointer(
        &self,
    ) -> Result<x11rb::protocol::xproto::QueryPointerReply, BackendError> {
        if let Some(observer) = &self.observer {
            observer.on_pointer_query();
        }
        self.connection
            .query_pointer(self.root)
            .map_err(protocol_error(
                tessera_backend::BackendOperation::PointerRead,
            ))?
            .reply()
            .map_err(protocol_error(
                tessera_backend::BackendOperation::PointerRead,
            ))
    }

    /// Generates a fresh unique [`OperationId`] for a mutating operation.
    pub(crate) fn next_operation_id(&self) -> OperationId {
        OperationId(self.next_operation_id.fetch_add(1, Ordering::Relaxed))
    }

    /// Merges the trace records of one operation into the session's operation
    /// trail.
    pub(crate) fn record_operation_trace(&self, trace: OperationTrace) {
        self.operation_trace.borrow_mut().extend(trace);
    }

    /// Clones the session's operation trail.
    pub(crate) fn operation_traces(&self) -> OperationTrace {
        self.operation_trace.borrow().clone()
    }
}

/// One mutating operation's trace bracket: `Sent` when it begins,
/// `Final` and the merge into the session trail when it drops, so every
/// exit, an early `?` included, leaves the trail the harness joins by id.
pub(crate) struct TracedOp<'a> {
    pub(crate) session: &'a Xfwm4Session,
    pub(crate) id: OperationId,
    pub(crate) trace: OperationTrace,
}

impl<'a> TracedOp<'a> {
    pub(crate) fn begin(session: &'a Xfwm4Session) -> Self {
        let id = session.next_operation_id();
        let mut trace = OperationTrace::new();
        trace.record(id, TraceStage::Sent, session.clock.as_ref());
        Self { session, id, trace }
    }

    pub(crate) fn record(&mut self, stage: TraceStage) {
        self.trace
            .record(self.id, stage, self.session.clock.as_ref());
    }
}

impl Drop for TracedOp<'_> {
    fn drop(&mut self) {
        self.record(TraceStage::Final);
        self.session
            .record_operation_trace(std::mem::take(&mut self.trace));
    }
}

/// A live session whose clock is injected and whose operation trail is
/// readable: the harness of the trace contract tests.
#[doc(hidden)]
pub struct TracedSession(Xfwm4Session);

impl TracedSession {
    /// The session as the facets the application sees.
    #[must_use]
    pub fn driver(&self) -> &dyn SessionDriver {
        &self.0
    }

    /// A copy of every trace record the session's mutating operations left.
    #[must_use]
    pub fn operation_traces(&self) -> OperationTrace {
        self.0.operation_traces()
    }
}

/// Opens a live session configured with injectable `options`.
///
/// # Errors
/// The probe or the connection of the session fails.
#[doc(hidden)]
pub fn open_session_with_options(options: SessionOptions) -> Result<TracedSession, BackendError> {
    crate::adapter::open_session(&Xfwm4BackendFactory.probe(), options).map(TracedSession)
}

/// Opens a live session stamped by `clock`.
///
/// # Errors
/// The probe or the connection of the session fails.
#[doc(hidden)]
pub fn open_traced_session(clock: Arc<dyn Clock>) -> Result<TracedSession, BackendError> {
    open_session_with_options(SessionOptions::default().with_clock(clock))
}

#[cfg(test)]
mod session_state_tests {
    use super::*;
    use tessera_backend::operation::SystemClock;

    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn an_idle_tick_can_read_an_uncached_inventory_without_a_nested_borrow() {
        let Some((connection, screen)) = crate::common::connect_or_unrun(
            "an_idle_tick_can_read_an_uncached_inventory_without_a_nested_borrow",
        ) else {
            return;
        };
        let root = connection.setup().roots[screen].root;
        let session = Xfwm4Session::for_tests(connection, root, Arc::new(SystemClock), true);
        for _ in 0..3 {
            let tick = session.tick().expect("idle tick");
            let snapshot = tick.snapshot.expect("a delivered tick has its inventory");
            assert!(!snapshot.outputs.is_empty());
            assert!(session.inner.try_borrow_mut().is_ok());
        }
    }

    #[test]
    fn a_failed_stage_preserves_collected_events_and_records_the_failure() {
        let events = vec![
            BackendEvent::OutputsChanged,
            BackendEvent::KeyboardLayoutChanged,
        ];
        let mut drain = EventDrain {
            events: events.clone(),
            ..EventDrain::default()
        };
        let error = BackendError::protocol(
            tessera_backend::BackendOperation::WindowMove,
            "failed workspace read",
        );
        drain.record_stage(Err(failed_at(ObservationStage::WorkspaceData)(
            error.clone(),
        )));
        drain.record_stage(Ok(()));
        assert_eq!(drain.events, events);
        assert_eq!(
            drain.failures,
            vec![ObservationFailure {
                stage: ObservationStage::WorkspaceData,
                detail: error.to_string()
            }]
        );
    }

    #[test]
    fn a_failed_inventory_keeps_events_and_diagnostics_for_the_next_tick() {
        let mut inner = SessionInner::default();
        let events = vec![
            BackendEvent::OutputsChanged,
            BackendEvent::KeyboardLayoutChanged,
        ];
        let failures = vec![ObservationFailure {
            stage: ObservationStage::WorkspaceData,
            detail: "X11 request workspace failed: read failed".to_owned(),
        }];
        assert!(
            inner
                .complete_tick(
                    events.clone(),
                    failures.clone(),
                    Err(BackendError::protocol(
                        tessera_backend::BackendOperation::WindowObserve,
                        "read failed",
                    ))
                )
                .is_err()
        );
        assert_eq!(inner.take_retained_events(), events);
        inner.keep_events(events.clone());
        assert_eq!(inner.observation_failures, failures);
        let queued = inner.take_retained_events();
        let diagnostics = std::mem::take(&mut inner.observation_failures);
        let tick = inner
            .complete_tick(
                queued,
                diagnostics,
                Ok(Snapshot {
                    screen: Rect::new(0, 0, 800, 600).unwrap(),
                    active_window: None,
                    windows: Vec::new(),
                    workspace: WorkspaceId::new(0),
                    workspaces: vec![WorkspaceId::new(0)],
                    elsewhere: tessera_core::observed::Observed::Known(Vec::new()),
                    workspace_names: vec!["1".into()],
                    workspace_keys: Vec::new(),
                    outputs: Vec::new(),
                }),
            )
            .unwrap();
        assert_eq!(tick.events, events);
        assert_eq!(tick.failures, failures);
        assert!(inner.pipeline.take_queued().is_empty());
    }

    /// The loop wakes for every timed job of the adapter: a pick by
    /// click ends at its timeout, with no event to announce it.
    #[test]
    fn an_armed_pick_reports_its_timeout_as_a_deadline() {
        let now = Instant::now();
        let mut inner = SessionInner::default();
        assert_eq!(inner.timed_deadline(now), None);
        let timeout = now + PICK_TIMEOUT;
        inner.pick = Some(crate::contracts::picker::ActivePick::armed_for_test(
            timeout,
        ));
        assert_eq!(inner.timed_deadline(now), Some(timeout));
        inner.pick = None;
        assert_eq!(inner.timed_deadline(now), None, "no pick, no timeout");
    }

    /// The read cache forgets every client once per safety interval; the
    /// loop wakes for that refresh instead of leaving it to the heartbeat.
    #[test]
    fn the_read_cache_refresh_is_a_deadline() {
        let now = Instant::now();
        let mut inner = SessionInner::default();
        assert_eq!(
            inner.timed_deadline(now),
            None,
            "a cache never read is read in full by the next tick anyway"
        );
        inner.read_cache.begin_tick(now, &[]);
        assert_eq!(inner.timed_deadline(now), Some(now + SAFETY_REFRESH));
    }

    #[test]
    fn drain_tracks_the_pointer_button_mask_across_press_and_release() {
        let mut drain = EventDrain::default();
        drain.on_button_press(1);
        assert_eq!(drain.button_mask, button_mask_for_detail(1));
        assert!(mouse_filter::buttons_pressed(drain.button_mask));
        drain.on_button_release(1);
        assert_eq!(drain.button_mask, 0);
        assert!(!mouse_filter::buttons_pressed(drain.button_mask));
        // Core buttons 1-5 report bits 8-12; out-of-range details never set one.
        drain.on_button_press(4);
        drain.on_button_press(9);
        assert_eq!(drain.button_mask, button_mask_for_detail(4));
        // Releasing an unrelated button leaves the still-held one set.
        drain.on_button_press(1);
        drain.on_button_release(1);
        assert_eq!(drain.button_mask, button_mask_for_detail(4));
    }
}
