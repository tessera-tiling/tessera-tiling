// SPDX-License-Identifier: GPL-3.0-or-later
//! Shared session core for Wayland compositor-extension bridges.
//!
//! Unifies paged snapshot reads (`MAX_WINDOWS_PER_PAGE`), `SessionEpoch` mapping,
//! `ResyncTracker` gating, `SnapshotCache` reuse/invalidation, and `InspectionFacet`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};

use crate::{IpcFault, Page, read_pages};
use tessera_backend::facets::off_space;
use tessera_backend::link::IdentityWatch;
use tessera_backend::{
    AppDebugInfo, BackendError, BackendEvent, BackendTick, EnvironmentDebugInfo, InspectionFacet,
    InspectionRequest, InspectionScope, OperationId, OperationResult, ResyncTracker,
    SessionInvalidation, Snapshot, SnapshotCache, TitleVisibility, WindowDebugInfo, WindowId,
    WindowInfo,
};
use tessera_core::inspection::group_apps;
use tessera_core::{SessionEpoch, WindowRuleSet, WorkspaceId};

/// Classifies bridge faults. The adapter supplies the identity of the missing peer.
pub fn fault_error(
    context: &'static str,
    fault: IpcFault,
    gone: impl FnOnce() -> BackendError,
) -> BackendError {
    match fault {
        IpcFault::Disconnected => gone(),
        IpcFault::StaleEpoch { .. }
        | IpcFault::SequenceGap { .. }
        | IpcFault::ResnapshotRequired => BackendError::fault(
            tessera_backend::BackendOperation::WindowObserve,
            tessera_backend::FaultKind::StaleState,
            fault.to_string(),
        ),
        IpcFault::Serialization(detail) => BackendError::malformed(context, detail),
        IpcFault::IncompatibleVersion { .. }
        | IpcFault::FrameTooLarge { .. }
        | IpcFault::PageTooLarge { .. }
        | IpcFault::TooManyPages { .. } => BackendError::malformed(context, fault.to_string()),
    }
}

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

/// Shared session state for Wayland compositor-extension bridges.
pub struct BridgeSessionCore<C> {
    client: Mutex<C>,
    resync: ResyncTracker,
    snapshot_cache: SnapshotCache,
    next_operation: AtomicU64,
    windows: Mutex<SnapshotWindows>,
    /// The active workspace as last read or reported, which an event's off-space is judged on.
    active_workspace: AtomicU32,
    link_lost: AtomicBool,
    /// The client epoch of the last drain: another one is a restarted peer session.
    drained_epochs: Mutex<IdentityWatch<u64>>,
    /// Set when a link loss is announced, until a drain finds the next epoch: the loss already
    /// told the app the session ended, so that epoch is not announced as a restart too.
    loss_announced: AtomicBool,
}

impl<C: CompositorBridgeClient> BridgeSessionCore<C> {
    /// Wraps `client` with fresh resync tracking, snapshot cache, and operation ids.
    #[must_use]
    pub fn new(client: C) -> Self {
        Self {
            client: Mutex::new(client),
            resync: ResyncTracker::default(),
            snapshot_cache: SnapshotCache::new(),
            next_operation: AtomicU64::new(OperationId::FIRST.0),
            windows: Mutex::default(),
            active_workspace: AtomicU32::new(0),
            link_lost: AtomicBool::new(false),
            drained_epochs: Mutex::new(IdentityWatch::new()),
            loss_announced: AtomicBool::new(false),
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

    /// Resync tracker gating mutations after invalidation or sequence gaps.
    #[must_use]
    pub const fn resync(&self) -> &ResyncTracker {
        &self.resync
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

    /// What the last snapshot read of `window`.
    #[must_use]
    pub fn window(&self, window: WindowId) -> Option<WindowInfo> {
        self.window_with_epoch(window).map(|(_, info)| info)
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

    /// Drains the client's pending events through [`ResyncTracker::drained`], led by
    /// `SessionRestarted` when the peer opened a new epoch since the last drain without a lost
    /// link announced in between, and followed by the loss of the link to the peer when this
    /// drain is the first to find it down.
    pub fn drain_events(&self) -> Result<Vec<BackendEvent>, BackendError> {
        let mut client = self.lock_client();
        let raw_epoch = client.epoch();
        let epoch = SessionEpoch::from_raw(raw_epoch).unwrap_or(SessionEpoch::initial());
        let drained = client.drain_events()?;
        let restarted = self
            .drained_epochs
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .observe(raw_epoch)
            .filter(|_| !self.loss_announced.swap(false, Ordering::AcqRel));
        let mut fresh: Vec<BackendEvent> = restarted
            .map(|reason| BackendEvent::SessionInvalidated { epoch, reason })
            .into_iter()
            .collect();
        fresh.extend(drained);
        self.judge_off_space(&mut fresh);
        let mut events = self.resync.drained(epoch, fresh);
        if client.link_up() {
            self.link_lost.store(false, Ordering::Release);
        } else {
            events.extend(self.announce_link_loss(epoch));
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
        if self.link_lost.swap(true, Ordering::AcqRel) {
            return Vec::new();
        }
        self.loss_announced.store(true, Ordering::Release);
        self.resync.drained(
            epoch,
            vec![BackendEvent::SessionInvalidated {
                epoch,
                reason: SessionInvalidation::IntegrationLost,
            }],
        )
    }

    /// Records that the link is up again, so its next loss is announced.
    pub fn link_restored(&self) {
        self.link_lost.store(false, Ordering::Release);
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

impl<C: CompositorBridgeClient> InspectionFacet for BridgeSessionCore<C> {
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
