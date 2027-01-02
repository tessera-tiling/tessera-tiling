// SPDX-License-Identifier: GPL-3.0-or-later
//! Coalesce changes to connected displays. Layout settings and profiles take
//! effect under the hold, before window intents and the single final layout.
use super::*;
use config_store::save_due::SAVE_RETRY_DELAY;
use frame_conciliation::trace::RelayoutCause;
use observe::MonitorChange;
use tessera_config::monitor_arrangements::{self, Archive};
use tessera_core::{
    conciliation::OrderWait,
    model::{
        TopologyKey,
        arrangement::{Arrangement, Monitors},
    },
    observed::{MoveOrigin, WindowOwner, matching_frame},
    profiles::Trigger,
};

mod archive;

const QUIET: Duration = Trigger::Outputs.settle();
type Position = (OutputId, CoreWorkspaceId, Option<Rect>);

#[derive(Default)]
pub(super) struct MonitorReturn {
    /// Choices over the current profile, including monitors that are away. Never archived.
    pub(super) profile_choices: Vec<(String, tessera_core::model::ChosenOverProfile)>,
    path: Option<PathBuf>,
    data: Archive,
    slots: BTreeMap<WindowId, WindowId>,
    applications: BTreeMap<WindowId, WindowOwner>,
    waiting: BTreeSet<WindowId>,
    connected: BTreeSet<OutputId>,
    monitors: Option<Monitors>,
    topology: Option<TopologyKey>,
    pub(super) applying: bool,
    pub(super) dropped: Option<WindowId>,
    recorded: Option<Arrangement>,
    owners: BTreeMap<WindowId, OutputId>,
    /// The connected monitors that were away at some moment since the last settled set.
    returned: BTreeSet<OutputId>,
    until: Option<Instant>,
    pub(super) tick: Option<Instant>,
    candidate: Option<(Instant, Arrangement)>,
    pending: BTreeSet<WindowId>,
    moving: BTreeSet<WindowId>,
    refused: BTreeMap<WindowId, Position>,
    excluded: BTreeSet<WindowId>,
    dirty: bool,
    save_failed: bool,
    disabled: bool,
}

fn position(w: &Window) -> Position {
    (
        w.observed.output,
        w.observed.membership.workspace_or(CoreWorkspaceId::SINGLE),
        w.observed.frame,
    )
}

impl MonitorReturn {
    pub(super) fn held(&self) -> bool {
        self.until.is_some()
    }
    /// Whether the desktop itself may still move `window`: monitors came or went a moment ago, or
    /// their return is putting the window back.
    pub(super) fn settling(&self, window: WindowId) -> bool {
        self.held() || self.moving.contains(&window)
    }
    pub(super) fn wait_deadline(&self) -> Option<Instant> {
        self.until.filter(|_| self.monitors.is_some())
    }
    pub(super) fn deadline(&self) -> Option<Instant> {
        self.until
            .filter(|_| self.monitors.is_some())
            .or_else(|| self.candidate.as_ref().map(|(time, _)| *time))
    }
    /// `every`: a window the session never listed is closed, not only out of sight.
    fn bind(&mut self, state: &Session, snapshot: &tessera_backend::Snapshot, every: bool) {
        if let Some(elsewhere) = snapshot.elsewhere.known() {
            self.slots
                .retain(|id, _| snapshot.window(*id).is_some() || elsewhere.contains(id));
            self.owners.retain(|id, _| self.slots.contains_key(id));
            if every && elsewhere.is_empty() {
                self.waiting.retain(|slot| {
                    self.data.entries.get(slot).is_some_and(|(class, last)| {
                        state.windows.values().any(|w| {
                            w.observed.identity.class.as_ref() == class
                                && w.observed.frame.is_some_and(|frame| {
                                    frame == *last || self.data.last_shown.get(slot) == Some(&frame)
                                })
                        })
                    })
                });
            }
        }
        // The archive holds only classes. Executables live as long as the binding.
        for (&id, w) in &state.windows {
            let identity = &w.observed.identity;
            if self
                .applications
                .entry(id)
                .or_default()
                .observe(&identity.class, &identity.executable)
            {
                self.slots.remove(&id);
            }
        }
        self.owners.retain(|id, _| self.slots.contains_key(id));
        self.bind_frames(state, |_, _, target| Some(*target));
        if !self.data.last_shown.is_empty() {
            self.bind_frames(state, |data, slot, _| data.last_shown.get(slot).copied());
        }
        self.drop_unused_entries();
        for (&id, w) in &state.windows {
            let Some(frame) = w.observed.frame else {
                continue;
            };
            let slot = if let Some(&slot) = self.slots.get(&id) {
                slot
            } else {
                if !state.policy.tiling_enabled || !self.make_room(snapshot) {
                    continue;
                }
                // Always the highest number, so the lowest one is the oldest entry.
                let last = self.data.entries.keys().next_back();
                let Some(slot) = last.map_or(Some(1), |slot| slot.raw().checked_add(1)) else {
                    continue;
                };
                let slot = WindowId::new(slot);
                self.bind_slot(id, slot);
                slot
            };
            let class: &str = w.observed.identity.class.as_ref();
            // A window whose name is not known at the moment keeps the last one.
            let known = self.data.entries.get(&slot).filter(|_| class.is_empty());
            let name = known.map_or(class, |(name, _)| name);
            let row = (name.to_owned(), frame);
            if self.data.entries.get(&slot) != Some(&row) {
                self.data.entries.insert(slot, row);
                self.dirty = true;
            }
        }
        self.applications
            .retain(|id, _| self.slots.contains_key(id));
    }
    /// The store has no place under a new slot, also when the arrangement is the recorded one.
    fn bind_slot(&mut self, id: WindowId, slot: WindowId) {
        self.slots.insert(id, slot);
        self.recorded = None;
        self.candidate = None;
    }
    /// Forgets every entry that belongs to no window and waits for none.
    fn drop_unused_entries(&mut self) {
        let live: BTreeSet<_> = self.slots.values().chain(&self.waiting).copied().collect();
        let n = self.data.entries.len();
        self.data.entries.retain(|slot, _| live.contains(slot));
        if n != self.data.entries.len() {
            self.data.last_shown.retain(|slot, _| live.contains(slot));
            self.data.store.retain(|slot| live.contains(&slot));
            self.pending.retain(|slot| live.contains(slot));
            self.dirty = true;
        }
    }

    /// Whether a new window can have an entry. At the limit the oldest entry whose window is not
    /// present leaves: where the system does not say which windows are closed, that one most
    /// likely is.
    fn make_room(&mut self, snapshot: &tessera_backend::Snapshot) -> bool {
        if self.data.entries.len() < tessera_config::first_frames::LIMIT {
            return true;
        }
        let present: BTreeSet<_> = self
            .slots
            .iter()
            .filter(|(id, _)| snapshot.window(**id).is_some())
            .map(|(_, slot)| *slot)
            .collect();
        let Some(oldest) = self
            .data
            .entries
            .keys()
            .copied()
            .find(|slot| !present.contains(slot))
        else {
            return false;
        };
        self.slots.retain(|_, slot| *slot != oldest);
        self.owners.retain(|id, _| self.slots.contains_key(id));
        self.waiting.remove(&oldest);
        self.drop_unused_entries();
        true
    }

    /// Follows the workspaces whose number changed.
    pub(super) fn renumber_workspaces(
        &mut self,
        moved: &BTreeMap<CoreWorkspaceId, CoreWorkspaceId>,
    ) {
        for (_, chosen) in &mut self.profile_choices {
            chosen.renumber_workspaces(moved);
        }
        self.data.store.renumber_workspaces(moved);
        self.workspaces_changed();
    }
    pub(super) fn forget_workspaces(&mut self) {
        self.data.store.forget_workspaces();
        self.workspaces_changed();
    }
    fn workspaces_changed(&mut self) {
        self.recorded = None;
        self.candidate = None;
        self.dirty = true;
    }

    /// The same monitors have other keys: no new set, and nothing to wait for.
    pub(super) fn rename_set(&mut self, before: &TopologyKey, now: &TopologyKey) {
        if self.topology.as_ref() == Some(before) {
            self.topology = Some(now.clone());
        }
    }

    pub(super) fn cancel_wait(&mut self) {
        self.until = None;
    }
    /// `put_back`: the frames the quit asked for, which the system may not show yet.
    pub(super) fn finish(
        &mut self,
        snapshot: Option<&tessera_backend::Snapshot>,
        put_back: &HashMap<WindowId, (Rect, Rect)>,
    ) {
        self.until = None;
        self.candidate = None;
        // Without a set of monitors no window was looked for, so none of them is gone.
        if self.disabled || self.topology.is_none() {
            return;
        }
        for (id, slot) in &self.slots {
            let shown = snapshot.and_then(|s| s.window(*id)).map(|w| w.frame);
            let (last, fallback) = match put_back.get(id) {
                Some(&(before, target)) => (
                    target,
                    Some(shown.unwrap_or(before)).filter(|f| *f != target),
                ),
                None => {
                    let Some(frame) = shown else { continue };
                    (frame, None)
                }
            };
            if let Some((_, frame)) = self.data.entries.get_mut(slot) {
                self.dirty |= *frame != last;
                *frame = last;
                if let Some(other) = fallback {
                    self.data.last_shown.insert(*slot, other);
                    self.dirty = true;
                }
            }
        }
        // While the desktop does not answer, a window that is missing can still be open.
        if !self.waiting.is_empty() && snapshot.is_some() {
            self.data
                .entries
                .retain(|slot, _| !self.waiting.contains(slot));
            self.data
                .last_shown
                .retain(|slot, _| !self.waiting.contains(slot));
            self.data.store.retain(|slot| !self.waiting.contains(&slot));
            self.dirty = true;
        }
        self.save();
    }
    /// The system can move windows before it lists them again.
    pub(super) fn pause_recording(&mut self) {
        self.candidate = None;
    }
    fn disconnect(&mut self, now: Instant) {
        if self.topology.is_some() {
            self.until = Some(now + QUIET);
            self.monitors = None;
            self.candidate = None;
            self.pending.clear();
            self.connected.clear();
        }
    }
    pub(super) fn exclude(&mut self, id: WindowId) {
        if self.held() {
            self.excluded.insert(id);
        }
        if let Some(slot) = self.slots.get(&id) {
            self.pending.remove(slot);
        }
    }
    pub(super) fn refused(&mut self, state: &Session, id: WindowId) {
        if self.moving.remove(&id)
            && let Some(w) = state.window(id)
        {
            self.refused.insert(id, position(w));
        }
    }
    fn record(&mut self, s: &Session, now: Instant) {
        let Some(m) = self.monitors.as_ref() else {
            return;
        };
        if self.held() || !self.moving.is_empty() {
            self.candidate = None;
            return;
        }
        self.refused
            .retain(|id, pos| s.window(*id).is_none_or(|w| position(w) == *pos));
        let mut a = s.capture_arrangement(m);
        a.retain(|id| {
            !self.refused.contains_key(&id)
                && self
                    .slots
                    .get(&id)
                    .is_some_and(|slot| !self.pending.contains(slot))
        });
        if self.recorded.as_ref() == Some(&a) && !self.dirty {
            self.candidate = None;
            return;
        }
        match &self.candidate {
            Some((due, prev)) if *prev == a => {
                if *due > now {
                    return;
                }
                self.candidate = None;
                for &id in a.windows.keys() {
                    if let Some(w) = s.window(id) {
                        self.owners.insert(id, w.output());
                    }
                }
                // Without a change only the file is behind.
                if self.recorded.as_ref() != Some(&a) {
                    self.recorded = Some(a.clone());
                    self.data.store.record_mapped(m.key.clone(), a, &self.slots);
                }
                self.dirty = true;
                self.save();
            }
            _ => {
                let retry = self.save_failed && self.recorded.as_ref() == Some(&a);
                let wait = if retry { SAVE_RETRY_DELAY } else { QUIET };
                self.candidate = Some((now + wait, a));
            }
        }
    }
}

impl App {
    pub(super) fn monitor_now(&self) -> Instant {
        self.monitors.tick.unwrap_or_else(|| self.clock.now())
    }
    pub(super) fn missing_monitors(&mut self) {
        let now = self.monitor_now();
        self.monitors.disconnect(now);
    }
    pub(super) fn observe_monitors(
        &mut self,
        snapshot: &tessera_backend::Snapshot,
        key: TopologyKey,
    ) -> Result<(), AppError> {
        // A broken file can turn this off, and the desktops have no numbers of the file yet. A
        // stopped session could not put a window back, and an open wait keeps it from a restart.
        if self.store.allow_arrangement().is_err() {
            return Ok(());
        }
        let now = self.monitor_now();
        let r = &mut self.monitors;
        if !self.state.policy.return_windows_with_monitor {
            r.disable();
            return self.apply_topology(key);
        }
        r.disabled = false;
        if key.0.is_empty() || !snapshot.outputs.iter().any(|o| o.connected) {
            r.disconnect(now);
            return Ok(());
        }
        // A monitor without a frame, or one the snapshot does not list, has no place in the set:
        // the windows of such a set stay where they are, and tiling goes on.
        let placed = self.state.outputs.iter().all(|o| {
            o.frame
                .or(o.work_area(false, self.state.work_area_source))
                .is_some()
                && snapshot
                    .outputs
                    .iter()
                    .any(|out| out.connected && self.translator.output_id(out.output) == Some(o.id))
        });
        if !placed {
            r.monitors = None;
            r.candidate = None;
            if r.held() {
                r.until = None;
                r.excluded.clear();
                self.frames.owe(RelayoutCause::OutputGeometry);
            }
            return self.apply_topology(key);
        }
        // Another monitor on the same port: the laptop slept between two desks.
        let changes = self.translator.monitor_changes();
        if changes.values().any(|it| *it == MonitorChange::Other) {
            r.monitors = None;
        }
        let connected: BTreeSet<_> = self.state.outputs.iter().map(|o| o.id).collect();
        // A monitor that moved to another port keeps its key, and its output is a new one.
        let change =
            r.topology.as_ref() != Some(&key) || r.monitors.is_none() || r.connected != connected;
        if change && r.topology.is_some() {
            r.until = Some(now + QUIET);
            for (output, _) in changes
                .iter()
                .filter(|(_, it)| **it == MonitorChange::Other)
            {
                r.connected.remove(output);
            }
            r.returned.retain(|output| connected.contains(output));
            r.returned.extend(connected.difference(&r.connected));
            r.recorded = None;
            r.candidate = None;
            r.pending.clear();
            r.moving.clear();
            r.refused.clear();
            r.excluded.clear();
            self.frames.drop_plan();
            self.frames.conciliator.plan_frames(&[]);
        }
        r.connected = connected;
        let m = Monitors::new(self.state.outputs.iter().filter_map(|o| {
            let frame = o
                .frame
                .or(o.work_area(false, self.state.work_area_source))?;
            let identity = self.translator.monitor_identity(o.id)?;
            Some((o.id, identity, frame.x(), frame.y()))
        }));
        let late = r.monitors.as_ref().is_some_and(|old| old.key != m.key) && !change;
        if late {
            r.recorded = None;
            r.candidate = None;
            if !r.held() && r.data.store.get(&m.key).is_some() {
                r.pending.clear();
                // A late identity must not overwrite an existing desk with fallback positions.
                r.recorded = Some(self.state.capture_arrangement(&m));
                r.save();
            }
        }
        r.monitors = Some(m);
        if r.topology.is_none() {
            self.current_topology_key = Some(key.clone());
        }
        r.topology = Some(key);
        r.bind(&self.state, snapshot, self.backend.lists_every_window());
        if !r.held() {
            self.return_visible()?;
            self.monitors.record(&self.state, now);
        }
        Ok(())
    }
    pub(crate) fn end_monitor_wait(&mut self) -> Result<(), AppError> {
        if !self.monitors.held() || self.monitors.monitors.is_none() {
            return Ok(());
        }
        if let Some(key) = self.monitors.topology.clone() {
            self.apply_topology(key)?;
        }
        self.monitors.applying = true;
        let result = self.follow_profiles();
        self.monitors.applying = false;
        result?;
        let r = &mut self.monitors;
        let Some(m) = r.monitors.as_ref() else {
            return Ok(());
        };
        if let Some(saved) = r.data.store.get(&m.key) {
            for slot in saved.windows.keys() {
                let owner = r
                    .slots
                    .iter()
                    .find(|(_, v)| *v == slot)
                    .and_then(|(id, _)| r.owners.get(id));
                if !r.returned.is_empty()
                    || owner.is_some_and(|output| !r.connected.contains(output))
                {
                    r.pending.insert(*slot);
                }
            }
        }
        r.returned.clear();

        for id in &r.excluded {
            if let Some(slot) = r.slots.get(id) {
                r.pending.remove(slot);
            }
        }
        self.return_visible()?;
        self.monitors.until = None;
        self.monitors.excluded.clear();
        self.frames.take_owed();
        self.retile_all_at(RelayoutCause::OutputGeometry, self.monitor_now())
    }
    fn return_visible(&mut self) -> Result<(), AppError> {
        let r = &self.monitors;
        if r.pending.is_empty() {
            return Ok(());
        }
        let Some(m) = &r.monitors else { return Ok(()) };
        let ids = r.slots.iter().map(|(&id, &slot)| (slot, id)).collect();
        let Some(saved) = r.data.store.arrangement(&m.key, &ids) else {
            return Ok(());
        };
        let mut plan = saved.plan(&self.state, m, self.workspace_assignments_supported());
        plan.moves.retain(|mv| {
            r.pending.contains(&r.slots[&mv.window]) && !r.excluded.contains(&mv.window)
        });
        if plan.moves.is_empty() {
            return Ok(());
        }
        let moves = plan.moves.clone();
        self.apply(Command::RestoreArrangement(Box::new(plan)))?;
        for mv in moves {
            let id = mv.window;
            self.monitors.pending.remove(&self.monitors.slots[&id]);
            self.monitors.moving.insert(id);
            if let Some(ws) = mv.workspace {
                let operation = self
                    .state
                    .window(id)
                    .and_then(|window| window.intent.workspace.as_ref())
                    .filter(|intent| intent.operation.origin() == MoveOrigin::Automatic)
                    .map(|intent| intent.operation.clone());
                if let Some(operation) = operation {
                    self.frames
                        .conciliator
                        .order_workspace_move(id, ws, operation);
                } else {
                    self.frames.conciliator.order(id, StateOrder::Workspace(ws));
                }
            }
            if mv.frame.is_some()
                && !mv.arranged
                && let Some(w) = self.state.window_mut(id)
            {
                // A first frame from the time without the monitor is a place the system chose.
                w.model.initial = None;
            }
            if let Some(frame) = mv.frame
                && self
                    .state
                    .window(id)
                    .is_some_and(|w| w.observed.frame != Some(frame))
            {
                // Its own place again, not a place that Tessera chose: no first frame.
                let operation = self
                    .state
                    .window(id)
                    .and_then(|window| window.intent.output.as_ref())
                    .filter(|intent| intent.operation.origin() == MoveOrigin::Automatic)
                    .map(|intent| intent.operation.clone());
                self.withdraw_restore(id);
                if let Some(operation) = operation {
                    self.frames
                        .conciliator
                        .order_output_move(id, mv.output, frame, operation);
                } else {
                    self.frames.conciliator.order_frame(id, frame);
                }
            }
        }
        self.frames.owe(RelayoutCause::OutputGeometry);
        Ok(())
    }
    pub(super) fn monitor_reconciled(&mut self, now: Instant) {
        if self.monitors.moving.is_empty() {
            return;
        }
        for given in &self.frames.reconciliation().give_up {
            self.monitors.refused(&self.state, given.window);
        }
        let orders = self.frames.conciliator.orders_view(now);
        for order in &orders {
            if order.given_up {
                self.monitors.refused(&self.state, order.window);
            }
        }
        self.monitors.moving.retain(|id| {
            orders
                .iter()
                .any(|o| o.window == *id && matches!(o.wait, OrderWait::Running { .. }))
        });
    }
}
