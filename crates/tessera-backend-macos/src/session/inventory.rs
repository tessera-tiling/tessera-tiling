// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_core::observed::WindowMembership;
use tessera_core::ops::{IDLE_SNAPSHOT_INTERVAL, STALE_HOLD_LIMIT};

/// What one read of the window list gave: the windows, whether it listed no other app at all,
/// and every window the client knew then ([`AxClient::tracked_windows`]).
type ReadWindows = (Arc<Vec<AxWindowSnapshot>>, bool, Option<Vec<WindowId>>);

/// One finished read of the window list, and the invalidation and membership generations it
/// started at.
pub(super) struct InventoryRead {
    pub(super) generation: u64,
    pub(super) membership: u64,
    pub(super) windows: Result<ReadWindows, BackendError>,
}

impl InventoryRead {
    /// The read that a session starts from.
    pub(super) fn first(client: &impl AxClient, windows: Arc<Vec<AxWindowSnapshot>>) -> Self {
        Self {
            generation: 0,
            membership: 0,
            windows: Ok((
                windows,
                client.foreign_windows_unreadable(),
                client.tracked_windows(),
            )),
        }
    }
}

#[derive(Default)]
pub(super) struct RefreshState {
    pub(super) wanted: bool,
    pub(super) reading: bool,
    pub(super) stop: bool,
    pub(super) done: Option<InventoryRead>,
}

/// The hand-off between the notification sink, the tick and the inventory worker.
#[derive(Default)]
pub(super) struct InventoryRefresh {
    pub(super) state: Mutex<RefreshState>,
    pub(super) wake: Condvar,
    /// Signalled when a finished read lands in `done`.
    pub(super) published: Condvar,
}

impl InventoryRefresh {
    pub(super) fn lock(&self) -> MutexGuard<'_, RefreshState> {
        lock(&self.state)
    }

    /// Asks for a read; any number of requests before the worker starts one are a single read.
    pub(super) fn request(&self) {
        let mut state = self.lock();
        if !state.wanted {
            state.wanted = true;
            self.wake.notify_one();
        }
    }

    /// Asks for a read unless one is running, queued or waiting to be published.
    pub(super) fn request_if_idle(&self) {
        let mut state = self.lock();
        if !state.wanted && !state.reading && state.done.is_none() {
            state.wanted = true;
            self.wake.notify_one();
        }
    }

    pub(super) fn publish(&self, read: InventoryRead) {
        self.lock().done = Some(read);
        self.published.notify_all();
    }

    pub(super) fn take(&self) -> Option<InventoryRead> {
        self.lock().done.take()
    }
}

/// Stops the worker when the session goes; the worker is not joined, so a slow AX read
/// never blocks the drop.
pub(crate) struct InventoryHandle(pub(super) Arc<InventoryRefresh>);

impl Drop for InventoryHandle {
    fn drop(&mut self) {
        self.0.lock().stop = true;
        self.0.wake.notify_one();
    }
}

/// Starts the one worker that reads the window list; `None` when the thread cannot start.
pub(super) fn spawn_inventory_worker<C: AxClient + 'static>(
    client: Arc<C>,
    clock: Arc<dyn Clock>,
    events: Arc<RwLock<EventState>>,
    refresh: Arc<InventoryRefresh>,
    #[cfg(unix)] wake: Option<tessera_backend::WakeSender>,
) -> Option<InventoryHandle> {
    let shared = refresh.clone();
    std::thread::Builder::new()
        .name("tessera-ax-inventory".to_owned())
        .spawn(move || {
            // The first list of a process takes 10 to 18 ms, later ones under 1 ms: pay it here,
            // not on the tick that first resolves a hover.
            client.screen_windows();
            loop {
                {
                    let mut state = refresh.lock();
                    while !state.wanted && !state.stop {
                        state = crate::error::recover(refresh.wake.wait(state));
                    }
                    if state.stop {
                        return;
                    }
                    state.wanted = false;
                    state.reading = true;
                }
                let (generation, membership, inactive) = {
                    let state = read(&events);
                    (
                        state.inventory_generation,
                        state.membership_generation,
                        state.inactive,
                    )
                };
                // No AX read while the login session is in the background or the grant is
                // gone; the notification that ends either asks again.
                if inactive || !client.is_process_trusted() {
                    refresh.lock().reading = false;
                    continue;
                }
                let result = client
                    .windows()
                    .map(|windows| {
                        (
                            Arc::new(windows),
                            client.foreign_windows_unreadable(),
                            client.tracked_windows(),
                        )
                    })
                    .map_err(|error| {
                        map_ax_error_to_backend_error(
                            error,
                            BackendOperation::WindowEnumerate,
                            "windows",
                        )
                    });
                // An empty list is never cached: it is cheap to re-read, and an app whose
                // windows opened before its observer attached has not notified yet. A
                // notification during the read must not make it the next caller's cache.
                if let Ok((windows, ..)) = &result
                    && !windows.is_empty()
                {
                    let mut state = write(&events);
                    if state.inventory_generation == generation {
                        state.observed_windows = Some((clock.now(), Arc::clone(windows)));
                        state.last_windows = Some(Arc::clone(windows));
                    }
                }
                {
                    let mut state = refresh.lock();
                    state.reading = false;
                    state.done = Some(InventoryRead {
                        generation,
                        membership,
                        windows: result,
                    });
                    refresh.published.notify_all();
                    // Under the lock: whoever sees the worker idle sees the byte written.
                    #[cfg(unix)]
                    if let Some(wake) = &wake {
                        wake.wake();
                    }
                }
            }
        })
        .ok()?;
    Some(InventoryHandle(shared))
}

/// How long each window has been unreadable, and which ones the hold was already released for.
#[derive(Default)]
pub(crate) struct StaleWatch {
    pub(super) since: HashMap<WindowId, Instant>,
    pub(super) released: HashSet<WindowId>,
}

impl StaleWatch {
    /// The windows of `stale` still worth holding at `now`. A window that stops being stale
    /// (read recovered, or gone) forgets its count; one past the limit is released.
    pub(super) fn held(&mut self, stale: HashSet<WindowId>, now: Instant) -> HashSet<WindowId> {
        self.since.retain(|id, _| stale.contains(id));
        self.released.retain(|id| stale.contains(id));
        stale
            .into_iter()
            .filter(|id| {
                let since = *self.since.entry(*id).or_insert(now);
                let holds = now.saturating_duration_since(since) < STALE_HOLD_LIMIT;
                if !holds {
                    self.released.insert(*id);
                }
                holds
            })
            .collect()
    }

    /// The windows released and still unreadable, in id order.
    pub(super) fn released(&self) -> Vec<WindowId> {
        let mut released: Vec<WindowId> = self.released.iter().copied().collect();
        released.sort_unstable();
        released
    }
}

/// Whether an inventory read may reuse a cached observed window list or must query AX directly.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum InventoryReuse {
    /// Query Accessibility directly (healing missed notifications).
    Fresh,
    /// Reuse a recent observed inventory, or serve the worker's last inventory and request a refresh.
    ReuseObserved,
}

impl<C: AxClient> MacOsAxSession<C> {
    /// The stale windows still held at the clock's now; counts and releases as a side effect.
    pub(super) fn held_stale(&self) -> HashSet<WindowId> {
        lock(&self.stale_watch).held(self.client.stale_windows(), self.clock.now())
    }

    /// Blocks until a finished inventory read waits for the next tick, or `deadline` passes;
    /// whether one waits. Lets a test wait on the worker without sleeping.
    pub fn wait_inventory(&self, deadline: Instant) -> bool {
        let Some(inventory) = &self.inventory else {
            return false;
        };
        let refresh = &inventory.0;
        let mut state = refresh.lock();
        while state.done.is_none() {
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            state = crate::error::recover(refresh.published.wait_timeout(state, left)).0;
        }
        true
    }

    /// Blocks until the inventory worker has no read queued or running, or `deadline` passes;
    /// whether it is idle. Its wake byte is written by then.
    pub fn wait_inventory_idle(&self, deadline: Instant) -> bool {
        let Some(inventory) = &self.inventory else {
            return true;
        };
        loop {
            {
                let state = inventory.0.lock();
                if !state.wanted && !state.reading {
                    return true;
                }
            }
            if Instant::now() >= deadline {
                return false;
            }
            std::thread::yield_now();
        }
    }

    /// Whether the idle heartbeat owes a snapshot: none was read yet, or the last is old.
    pub(super) fn snapshot_due(&self) -> bool {
        lock(&self.last_snapshot).is_none_or(|at| {
            self.clock.now().saturating_duration_since(at) >= IDLE_SNAPSHOT_INTERVAL
        })
    }

    /// Builds a full session snapshot from current Accessibility windows and displays.
    pub fn build_snapshot(&self) -> Result<Snapshot, BackendError> {
        self.build_snapshot_with(self.client.is_process_trusted())
    }

    /// Inspection reuses the observed inventory; snapshots still read AX to heal missed events.
    ///
    /// With the inventory worker running, a reusing read never enumerates on the calling
    /// thread (the AppKit main thread, for Preferences): it serves the newest inventory any
    /// read produced, however old, and asks the worker for a fresh one. Before the first
    /// read lands that is no windows at all.
    pub(super) fn read_windows(
        &self,
        operation: BackendOperation,
        reuse: InventoryReuse,
    ) -> Result<Arc<Vec<AxWindowSnapshot>>, BackendError> {
        let reuse_observed = matches!(reuse, InventoryReuse::ReuseObserved);
        let generation = {
            let state = read(&self.events);
            if reuse_observed
                && self.observation.is_some()
                && let Some((at, windows)) = &state.observed_windows
                && self.clock.now().saturating_duration_since(*at) < IDLE_SNAPSHOT_INTERVAL
            {
                return Ok(Arc::clone(windows));
            }
            if reuse_observed && let Some(inventory) = &self.inventory {
                inventory.0.request();
                return Ok(state.last_windows.clone().unwrap_or_default());
            }
            state.inventory_generation
        };
        let windows = self
            .client
            .windows()
            .map_err(|error| map_ax_error_to_backend_error(error, operation, "windows"))?;
        let windows = Arc::new(windows);
        // An empty list is never cached: it is cheap to re-read, and an app whose windows
        // opened before its observer attached has not notified yet.
        if self.observation.is_some() && !windows.is_empty() {
            let mut state = write(&self.events);
            // A notification during AX IPC must not make this read the next caller's cache.
            if state.inventory_generation == generation {
                state.observed_windows = Some((self.clock.now(), Arc::clone(&windows)));
                state.last_windows = Some(Arc::clone(&windows));
            }
        }
        Ok(windows)
    }

    /// `build_snapshot` at a trust reading the caller took, so a poll that also diffs judges
    /// the list and the diff by the same reading.
    pub(super) fn build_snapshot_with(&self, trusted: bool) -> Result<Snapshot, BackendError> {
        self.build_snapshot_reusing(trusted, InventoryReuse::Fresh)
    }

    pub(super) fn build_snapshot_reusing(
        &self,
        trusted: bool,
        reuse: InventoryReuse,
    ) -> Result<Snapshot, BackendError> {
        let displays = self.read_displays()?;
        // Without trust the windows are unreadable, and a revoked grant must not leave
        // a stale inventory behind: the snapshot is the displays alone.
        let windows = if trusted {
            self.read_windows(BackendOperation::WindowEnumerate, reuse)?
        } else {
            write(&self.events).drop_inventory();
            Arc::new(Vec::new())
        };
        self.window_lists_unreadable.store(
            trusted && self.client.foreign_windows_unreadable(),
            Ordering::Relaxed,
        );
        // Only a read made now says which windows are gone: a remembered list is older than the
        // newest window, and without the grant nothing is listed.
        let tracked = (trusted && reuse == InventoryReuse::Fresh)
            .then(|| self.client.tracked_windows())
            .flatten();
        self.assemble_snapshot(displays, &windows, tracked)
    }

    pub(super) fn assemble_snapshot(
        &self,
        displays: Vec<AxDisplaySnapshot>,
        windows: &[AxWindowSnapshot],
        tracked: Option<Vec<WindowId>>,
    ) -> Result<Snapshot, BackendError> {
        let primary_display = displays
            .iter()
            .find(|d| d.primary)
            .or_else(|| displays.first());
        // No active display (login, display sleep, clamshell) is a session state to wait out
        // until `OutputsChanged`, not a malformed reply; a stand-in 1920x1080 screen would
        // read like a monitor.
        let screen = primary_display
            .map(|d| d.full_area)
            .ok_or(BackendError::NoInventory)?;

        let outputs: Vec<OutputInfo> = displays.into_iter().map(output_info).collect();

        let mut active_window = None;
        let mut window_infos = Vec::new();
        let default_workspace = WorkspaceId::SINGLE;

        *write(&self.metadata) = windows
            .iter()
            .map(|w| (w.window_id, window_metadata_of(w, windows)))
            .collect();
        if self.observation.is_some() {
            // A window the notifications only announced has no frame yet: it still counts for
            // the press hit-test (`last` is kept in observed mode only, like `inventory`).
            let mut state = write(&self.events);
            for w in windows.iter() {
                state.last.entry(w.window_id).or_insert(w.frame);
            }
        }
        // The inventory lists every observed window, managed or not (a modal the core
        // verdict leaves unmanaged is still listed); the verdict decides tiling, not listing.
        for win in windows.iter() {
            if win.focused {
                active_window = Some(win.window_id);
            }
            let info = WindowInfo {
                window: win.window_id,
                frame: win.frame,
                client: win.frame,
                extents: None,
                state: AxWindowState::from(win).into(),
                membership: WindowMembership::One(default_workspace),
                output: if win.fullscreen {
                    tessera_backend::fullscreen_output_for_frame(win.frame, &outputs)
                } else {
                    tessera_backend::facets::assign_output(win.frame, &outputs, None)
                },
            };
            window_infos.push(info);
        }

        let mut snapshot = Snapshot {
            screen,
            active_window,
            windows: window_infos,
            workspace: default_workspace,
            workspaces: vec![default_workspace],
            // No name of its own: tessera-ui picks the numbered label.
            elsewhere: tessera_core::observed::Observed::Unknown(
                tessera_core::observed::Unobserved::Unread,
            ),
            workspace_names: vec![String::new()],
            workspace_keys: Vec::new(),
            outputs,
        };
        snapshot.set_elsewhere(tracked);
        Ok(snapshot)
    }

    /// Bookkeeping of one complete inventory read: the pipeline's resync and the heartbeat clock.
    pub(super) fn note_read(&self) {
        self.pipeline.snapshot_read();
        *lock(&self.last_snapshot) = Some(self.clock.now());
    }

    /// One observed tick: publishes the inventory the worker finished since the last tick and
    /// asks for another when an event or the heartbeat owes one. The window list is never
    /// enumerated here; displays (`NSScreen`) still are read on this thread, and so are
    /// the AX reads of other paths (see `tick`).
    pub(super) fn inventory_tick(
        &self,
        events: Vec<BackendEvent>,
        inventory: &InventoryRefresh,
    ) -> BackendTick {
        if read(&self.events).inactive {
            return BackendTick {
                events,
                snapshot: None,
                no_inventory: false,
                failures: Vec::new(),
            };
        }
        // A list read before a window appeared or went is withheld: the read that follows
        // that notification is already on its way, and a snapshot listing a dead window
        // would make the app act on it. Taken before the generation is read, so a
        // notification between the two withholds the list instead of publishing it.
        let finished = inventory.take();
        let (generation, membership) = {
            let state = read(&self.events);
            (state.inventory_generation, state.membership_generation)
        };
        // A read that started after the newest notification already covers the events of
        // this tick: asking again would read twice for one event.
        let covered = finished
            .as_ref()
            .is_some_and(|finished| finished.generation == generation);
        let snapshot = finished
            .filter(|finished| finished.windows.is_err() || finished.membership == membership)
            .map(|finished| {
                let (windows, unreadable, tracked) = finished.windows?;
                let displays = self.read_displays()?;
                self.window_lists_unreadable
                    .store(unreadable, Ordering::Relaxed);
                let snapshot = self.assemble_snapshot(displays, &windows, tracked)?;
                self.note_read();
                Ok(snapshot)
            });
        if (!events.is_empty() && !covered) || self.snapshot_due() {
            inventory.request_if_idle();
        }
        match snapshot {
            Some(read) => BackendTick::from_read(events, read),
            None => BackendTick {
                events,
                snapshot: None,
                no_inventory: false,
                failures: Vec::new(),
            },
        }
    }
}
