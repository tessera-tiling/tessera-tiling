// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

pub(crate) struct EventState {
    /// The session's pipeline (also `MacOsAxSession::pipeline`): events enter and leave through it.
    pub(super) queue: Arc<EventPipeline>,
    /// Observed mode only (like `inventory` in poll mode): the frame each window last had,
    /// for the press hit-test. Poll mode never fills it.
    pub(super) last: HashMap<WindowId, Rect>,
    /// Poll mode only: the inventory the previous poll diffed against.
    pub(super) inventory: HashMap<WindowId, WindowInfo>,
    /// Poll mode only: the titles of `inventory`, which `WindowInfo` does not carry.
    pub(super) titles: HashMap<WindowId, String>,
    /// Raw inventory shared by snapshots and inspection while notifications leave it unchanged.
    pub(super) observed_windows: Option<(Instant, Arc<Vec<AxWindowSnapshot>>)>,
    /// The newest inventory any read produced. Unlike `observed_windows` a notification does
    /// not clear it: what inspection serves while the worker reads the next one.
    pub(super) last_windows: Option<Arc<Vec<AxWindowSnapshot>>>,
    pub(super) inventory_generation: u64,
    /// Bumped by the notifications that change which windows exist; an inventory read before
    /// one is not published.
    pub(super) membership_generation: u64,
    /// The frame requests in flight, their refusals and the outcomes not yet delivered.
    pub(crate) frames: FrameRequestLedger,
    /// The frame AX reported for a window with a request in flight, when it is the one asked
    /// for: the signal that settles the request at the next confirmation round.
    pub(super) arrived: HashMap<WindowId, Rect>,
    /// The pointer drag being followed, from the mouse-down to the end of the drag.
    pub(super) drag: DragTracker,
    /// The monitor sends exactly one synchronous down per numbered request,
    /// including presses with no readable point (which have no answer).
    pub(super) press_number: u64,
    /// What the pointer rests on, for `PointerEntered`.
    pub(super) hover: super::hover::HoverTracker<ScreenWindow>,
    /// The window under the resting pointer that the inventory beside it did not list: a newer
    /// inventory decides.
    pub(super) hover_unlisted: Option<(ScreenWindow, Option<Arc<Vec<AxWindowSnapshot>>>)>,
    /// The login session is in the background (fast user switch): no Accessibility access.
    pub(super) inactive: bool,
}

impl EventState {
    pub(super) fn invalidate_inventory(&mut self) {
        self.observed_windows = None;
        self.inventory_generation = self.inventory_generation.wrapping_add(1);
    }

    /// A revoked grant leaves no inventory behind, not even the one served while stale.
    pub(super) fn drop_inventory(&mut self) {
        self.invalidate_inventory();
        self.last_windows = None;
    }

    /// Turns one platform notification into queued events; the queue bounds the backlog.
    pub(super) fn apply(&mut self, notification: AxNotification, now: Instant) {
        if !matches!(
            notification,
            AxNotification::LeftButtonDown(_)
                | AxNotification::LeftButtonDownOn(..)
                | AxNotification::PressTarget(..)
                | AxNotification::LeftButtonUp
        ) {
            self.invalidate_inventory();
        }
        if matches!(
            notification,
            AxNotification::WindowCreated(_)
                | AxNotification::WindowDestroyed(_)
                | AxNotification::ApplicationsChanged
                | AxNotification::SpaceChanged
                | AxNotification::Awake
                | AxNotification::SessionActive(_)
                | AxNotification::DisplaysReconfigured
        ) {
            self.membership_generation = self.membership_generation.wrapping_add(1);
        }
        match notification {
            AxNotification::WindowCreated(id) => {
                self.queue.push(BackendEvent::WindowAppeared(id));
            }
            AxNotification::WindowDestroyed(id) => {
                self.last.remove(&id);
                self.frames.forget(id);
                self.arrived.remove(&id);
                self.queue.push(BackendEvent::WindowDisappeared(id));
            }
            AxNotification::WindowMoved(id, frame) | AxNotification::WindowResized(id, frame) => {
                let previous = self.last.insert(id, frame);
                // The window reached the frame a pending write asked for: that settles it.
                if self.frames.is_pending(id) && self.frames.is_own_frame(id, frame) {
                    self.arrived.insert(id, frame);
                }
                if previous != Some(frame) {
                    // Every step of a frame write is its own, the intermediate ones included.
                    if !self.frames.is_own_change(id, frame, now) {
                        self.drag.external_change(id, previous, frame);
                    }
                    self.queue
                        .push(BackendEvent::WindowFrameChanged { window: id, frame });
                }
            }
            AxNotification::FocusedWindowChanged(id) => {
                self.queue.push(BackendEvent::ActiveWindowChanged(id));
            }
            AxNotification::DisplaysReconfigured => {
                self.queue.push(BackendEvent::OutputsChanged);
            }
            AxNotification::WindowStateChanged(window, state) => {
                self.queue.push(BackendEvent::WindowStateChanged {
                    window,
                    state: state.into(),
                });
            }
            AxNotification::WindowMetadataChanged(id) => {
                self.queue.push(BackendEvent::WindowMetadataChanged(id));
            }
            // The inventory read the sink asks for reports the windows; there is no event of its own.
            AxNotification::ApplicationsChanged => {}
            // Spaces have no public API: one virtual workspace, so a Space switch is
            // reported as a change of it, which re-reads and re-tiles what is visible.
            AxNotification::SpaceChanged => {
                self.queue
                    .push(BackendEvent::WorkspaceChanged(WorkspaceId::SINGLE));
            }
            // A wake or a returning session (fast user switch) may have moved displays and
            // windows and ran other code meanwhile: a restarted session with a new epoch, so
            // nothing mutates before the snapshot the pipeline owes.
            AxNotification::Awake => self.queue.restart(),
            AxNotification::SessionActive(active) => {
                let returning = active && self.inactive;
                self.inactive = !active;
                if returning {
                    self.queue.restart();
                } else if active {
                    self.queue.push(BackendEvent::OutputsChanged);
                }
            }
            AxNotification::LeftButtonDown(point) => {
                self.press_number = self.press_number.wrapping_add(1);
                self.drag.press(point, &self.last);
            }
            AxNotification::PressTarget(press, window) => {
                if press == self.press_number {
                    self.drag.confirm_click_target(window, now);
                }
            }
            AxNotification::LeftButtonDownOn(window, point) => {
                self.drag.press_on(Some(point), &self.last, Some(window));
            }
            AxNotification::LeftButtonUp => self.drag.release(),
        }
    }
}

/// What [`MacOsAxSession::advance_with`] does with queued events when a poll snapshot read fails.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum QueueOnError {
    /// Drain queued events even when the snapshot read fails.
    Drain,
    /// Leave queued events untouched and return none when the snapshot read fails.
    Keep,
}

impl<C: AxClient> MacOsAxSession<C> {
    /// One confirmation round over the frame requests in flight: the windows AX reported at
    /// their target, and those past the settle deadline, are read and settled. Every outcome
    /// is published as [`BackendEvent::GeometryReconciled`], except the last one of `own`, which
    /// is returned to the request that waits for it.
    pub(super) fn settle_frames(
        &self,
        state: &mut EventState,
        own: Option<WindowId>,
    ) -> Option<GeometryOutcome> {
        let signalled: Vec<WindowId> = state.arrived.keys().copied().collect();
        let arrived = std::mem::take(&mut state.arrived);
        // macOS reports no decoration extents, so no request is ever held for a release.
        let transport = crate::contracts::AxFrameWrite::new(self.client.as_ref(), true);
        let reader = crate::contracts::AxFrameRead {
            client: self.client.as_ref(),
            arrived: &arrived,
        };
        let outcomes = match settle_pending(
            &mut state.frames,
            &transport,
            &reader,
            &Signal,
            &signalled,
            self.clock.now(),
        ) {
            Ok(outcomes) => outcomes,
            Err(error) => {
                tessera_backend::trace::log_event_detail(
                    crate::adapter::MACOS_SLUG,
                    &format_args!("geometry confirmation read failed error={error}"),
                );
                return None;
            }
        };
        let mut answer = None;
        for outcome in outcomes {
            if Some(outcome.window) == own {
                if let Some(earlier) = answer.replace(outcome) {
                    state.queue.push(BackendEvent::GeometryReconciled(earlier));
                }
            } else {
                state.queue.push(BackendEvent::GeometryReconciled(outcome));
            }
        }
        answer
    }

    /// Reports the managed window under the pointer once the pointer has rested on it
    /// (`BackendEvent::PointerEntered` is debounced). The window server's front-to-back list
    /// decides which window is on top, so a window covered by another is never reported;
    /// a window of another app, or an unmanaged one, reports nothing. Silent while a button
    /// is down (a drag) or when the client cannot list the screen. The managed window is
    /// looked up in the newest inventory; this runs on the ticking thread and never reads one.
    pub(super) fn track_hover(&self, state: &mut EventState) {
        let Some(point) = self.client.pointer_location() else {
            return;
        };
        let now = self.clock.now();
        if state
            .hover
            .rested(point, now, || self.client.left_button_down())
        {
            let Some(order) = self.client.screen_windows() else {
                return;
            };
            let at = Point::new(point.0, point.1);
            let top = order.into_iter().find(|w| w.frame.contains_point(at));
            if state.hover.top_changed(top) {
                state.hover_unlisted = None;
                match top {
                    Some(top) => self.enter_hovered(state, top, true),
                    None => {
                        state.hover.entered(None);
                    }
                }
                return;
            }
        }
        let newer = |seen: &Option<Arc<_>>| {
            seen.as_ref().map(Arc::as_ptr) != state.last_windows.as_ref().map(Arc::as_ptr)
        };
        if state.hover.still_rests(point)
            && let Some((top, seen)) = &state.hover_unlisted
            && newer(seen)
        {
            let top = *top;
            state.hover_unlisted = None;
            self.enter_hovered(state, top, false);
        }
    }

    /// Reports the managed window at `top` as entered. When the newest inventory does not list
    /// it and `may_read`, asks the worker for a newer one and decides then: the window may have
    /// opened or changed its frame since.
    fn enter_hovered(&self, state: &mut EventState, top: ScreenWindow, may_read: bool) {
        let entered = state.last_windows.as_ref().and_then(|windows| {
            windows
                .iter()
                .find(|w| w.pid == Some(top.pid) && same_frame(w.frame, top.frame))
                .map(|w| w.window_id)
        });
        if entered.is_none()
            && may_read
            && let Some(inventory) = &self.inventory
        {
            state.hover_unlisted = Some((top, state.last_windows.clone()));
            inventory.0.request_if_idle();
            return;
        }
        if let Some(window) = state.hover.entered(entered) {
            state.queue.push(BackendEvent::PointerEntered(window));
        }
    }

    /// Reports what the pointer drag decides: the AX reads and the queue are this adapter's, the
    /// decisions are [`DragTracker`]'s.
    pub(super) fn track_drag(&self, state: &mut EventState) {
        let step = state.drag.poll(
            self.client.left_button_down(),
            || self.client.pointer_location(),
            &state.last,
            self.clock.now(),
        );
        let Some(step) = step else {
            return;
        };
        let event = match step {
            DragStep::Clicked(window) => BackendEvent::WindowClicked(window),
            DragStep::Moving { window, frame } => BackendEvent::WindowDragged { window, frame },
            DragStep::Resizing { window, frame } => {
                BackendEvent::WindowResizedByMouse { window, frame }
            }
            DragStep::Dropped { window, at } => BackendEvent::WindowDropped {
                window,
                target: at.map_or(DropTarget::Unknown, |(x, y)| DropTarget::Position { x, y }),
            },
            DragStep::ResizeEnded { window, notified } => {
                // The notifications can trail the live resize: the frame the window has at the
                // release is the user's, and the last one notified is only the fallback.
                let frame = self
                    .client
                    .window(window)
                    .map_or(notified, |snapshot| snapshot.frame);
                state.last.insert(window, frame);
                BackendEvent::WindowResizedByMouse { window, frame }
            }
        };
        state.queue.push(event);
    }

    /// Notices a TCC grant or revocation since the last call, returning the reading
    /// this tick runs on. One probe per tick: callers must reuse the answer instead
    /// of asking the client again.
    ///
    /// Revocation updates capabilities and drops the displays cache at once
    /// ([`Self::revalidate_tcc_trust`]); either flip queues an invalidation so the
    /// controller re-opens the session. A grant needs a new session because the
    /// notification producers only start while trusted.
    pub(super) fn sync_trust(&self) -> bool {
        let trusted = self.client.is_process_trusted();
        if let Some(reason) = self.trust.changed(trusted) {
            self.revalidate_tcc_trust_with(trusted);
            *write(&self.displays_cache) = None;
            self.pipeline.invalidate(reason);
        }
        trusted
    }

    /// Revalidates TCC Accessibility trust (`AXIsProcessTrusted`) before any mutation.
    ///
    /// If TCC permission has been revoked at runtime, clears the displays cache and the
    /// inventory; the facets gate on live trust, so the served operations narrow with it.
    ///
    /// Callers that gate a mutation follow it with [`Self::tcc_trusted`].
    pub fn revalidate_tcc_trust(&self) {
        self.revalidate_tcc_trust_with(self.client.is_process_trusted());
    }

    /// [`Self::revalidate_tcc_trust`] at a trust reading the caller took, so a
    /// tick that already probed does not ask the client again.
    pub(super) fn revalidate_tcc_trust_with(&self, trusted: bool) {
        if !trusted {
            *write(&self.displays_cache) = None;
            write(&self.events).drop_inventory();
        }
    }

    /// Whether the process holds the Accessibility permission right now.
    #[must_use]
    pub fn tcc_trusted(&self) -> bool {
        self.client.is_process_trusted()
    }

    /// Drains the queued events. Poll mode also reads the inventory, once: the diff and the
    /// returned read share it. The queue drains whatever that read returns, so a queued
    /// hotkey or invalidation is never held back by an unreadable display.
    /// `None` when no read happens: untrusted, inactive, or observed.
    pub(super) fn advance(&self) -> (Vec<BackendEvent>, Option<Result<Snapshot, BackendError>>) {
        self.advance_with(QueueOnError::Drain)
    }

    /// `advance`; with [`QueueOnError::Keep`] a failed read leaves the queue untouched (and returns
    /// no events), for the caller that reports the error instead of the events.
    pub(super) fn advance_with(
        &self,
        on_error: QueueOnError,
    ) -> (Vec<BackendEvent>, Option<Result<Snapshot, BackendError>>) {
        self.end_expired_pick();
        #[cfg(unix)]
        if let Some(pipe) = &self.wake_pipe {
            pipe.drain();
        }
        let tick_trusted = self.sync_trust();
        if !tick_trusted || read(&self.events).inactive {
            // No Accessibility reads without trust or while the login session is in the
            // background; the invalidation is all there is to say.
            return (self.pipeline.drain(), None);
        }
        if self.observation.is_some() {
            let mut state = write(&self.events);
            self.track_drag(&mut state);
            self.track_hover(&mut state);
            self.settle_frames(&mut state, None);
            return (self.pipeline.drain(), None);
        }
        // One trust reading for the list and the diff: the tick reuses the reading
        // `sync_trust` took, so a mid-tick flip cannot empty the snapshot while the
        // diff still judges the old inventory. Taken before the events lock: the
        // build locks the metadata and the displays cache.
        let snapshot = self.build_snapshot_with(tick_trusted);
        if on_error == QueueOnError::Keep && snapshot.is_err() {
            return (Vec::new(), Some(snapshot));
        }
        // Titles come from the metadata the same read just stored: one inventory read per tick.
        let titles: HashMap<WindowId, String> = read(&self.metadata)
            .iter()
            .map(|(id, meta)| (*id, meta.title.clone()))
            .collect();
        let mut state = write(&self.events);
        if let (Ok(snapshot), true) = (&snapshot, tick_trusted) {
            let mut events = inventory_events(&state.inventory, &snapshot.windows);
            // `WindowInfo` carries no title: a window kept under another one is a metadata change.
            for window in &snapshot.windows {
                let id = window.window;
                let retitled = state.inventory.contains_key(&id)
                    && matches!(
                        (state.titles.get(&id), titles.get(&id)),
                        (Some(before), Some(now)) if before != now
                    );
                if retitled && !events.contains(&BackendEvent::WindowMetadataChanged(id)) {
                    events.push(BackendEvent::WindowMetadataChanged(id));
                }
            }
            for event in events {
                tessera_backend::trace::log_event_detail(
                    crate::adapter::MACOS_SLUG,
                    &format_args!("poll: inventory diff event event={:?}", event),
                );
                state.frames.on_event(&event);
                state.queue.push(event);
            }
            state.inventory = snapshot
                .windows
                .iter()
                .map(|w| (w.window, w.clone()))
                .collect();
            state.titles = titles;
            // A frame that reached a pending write's target settles it.
            for window in &snapshot.windows {
                if state.frames.is_pending(window.window)
                    && state.frames.is_own_frame(window.window, window.frame)
                {
                    state.arrived.insert(window.window, window.frame);
                }
            }
        }
        self.settle_frames(&mut state, None);
        let events = self.pipeline.drain();
        drop(state);
        if snapshot.is_ok() {
            self.note_read();
        }
        (events, Some(snapshot))
    }
}

impl<C: AxClient> PickerFacet for MacOsAxSession<C> {
    fn begin_pick(&self) -> Result<(), BackendError> {
        self.revalidate_tcc_trust();
        if !self.tcc_trusted() {
            return Err(BackendError::PermissionRequired {
                operation: BackendOperation::WindowPick,
            });
        }
        {
            let mut running = lock(&self.pick);
            if running.is_some() {
                return Ok(());
            }
            // Set before the client starts: a client may end the pick before it returns.
            *running = Some(self.clock.now() + PICK_TIMEOUT);
        }
        if let Err(error) = self.client.begin_pick(self.pick_sink()) {
            *lock(&self.pick) = None;
            return Err(map_ax_error_to_backend_error(
                error,
                BackendOperation::WindowPick,
                "begin_pick",
            ));
        }
        Ok(())
    }

    fn cancel_pick(&self) -> Result<(), BackendError> {
        let running = lock(&self.pick).is_some();
        if running {
            self.client.cancel_pick();
        }
        Ok(())
    }
}

impl<C: AxClient> MacOsAxSession<C> {
    /// What ends a pick: queue the one event and wake the loop. Runs on the thread of the click.
    pub(super) fn pick_sink(&self) -> PickSink {
        let events = self.events.clone();
        let pick = self.pick.clone();
        #[cfg(unix)]
        let wake = self.hotkey_wake.clone();
        Arc::new(move |picked| {
            *lock(&pick) = None;
            write(&events).queue.push(match picked {
                Some(window) => BackendEvent::WindowPicked { window },
                None => BackendEvent::PickCancelled,
            });
            #[cfg(unix)]
            if let Some(wake) = &wake {
                wake.wake();
            }
        })
    }

    /// Ends the running pick when its deadline passed.
    pub(super) fn end_expired_pick(&self) {
        let expired = lock(&self.pick).is_some_and(|deadline| self.clock.now() >= deadline);
        if expired {
            self.client.cancel_pick();
        }
    }
}
