// SPDX-License-Identifier: GPL-3.0-or-later
//! Observation: the changes a backend reports and [`Session::observe`], the only
//! writer of the observed half, which also confirms the intents it satisfies.

use std::collections::HashSet;

use super::{Observed, ObservedWindow, Output, Window, WindowMembership, Workspace};
use crate::geometry::{CoordinateSpace, Rect};
use crate::handle::SessionEpoch;
use crate::layout::WindowId;
use crate::model::{IdentityField, OutputId, Session, WorkspaceId};
use crate::rules::WindowRuleSet;

/// Complete observed snapshot translated into core types.
#[derive(Clone, Debug, PartialEq)]
pub struct ObservedSnapshot {
    pub epoch: SessionEpoch,
    pub screen: Option<Rect>,
    pub screen_space: Option<CoordinateSpace>,
    pub work_area_source: crate::WorkAreaSource,
    pub class_field: IdentityField,
    pub outputs: Vec<Output>,
    pub workspaces: Vec<Workspace>,
    pub count_known: bool,
    pub active_workspace: WorkspaceId,
    pub windows: Vec<Window>,
    pub active_window: Option<WindowId>,
}

/// The only input accepted by [`Session::observe`].
#[derive(Clone, Debug, PartialEq)]
pub enum ObservedChange {
    Rebuild(ObservedSnapshot),
    Invalidate(String),
    /// The output the pointer is on changed or became unknown.
    PointerOutput(Observed<OutputId>),
}

/// Summary of what changed during a [`Session::observe`] call.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ObservedDelta {
    pub windows_added: Vec<WindowId>,
    pub windows_removed: Vec<WindowId>,
    pub windows_changed: Vec<WindowId>,
    pub outputs_changed: bool,
    pub active_window_changed: bool,
    pub active_workspace_changed: bool,
    pub invalidated: bool,
}

impl Session {
    /// Single observation entry point for [`Session`].
    ///
    /// `Rebuild` replaces all observed state, preserves existing window tiling
    /// order (with new windows appended, or prepended when `new_windows_to_main`
    /// is set), validates the session and increments `observed_seq`.
    /// `Invalidate` marks the session as requiring resync without advancing
    /// `observed_seq` or overwriting observed state.
    pub fn observe(&mut self, change: ObservedChange) -> ObservedDelta {
        match change {
            ObservedChange::Invalidate(_reason) => {
                self.validity.invalidate();
                ObservedDelta {
                    invalidated: true,
                    ..ObservedDelta::default()
                }
            }
            ObservedChange::Rebuild(snapshot) => self.apply_rebuild(snapshot),
            ObservedChange::PointerOutput(output) => {
                self.pointer_output = output;
                ObservedDelta::default()
            }
        }
    }

    fn apply_rebuild(&mut self, mut snapshot: ObservedSnapshot) -> ObservedDelta {
        let old_outputs = std::mem::take(&mut self.outputs);
        let old_active_window = self.active_window();
        let old_workspace = self.workspace;

        // Stash/restore layouts and focus history before switching `self.workspace`
        // so `focus_key` records under `old_workspace`.
        let active_workspace_changed = old_workspace != snapshot.active_workspace;
        if active_workspace_changed {
            let _ = self.record_focus(old_active_window);
            if self.policy.layout_memory == crate::model::LayoutMemory::PerWorkspace {
                self.inherit_missing_workspace_slots(old_workspace, snapshot.active_workspace);
            }
        }

        let old_windows = std::mem::take(&mut self.windows);
        let mut windows_added = Vec::new();
        let mut windows_changed = Vec::new();
        let mut new_ids = HashSet::with_capacity(snapshot.windows.len());

        for win in &mut snapshot.windows {
            let id = win.id();
            new_ids.insert(id);
            match old_windows.get(&id) {
                None => windows_added.push(id),
                Some(prev) => {
                    keep_protected_facts(&mut win.observed, &prev.observed);
                    if prev.observed != win.observed {
                        windows_changed.push(id);
                    }
                }
            }
        }

        let windows_removed: Vec<WindowId> = old_windows
            .keys()
            .copied()
            .filter(|id| !new_ids.contains(id))
            .collect();

        self.validity.validate();
        self.observed_seq = self.observed_seq.next();
        self.epoch = snapshot.epoch;
        self.screen = snapshot.screen;
        self.screen_space = snapshot.screen_space;
        self.work_area_source = snapshot.work_area_source;
        self.class_field = snapshot.class_field;
        self.outputs = snapshot.outputs;
        self.workspaces = snapshot.workspaces;
        self.count_known = snapshot.count_known;
        if snapshot.active_workspace != self.workspace {
            self.previous_workspace = Some(self.workspace);
        }
        self.workspace = snapshot.active_workspace;
        self.ensure_live_slots();

        let seq = self.observed_seq;
        let mut rebuilt = std::collections::BTreeMap::new();
        for mut win in snapshot.windows {
            if let Some(prev) = old_windows.get(&win.id()) {
                win.intent = prev.intent.clone();
                win.model.floating_by_user =
                    prev.model.floating_by_user.or(win.model.floating_by_user);
                win.model.floating_by_overflow = prev.model.floating_by_overflow;
                win.model.overflow_refused = prev.model.overflow_refused;
                win.model.deferred_rules = prev
                    .model
                    .deferred_rules
                    .clone()
                    .or_else(|| win.model.deferred_rules.clone());
                win.model.initial = prev.model.initial.or(win.model.initial);
                win.model.learned_minimum =
                    prev.model.learned_minimum.or(win.model.learned_minimum);
                win.model.declared_minimum =
                    win.model.declared_minimum.or(prev.model.declared_minimum);
                win.model.learned_maximum =
                    prev.model.learned_maximum.or(win.model.learned_maximum);
                win.model.declared_maximum =
                    win.model.declared_maximum.or(prev.model.declared_maximum);
                win.model.ceiling_witness = prev.model.ceiling_witness;
                win.model.floor_witness = prev.model.floor_witness;
            }
            if let Some(intent) = &win.intent.membership
                && intent.is_confirmed_by(&win.observed.membership, seq)
            {
                win.intent.membership = None;
            }
            if let Some(intent) = win.intent.minimized
                && win
                    .observed
                    .minimized
                    .known()
                    .is_some_and(|minimized| intent.is_confirmed_by(minimized, seq))
            {
                win.intent.minimized = None;
            }
            if let Some(intent) = win.intent.workspace
                && seq > intent.issued_after
                && win.observed.membership == WindowMembership::One(intent.value)
            {
                win.intent.workspace = None;
            }
            if let Some(intent) = win.intent.output
                && intent.is_confirmed_by(&win.observed.output, seq)
            {
                win.intent.output = None;
            }
            if win.observed.client.is_some() {
                self.natural_sizes.observe(win.id(), win.client_size());
            }
            rebuilt.insert(win.id(), win);
        }
        self.windows = rebuilt;
        self.natural_sizes.retain_alive(&new_ids);
        // The zoom leaves with its window: a new window reusing the id is not zoomed.
        if self
            .zoomed_window
            .is_some_and(|zoomed| !new_ids.contains(&zoomed))
        {
            self.zoomed_window = None;
        }
        self.sync_area_ranks();

        if let Some(active) = snapshot.active_window {
            let _ = self.record_focus(Some(active));
        } else {
            self.clear_active_window();
        }

        if let Some(intent) = self.intent.workspace
            && intent.is_confirmed_by(&self.workspace, seq)
        {
            self.intent.workspace = None;
        }
        if let Some(intent) = self.intent.active_window
            && intent.is_confirmed_by(&self.active_window(), seq)
        {
            self.intent.active_window = None;
            if self.active_window().is_some() {
                self.focus_choice = None;
            }
        }

        let outputs_changed = old_outputs != self.outputs;
        let active_window_changed = old_active_window != self.active_window();

        ObservedDelta {
            windows_added,
            windows_removed,
            windows_changed,
            outputs_changed,
            active_window_changed,
            active_workspace_changed,
            invalidated: false,
        }
    }

    /// Clears deferred floating rules on every tracked window.
    pub fn clear_deferred_rules(&mut self) {
        for window in self.windows.values_mut() {
            window.model.deferred_rules = None;
        }
    }

    /// Clears all stale deferred floating rules and reconciles every window's
    /// rule-based floating state against `rules` without titles.
    pub fn reconcile_rules(&mut self, rules: &WindowRuleSet) {
        self.reconcile_rules_with_titles(rules, |_| None);
    }

    /// Clears all stale deferred floating rules and reconciles every window's
    /// rule-based floating state against `rules`, preserving explicit user
    /// floating overrides (`floating_by_user`).
    pub fn reconcile_rules_with_titles<F>(&mut self, rules: &WindowRuleSet, mut title_for: F)
    where
        F: FnMut(WindowId) -> Option<String>,
    {
        let ids: Vec<WindowId> = self.windows.keys().copied().collect();
        for id in ids {
            let title = title_for(id);
            let natural_size = self
                .windows
                .get(&id)
                .map(|w| self.natural_size(id, w.client_size()))
                .unwrap_or((0, 0));
            if let Some(window) = self.windows.get_mut(&id) {
                window.model.deferred_rules = None;
                window.model.floating_by_rule = crate::rules::should_float_with_title_and_size(
                    window,
                    rules,
                    title.as_deref(),
                    natural_size,
                )
                .floats();
            }
        }
        self.sync_area_ranks();
    }

    /// Clears stale deferred floating rules and reconciles rule-based floating
    /// state for windows matching a workspace/area rule in `rules` without titles.
    pub fn reconcile_workspace_rules(&mut self, rules: &WindowRuleSet) {
        self.reconcile_workspace_rules_with_titles(rules, |_| None);
    }

    /// Clears stale deferred floating rules and reconciles rule-based floating
    /// state for windows matching a workspace/area rule in `rules`.
    ///
    /// Unmatched windows keep their existing deferred rules and floating state;
    /// explicit user floating overrides (`floating_by_user`) are preserved.
    pub fn reconcile_workspace_rules_with_titles<F>(
        &mut self,
        rules: &WindowRuleSet,
        mut title_for: F,
    ) where
        F: FnMut(WindowId) -> Option<String>,
    {
        let ids: Vec<WindowId> = self.windows.keys().copied().collect();
        for id in ids {
            let title = title_for(id);
            let natural_size = self
                .windows
                .get(&id)
                .map(|w| self.natural_size(id, w.client_size()))
                .unwrap_or((0, 0));
            if let Some(window) = self.windows.get_mut(&id)
                && crate::rules::workspace_ref_for(window, rules, title.as_deref()).is_some()
            {
                window.model.deferred_rules = None;
                window.model.floating_by_rule = crate::rules::should_float_with_title_and_size(
                    window,
                    rules,
                    title.as_deref(),
                    natural_size,
                )
                .floats();
            }
        }
        self.sync_area_ranks();
    }
}

/// A protected fact the previous observation knew to be true survives an update that did not
/// observe it: a stale or partial read must not release a minimized, fullscreen, maximized or
/// off-Space window into the layout. A newer known value always wins. A membership the update
/// did not read keeps the last known one, so a failed read does not move the window.
fn keep_protected_facts(next: &mut ObservedWindow, previous: &ObservedWindow) {
    if matches!(next.membership, WindowMembership::Unknown(_)) {
        next.membership = previous.membership.clone();
    }
    for (fact, before) in [
        (&mut next.minimized, previous.minimized),
        (&mut next.fullscreen, previous.fullscreen),
        (&mut next.maximized, previous.maximized),
        (&mut next.off_space, previous.off_space),
    ] {
        if matches!(fact, Observed::Unknown(_)) && before.is_known_true() {
            *fact = before;
        }
    }
}
