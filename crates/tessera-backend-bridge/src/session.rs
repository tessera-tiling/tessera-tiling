// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared session core for Wayland compositor-extension bridges.
//!
//! Unifies paged snapshot reads (`MAX_WINDOWS_PER_PAGE`), `SessionEpoch` mapping,
//! `ResyncTracker` gating, `SnapshotCache` reuse/invalidation, and `InspectionFacet`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;
use tessera_backend::IpcFault;
use tessera_backend::confirm::{
    FrameReader, FrameRequest, FrameRequestLedger, ObservedFrame, OnReplace, Signal, Submission,
    settle_pending, submit_frame,
};
use tessera_backend::facets::GeometryOutcome;
use tessera_core::geometry::Rect;

use crate::transport::{BridgeMutationTransport, FrameIo};

use crate::{Page, read_pages};
use tessera_backend::facets::off_space;
use tessera_backend::link::SessionWatch;
use tessera_backend::operation::Clock;
use tessera_backend::{
    AppDebugInfo, BackendError, BackendEvent, BackendTick, EnvironmentDebugInfo, InspectionFacet,
    InspectionRequest, InspectionScope, OperationId, OperationResult, ResyncTracker,
    SessionInvalidation, Snapshot, SnapshotCache, TitleVisibility, WindowDebugInfo, WindowId,
    WindowInfo,
};
use tessera_core::inspection::group_apps;
use tessera_core::{SessionEpoch, WindowRuleSet, WorkspaceId};

/// IPC client contract shared by Wayland compositor-extension bridges.
pub trait CompositorBridgeClient: Send {
    /// Payload carried by each snapshot page returned by the compositor.
    type PagePayload;

    /// Adapter-specific IPC error convertible from [`IpcFault`] and into [`BackendError`].
    type Error: From<IpcFault> + Into<BackendError>;

    /// Current compositor session epoch.
    fn epoch(&self) -> u64;

    /// Drains pending compositor events since the last tick.
    fn drain_events(&mut self) -> Result<Vec<BackendEvent>, BackendError>;

    /// Whether the link to the compositor peer is up, as the last drain left it. The core
    /// announces a link found down once per loss.
    fn link_up(&self) -> bool;

    /// Fetches one inventory page (`page_index`) for `epoch`.
    fn fetch_snapshot_page(
        &mut self,
        epoch: u64,
        page_index: usize,
    ) -> Result<Page<Self::PagePayload>, Self::Error>;

    /// Assembles a complete [`Snapshot`] from validated pages.
    fn assemble_snapshot(
        &self,
        epoch: SessionEpoch,
        pages: Vec<Self::PagePayload>,
    ) -> Result<Snapshot, Self::Error>;

    /// The error of a failed snapshot read. An adapter whose errors do not say which request
    /// failed names the read here.
    fn snapshot_fault(error: Self::Error) -> BackendError {
        error.into()
    }

    /// Inspects client windows for debug and diagnostic reporting.
    fn inspect_windows(
        &self,
        request: InspectionRequest,
        rules: &WindowRuleSet,
    ) -> Result<Vec<WindowDebugInfo>, BackendError>;

    /// Inspects the compositor environment for debug and diagnostic reporting.
    fn inspect_environment(&self) -> Result<EnvironmentDebugInfo, BackendError>;
}

/// Window numbers are local to the peer that supplied this snapshot.
#[derive(Default)]
struct SnapshotWindows {
    epoch: u64,
    by_id: HashMap<WindowId, WindowInfo>,
}

struct FrameSettlement {
    epoch: u64,
    ledger: FrameRequestLedger,
}

impl FrameSettlement {
    fn new<C: BridgeMutationTransport>(client: &C) -> Self {
        let timings = client.timings();
        Self {
            epoch: client.epoch(),
            ledger: FrameRequestLedger::new(timings, timings.frame_settle)
                .with_provisional_first_read(),
        }
    }

    fn rebind(&mut self, epoch: u64) {
        if std::mem::replace(&mut self.epoch, epoch) != epoch {
            self.ledger.clear();
        }
    }
}

/// Shared session state for Wayland compositor-extension bridges.
pub struct BridgeSessionCore<C> {
    client: Mutex<C>,
    resync: ResyncTracker,
    snapshot_cache: SnapshotCache,
    next_operation: AtomicU64,
    windows: Mutex<SnapshotWindows>,
    /// The active workspace as last read or reported, which an event's off-space is judged on.
    active_workspace: AtomicU32,
    watch: SessionWatch,
    frames: Mutex<FrameSettlement>,
    frame_clock: Arc<dyn Clock>,
}

impl<C: BridgeMutationTransport> BridgeSessionCore<C> {
    /// Wraps `client` with fresh resync tracking, snapshot cache, and operation ids.
    #[must_use]
    pub fn new(client: C) -> Self {
        Self {
            frames: Mutex::new(FrameSettlement::new(&client)),
            frame_clock: client.clock(),
            client: Mutex::new(client),
            resync: ResyncTracker::default(),
            snapshot_cache: SnapshotCache::new(),
            next_operation: AtomicU64::new(OperationId::FIRST.0),
            windows: Mutex::default(),
            active_workspace: AtomicU32::new(0),
            watch: SessionWatch::default(),
        }
    }

    fn lock_client(&self) -> MutexGuard<'_, C> {
        self.client
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Runs `f` against the locked bridge client.
    pub fn with_client<T>(&self, f: impl FnOnce(&mut C) -> T) -> T {
        let mut client = self.lock_client();
        f(&mut client)
    }

    /// Allocates the next monotonic [`OperationId`].
    pub fn next_operation(&self) -> OperationId {
        OperationId(self.next_operation.fetch_add(1, Ordering::Relaxed))
    }

    /// Current [`SessionEpoch`] reported by the bridge client.
    #[must_use]
    pub fn epoch(&self) -> SessionEpoch {
        let raw = self.lock_client().epoch();
        SessionEpoch::from_raw(raw).unwrap_or(SessionEpoch::initial())
    }

    /// Event-invalidated snapshot cache.
    #[must_use]
    pub const fn snapshot_cache(&self) -> &SnapshotCache {
        &self.snapshot_cache
    }

    /// Reads a full [`Snapshot`] across bounded pages (`MAX_WINDOWS_PER_PAGE`) and marks
    /// the resync tracker ready on success.
    pub fn read_snapshot(&self) -> Result<Snapshot, BackendError> {
        let (epoch, snapshot) = {
            let mut client = self.lock_client();
            let raw_epoch = client.epoch();
            let session_epoch =
                SessionEpoch::from_raw(raw_epoch).unwrap_or(SessionEpoch::initial());
            let pages = read_pages::<C::PagePayload, C::Error>(raw_epoch, |page_index| {
                client.fetch_snapshot_page(raw_epoch, page_index)
            })
            .map_err(C::snapshot_fault)?;
            let snapshot = client
                .assemble_snapshot(session_epoch, pages)
                .map_err(C::snapshot_fault)?;
            (raw_epoch, snapshot)
        };
        self.resync.snapshot_read();
        self.active_workspace
            .store(snapshot.workspace.raw(), Ordering::Release);
        *self
            .windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = SnapshotWindows {
            epoch,
            by_id: snapshot
                .windows
                .iter()
                .map(|info| (info.window, info.clone()))
                .collect(),
        };
        Ok(snapshot)
    }

    pub(crate) fn window_with_epoch(&self, window: WindowId) -> Option<(u64, WindowInfo)> {
        let windows = self
            .windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        windows
            .by_id
            .get(&window)
            .map(|info| (windows.epoch, info.clone()))
    }
    pub(crate) fn frame_deadline(&self) -> Option<Instant> {
        self.frames
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .ledger
            .next_deadline(self.frame_clock.now())
    }

    pub(crate) fn request_geometry(
        &self,
        epoch: Option<u64>,
        window: WindowId,
        requested: Rect,
        target: Rect,
        baseline: Option<Rect>,
        dragged: bool,
    ) -> Result<OperationResult<GeometryOutcome>, BackendError> {
        self.snapshot_cache.invalidating(|| {
            let mut client = self.lock_client();
            let mut frames = self
                .frames
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            frames.rebind(client.epoch());
            let clock = &*self.frame_clock;
            let operation_id = self.next_operation();
            let sent_epoch = epoch.unwrap_or(frames.epoch);
            let same_epoch = sent_epoch == frames.epoch;
            let io = FrameIo {
                client: RefCell::new(&mut *client),
                clock,
                epoch: sent_epoch,
                next_operation: &|| operation_id,
            };
            let before = io.read(window)?.or(baseline.map(|frame| ObservedFrame {
                frame,
                extents: None,
            }));
            let mut stale;
            let ledger = if same_epoch {
                &mut frames.ledger
            } else {
                stale = FrameSettlement::new(&**io.client.borrow());
                &mut stale.ledger
            };
            ledger.set_dragged(dragged.then_some(window));
            let request = FrameRequest {
                requested,
                target,
                before,
                on_replace: OnReplace::Confirm,
            };
            let result = match submit_frame(ledger, &io, window, request, clock.now())? {
                Submission::Answered(outcome) => GeometryOutcome::confirm_with(clock, outcome),
                Submission::Unanswered(why) => why.into_result(),
                Submission::Send | Submission::Held | Submission::Pending => {
                    OperationResult::PendingConfirmation {
                        operation_id,
                        deadline: ledger.frame_deadline(window).unwrap_or_else(|| {
                            clock.now() + io.client.borrow().timings().frame_settle
                        }),
                    }
                }
            };
            Ok(result)
        })
    }

    fn settle_frames(
        &self,
        client: &mut C,
        events: &mut Vec<BackendEvent>,
    ) -> Result<(), BackendError> {
        let mut frames = self
            .frames
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if !client.link_up()
            || events
                .iter()
                .any(|event| matches!(event, BackendEvent::SessionInvalidated { .. }))
        {
            frames.ledger.clear();
            return Ok(());
        }
        frames.rebind(client.epoch());
        let clock = &*self.frame_clock;
        let now = clock.now();
        let mut signalled = Vec::new();
        for event in &*events {
            frames.ledger.on_event(event);
            if let BackendEvent::WindowFrameChanged { window, frame } = *event
                && frames.ledger.is_pending(window)
            {
                signalled.push(window);
                frames.ledger.signal_at(window, clock.trace_now());
                client.record_frame(window, frame);
            }
        }
        if signalled.is_empty() && frames.ledger.next_deadline(now).is_none_or(|due| now < due) {
            return Ok(());
        }
        let io = FrameIo {
            client: RefCell::new(client),
            clock,
            epoch: frames.epoch,
            next_operation: &|| self.next_operation(),
        };
        events.extend(
            settle_pending(&mut frames.ledger, &io, &io, &Signal, &signalled, now)?
                .into_iter()
                .map(|outcome| {
                    BackendEvent::GeometryReconciled(
                        outcome.with_times(outcome.signalled_at, Some(clock.trace_now())),
                    )
                }),
        );
        Ok(())
    }

    /// Drains the client's pending events through [`ResyncTracker::drained`], led by
    /// `SessionRestarted` when the peer opened a new epoch since the last drain without a lost
    /// link announced in between, and followed by the loss of the link to the peer when this
    /// drain is the first to find it down.
    pub fn drain_events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        let mut client = self.lock_client();
        let drained = client.drain_events()?;
        let raw_epoch = client.epoch();
        let epoch = SessionEpoch::from_raw(raw_epoch).unwrap_or(SessionEpoch::initial());
        let restarted = self.watch.drained(raw_epoch);
        let mut fresh: Vec<BackendEvent> = restarted
            .map(|reason| BackendEvent::SessionInvalidated { epoch, reason })
            .into_iter()
            .collect();
        fresh.extend(drained);
        self.judge_off_space(&mut fresh);
        self.settle_frames(&mut client, &mut fresh)?;
        let mut events = self.resync.drained(epoch, fresh);
        if client.link_up() {
            self.watch.restore();
        } else {
            events.extend(self.link_loss_events(epoch));
        }
        Ok(events)
    }

    /// Judges the off-space fact of each state event, which no compositor sends, from the
    /// window's membership in the last snapshot and the active workspace at that event.
    fn judge_off_space(&self, events: &mut [BackendEvent]) {
        let windows = self
            .windows
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for event in events {
            match event {
                BackendEvent::WorkspaceChanged(workspace) => self
                    .active_workspace
                    .store(workspace.raw(), Ordering::Release),
                BackendEvent::WindowStateChanged { window, state } => {
                    if let Some(info) = windows.by_id.get(window) {
                        state.off_space = off_space(
                            &info.membership,
                            WorkspaceId::new(self.active_workspace.load(Ordering::Acquire)),
                        );
                    }
                }
                _ => {}
            }
        }
    }

    /// The `IntegrationLost` invalidation of a lost link at `epoch`, through
    /// [`ResyncTracker::drained`], or nothing when this loss was already announced: the drain
    /// and a redialing tick never both announce the same loss.
    pub fn announce_link_loss(&self, epoch: SessionEpoch) -> Vec<BackendEvent> {
        self.frames
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .ledger
            .clear();
        self.link_loss_events(epoch)
    }

    fn link_loss_events(&self, epoch: SessionEpoch) -> Vec<BackendEvent> {
        let Some(reason) = self.watch.lose() else {
            return Vec::new();
        };
        self.resync.drained(
            epoch,
            vec![BackendEvent::SessionInvalidated { epoch, reason }],
        )
    }

    /// Records that the link is up again, so its next loss is announced.
    pub fn link_restored(&self) {
        self.watch.restore();
    }

    /// Runs one tick: drains events through [`ResyncTracker::drained`], and reuses the cached
    /// snapshot when only transient events arrived.
    pub fn tick(&self) -> Result<BackendTick, BackendError> {
        self.snapshot_cache
            .tick_with(|| self.drain_events(), || self.read_snapshot())
    }

    /// Submits a mutating request while invalidating the snapshot cache around the round-trip.
    pub fn submit_mutation<T>(
        &self,
        send: impl FnOnce(&mut C, u64, OperationId) -> Result<OperationResult<T>, C::Error>,
    ) -> Result<OperationResult<T>, BackendError> {
        self.snapshot_cache.invalidating(|| {
            let mut client = self.lock_client();
            let epoch = client.epoch();
            send(&mut client, epoch, self.next_operation()).map_err(Into::into)
        })
    }
}

impl<C: BridgeMutationTransport> InspectionFacet for BridgeSessionCore<C> {
    fn windows(
        &self,
        request: InspectionRequest,
        rules: &WindowRuleSet,
    ) -> Result<Vec<WindowDebugInfo>, BackendError> {
        self.lock_client().inspect_windows(request, rules)
    }

    fn apps(
        &self,
        scope: InspectionScope,
        rules: &WindowRuleSet,
    ) -> Result<Vec<AppDebugInfo>, BackendError> {
        let windows = self.windows(
            InspectionRequest {
                scope,
                titles: TitleVisibility::Redacted,
            },
            rules,
        )?;
        Ok(group_apps(
            windows
                .iter()
                .map(|w| (w.id, w.app_name.as_str(), w.app_name.as_str())),
        ))
    }

    fn environment(&self) -> Result<EnvironmentDebugInfo, BackendError> {
        self.lock_client().inspect_environment()
    }
}

/// Clears drag state at the exact point where the stream lost an event.
pub fn bridge_event<E>(
    slot: tessera_backend::Slot<E>,
    epoch: SessionEpoch,
    held: &mut tessera_backend::HeldDrags,
    out: &mut Vec<BackendEvent>,
) -> Option<E> {
    match slot {
        tessera_backend::Slot::Event(event) => Some(event),
        tessera_backend::Slot::Lost { .. } => {
            held.clear();
            out.push(BackendEvent::SessionInvalidated {
                epoch,
                reason: SessionInvalidation::EventLoss,
            });
            None
        }
    }
}
