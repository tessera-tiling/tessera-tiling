// SPDX-License-Identifier: GPL-3.0-or-later
//! Coalesce changes to connected displays. Layout settings and profiles take
//! effect under the hold, before window intents and the single final layout.
use super::*;
use frame_conciliation::trace::RelayoutCause;
use tessera_config::monitor_arrangements::{self, Archive};
use tessera_core::{
    conciliation::OrderWait,
    model::{
        TopologyKey,
        arrangement::{Arrangement, Monitors},
    },
    observed::{WindowOwner, matching_frame},
    profiles::Trigger,
};

pub(super) fn is_restore(command: &Command) -> bool {
    matches!(
        command,
        Command::RestoreSlot { .. }
            | Command::RestoreSlotOptions { .. }
            | Command::RestoreArrangement(_)
    )
}
const QUIET: Duration = Trigger::Outputs.settle();
type Position = (OutputId, CoreWorkspaceId, Option<Rect>);

#[derive(Default)]
pub(super) struct MonitorReturn {
    path: Option<PathBuf>,
    data: Archive,
    slots: BTreeMap<WindowId, WindowId>,
    applications: BTreeMap<WindowId, WindowOwner>,
    waiting: BTreeSet<WindowId>,
    identities: BTreeMap<String, String>,
    monitors: Option<Monitors>,
    topology: Option<TopologyKey>,
    pub(super) applying: bool,
    pub(super) dropped: Option<WindowId>,
    recorded: Option<Arrangement>,
    owners: BTreeMap<WindowId, String>,
    /// The connected monitors that were away at some moment since the last settled set.
    returned: BTreeSet<String>,
    until: Option<Instant>,
    pub(super) tick: Option<Instant>,
    candidate: Option<(Instant, Arrangement)>,
    pending: BTreeSet<WindowId>,
    moving: BTreeSet<WindowId>,
    refused: BTreeMap<WindowId, Position>,
    excluded: BTreeSet<WindowId>,
    dirty: bool,
    disabled: bool,
}

fn identity_key(identity: &tessera_backend::MonitorIdentity) -> String {
    format!(
        "{}:{}{}:{}{}",
        identity.maker.len(),
        identity.maker,
        identity.model.len(),
        identity.model,
        identity.serial.as_deref().unwrap_or_default()
    )
}

fn position(w: &Window) -> Position {
    (
        w.observed.output,
        w.observed.membership.workspace_or(CoreWorkspaceId::SINGLE),
        w.observed.frame,
    )
}

impl MonitorReturn {
    pub(super) fn load(path: Option<PathBuf>) -> Self {
        let data = path
            .as_deref()
            .map(monitor_arrangements::load)
            .transpose()
            .unwrap_or_else(|_| {
                tracing::warn!("Cannot read monitor-arrangements.json");
                None
            })
            .unwrap_or_default();
        Self {
            path,
            waiting: data.entries.keys().copied().collect(),
            data,
            ..Self::default()
        }
    }
    pub(super) fn held(&self) -> bool {
        self.until.is_some()
    }
    pub(super) fn wait_deadline(&self) -> Option<Instant> {
        self.until.filter(|_| self.monitors.is_some())
    }
    pub(super) fn deadline(&self) -> Option<Instant> {
        self.until
            .filter(|_| self.monitors.is_some())
            .or_else(|| self.candidate.as_ref().map(|(time, _)| *time))
    }
    pub(super) fn disable(&mut self) {
        if self.disabled {
            return;
        }
        if let Some(path) = &self.path
            && monitor_arrangements::clear(path).is_err()
        {
            tracing::warn!("Cannot clear monitor-arrangements.json");
        }
        *self = Self {
            path: self.path.take(),
            disabled: true,
            tick: self.tick,
            ..Self::default()
        };
    }
    fn save(&mut self) {
        if self.dirty
            && let Some(path) = &self.path
            && monitor_arrangements::save(path, &self.data).is_err()
        {
            tracing::warn!("Cannot save monitor-arrangements.json");
        }
        self.dirty = false;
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
                                && w.observed.frame == Some(*last)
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
        for (&id, w) in &state.windows {
            if self.slots.contains_key(&id) {
                continue;
            }
            let Some(frame) = w.observed.frame else {
                continue;
            };
            let class = w.observed.identity.class.as_ref();
            let mut matches = self.waiting.iter().copied().filter(|slot| {
                let (name, last) = &self.data.entries[slot];
                matching_frame(class, frame, std::iter::once((name.as_str(), *last))).is_some()
            });
            let first = matches.next();
            let unique = matches.next().is_none()
                && state
                    .windows
                    .values()
                    .filter(|other| {
                        other.observed.frame == Some(frame)
                            && other.observed.identity.class.as_ref() == class
                    })
                    .count()
                    == 1;
            if let Some(slot) = first.filter(|_| unique) {
                self.waiting.remove(&slot);
                self.slots.insert(id, slot);
            }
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
                self.slots.insert(id, slot);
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
    /// Forgets every entry that belongs to no window and waits for none.
    fn drop_unused_entries(&mut self) {
        let live: BTreeSet<_> = self.slots.values().chain(&self.waiting).copied().collect();
        let n = self.data.entries.len();
        self.data.entries.retain(|slot, _| live.contains(slot));
        if n != self.data.entries.len() {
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
        if self.disabled {
            return;
        }
        for (id, slot) in &self.slots {
            let target = put_back.get(id).map(|&(_, target)| target);
            let last = target.or_else(|| Some(snapshot?.window(*id)?.frame));
            if let Some(last) = last
                && let Some((_, frame)) = self.data.entries.get_mut(slot)
            {
                self.dirty |= *frame != last;
                *frame = last;
            }
        }
        if !self.waiting.is_empty() {
            self.data
                .entries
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
            self.identities.clear();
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
                    if let Some(w) = s.window(id)
                        && let Some(o) = s.outputs.iter().find(|o| o.id == w.output())
                    {
                        self.owners.insert(id, o.key.as_str().into());
                    }
                }
                self.recorded = Some(a.clone());
                self.data.store.record_mapped(m.key.clone(), a, &self.slots);
                self.dirty = true;
                self.save();
            }
            _ => self.candidate = Some((now + QUIET, a)),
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
        for out in snapshot.outputs.iter().filter(|o| o.connected) {
            if let Some(identity) = &out.identity
                && let Some(id) = self.translator.output_id(out.output)
                && let Some(o) = self.state.outputs.iter().find(|o| o.id == id)
                && r.identities
                    .get(o.key.as_str())
                    .is_some_and(|old| !old.is_empty() && *old != identity_key(identity))
            {
                r.identities.remove(o.key.as_str());
                r.monitors = None;
            }
        }
        let change = r.topology.as_ref() != Some(&key) || r.monitors.is_none();
        if change && r.topology.is_some() {
            r.until = Some(now + QUIET);
            let connected = || key.0.iter().map(|k| k.as_str());
            r.returned.retain(|port| connected().any(|k| k == port));
            r.returned.extend(
                connected()
                    .filter(|k| !r.identities.contains_key(*k))
                    .map(str::to_owned),
            );
            r.recorded = None;
            r.candidate = None;
            r.pending.clear();
            r.moving.clear();
            r.refused.clear();
            r.excluded.clear();
            self.frames.drop_plan();
            self.frames.conciliator.plan_frames(&[]);
        }
        r.identities
            .retain(|k, _| key.0.iter().any(|x| x.as_str() == k));
        for out in snapshot.outputs.iter().filter(|o| o.connected) {
            let Some(id) = self.translator.output_id(out.output) else {
                continue;
            };
            let Some(o) = self.state.outputs.iter().find(|o| o.id == id) else {
                continue;
            };
            let entry = r.identities.entry(o.key.as_str().to_owned()).or_default();
            if let Some(identity) = &out.identity {
                *entry = identity_key(identity);
            }
        }
        let m = Monitors::new(self.state.outputs.iter().filter_map(|o| {
            let port = o.key.as_str();
            let frame = o
                .frame
                .or(o.work_area(false, self.state.work_area_source))?;
            Some((
                o.id,
                port,
                r.identities.get(port)?.as_str(),
                frame.x(),
                frame.y(),
            ))
        }));
        let late = r.monitors.as_ref().is_some_and(|old| old.key != m.key) && !change;
        if late {
            r.recorded = None;
            r.candidate = None;
            if !r.held() && r.data.store.get(&m.key).is_some() {
                r.pending.clear();
                // A late identity must not overwrite an existing desk with fallback positions.
                r.recorded = Some(self.state.capture_arrangement(&m));
                r.dirty = false;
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
                    || owner.is_some_and(|port| !r.identities.contains_key(port))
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
                self.frames.conciliator.order(id, StateOrder::Workspace(ws));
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
                self.withdraw_restore(id);
                self.frames.conciliator.order_frame(id, frame);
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
