// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows: what the inventory lists, and what the session keeps of each.

use super::*;
use crate::wiring::frame_conciliation::feedback::FeedbackProbe;
use tessera_core::conciliation::{Order, OrderView, OrderWait};
use tessera_core::geometry::Rect;

impl App {
    /// The windows of `snapshot` as the core state keeps them, without the parts of the
    /// desktop ([`tessera_core::rules::is_desktop_part`]), in the tiling
    /// order of `previous_order` (new windows last), with the orders the
    /// conciliator still holds overlaid. New windows get their assignment
    /// orders and may claim a first frame after a restart.
    pub(super) fn refresh_windows(
        &mut self,
        snapshot: &tessera_backend::Snapshot,
        outputs: &[tessera_core::observed::Output],
        fallback_output: OutputId,
        previous_order: &[WindowId],
    ) -> Vec<Window> {
        let rules = self.store.rule_set();
        let structural_rules = tessera_core::rules::WindowRuleSet {
            floating_rules: Vec::new(),
            workspace_rules: Vec::new(),
            floating_is_blacklist: true,
            float_small_windows: rules.float_small_windows,
            small_window_size: rules.small_window_size,
            window_minimum_width: rules.window_minimum_width,
            window_minimum_height: rules.window_minimum_height,
        };
        let mut known: HashSet<WindowId> = previous_order.iter().copied().collect();
        let parent_workspaces: HashMap<WindowId, CoreWorkspaceId> = snapshot
            .windows
            .iter()
            .map(|w| (w.window, w.membership.workspace_or(snapshot.workspace)))
            .collect();
        let mut assignments = AssignmentBatch::default();
        let assignments_supported = self.workspace_assignments_supported();
        let mut metadata_failures = Vec::new();
        let mut without_metadata = 0usize;
        let mut declared_minimums: Vec<(WindowId, tessera_core::overflow::LearnedMinimum)> =
            Vec::new();
        let mut declared_maximums: Vec<(WindowId, tessera_core::overflow::LearnedMaximum)> =
            Vec::new();
        let mut open_in_main_windows: HashSet<WindowId> = HashSet::new();
        let mut sticky_requests: Vec<WindowId> = Vec::new();
        let mut float_placement_requests: Vec<(WindowId, Rect)> = Vec::new();

        let mut refreshed: Vec<Window> = snapshot
            .windows
            .iter()
            .filter_map(|window| {
                let output = self.translator.resolve_output(
                    window.window,
                    window.output,
                    outputs,
                    fallback_output,
                );
                let metadata = match self.backend.window_metadata(window.window) {
                    Ok(None) => {
                        without_metadata += 1;
                        None
                    }
                    Ok(metadata) => metadata,
                    Err(error) => {
                        let mut args = tessera_i18n::FluentArgs::new();
                        args.set("id", window.window.raw().to_string());
                        args.set("error", error.to_string());
                        metadata_failures.push(
                            self.localizer
                                .text_with(crate::message_ids::OBSERVATION_WINDOW_FAILED, &args),
                        );
                        None
                    }
                };
                if metadata.as_ref().is_some_and(|meta| {
                    tessera_core::rules::is_desktop_part(&meta.window_types, &meta.class)
                }) {
                    return None;
                }
                let parent_ws = metadata
                    .as_ref()
                    .and_then(|meta| meta.parent.parent())
                    .and_then(|p| parent_workspaces.get(&p).copied());
                let observed = self.translator.translate_window(
                    &self.backend,
                    window,
                    output,
                    parent_ws,
                    metadata.as_ref(),
                );
                if metadata.is_some() {
                    declared_minimums
                        .push((window.window, observed.minimum_size.unwrap_or_default()));
                    declared_maximums
                        .push((window.window, observed.maximum_size.unwrap_or_default()));
                }
                let title = metadata.map_or_else(String::new, |m| m.title);
                let mut state = Window {
                    observed,
                    intent: Default::default(),
                    model: Default::default(),
                };
                if !known.contains(&state.id())
                    && let Some(size) = self.recovery.claim(&mut state)
                {
                    self.state.restore_natural_size(state.id(), size);
                }
                let observed_size = state.client_size();
                let id = state.id();
                let (previous, natural_size) = if self.state.natural_sizes.replaced(&state) {
                    known.remove(&id);
                    self.recovery.watches.remove(&id);
                    self.frames.conciliator.forget(id);
                    self.frames.rule_destinations.remove(&id);
                    (None, observed_size)
                } else {
                    (
                        self.state.window(id),
                        self.state.natural_size(id, observed_size),
                    )
                };
                let deferred = previous.and_then(|w| w.model.deferred_rules.as_ref());
                let reason = should_float_with_instance_identity(
                    &state,
                    deferred.map_or(&rules, |deferred| deferred),
                    &title,
                    natural_size,
                );
                let reason = if deferred.is_some() && !reason.floats() {
                    should_float_with_title_and_size(
                        &state,
                        &structural_rules,
                        Some(&title),
                        natural_size,
                    )
                } else {
                    reason
                };
                state.model.set_rule_float(reason);
                if let Some(previous) = previous {
                    state.model.carry_over(&previous.model);
                }
                use crate::wiring::workspace::assignments::{
                    advance_destination, queue_destination,
                };
                let newly_opened = self.may_tile() && self.observed_once && !known.contains(&id);
                let pending = advance_destination(self, &state, outputs);
                state.model.waiting_for_rule_destination = pending == Some(true);
                let mut legacy_assignment = false;
                if newly_opened || pending == Some(false) {
                    let matched_rule =
                        tessera_core::rules::matching_window_rule(&state, &rules, Some(&title));
                    if newly_opened
                        && !matched_rule.is_some_and(|rule| rule.sticky)
                        && let Some(rule) =
                            tessera_core::rules::workspace_rule_for(&state, &rules, Some(&title))
                    {
                        match queue_destination(
                            self,
                            &state,
                            &rule.destination,
                            outputs,
                            &snapshot.workspaces,
                        ) {
                            Some(true) => {
                                state.model.waiting_for_rule_destination = true;
                                return Some(state);
                            }
                            None => legacy_assignment = true,
                            Some(false) => {}
                        }
                    }
                    if let Some(matched_rule) = matched_rule {
                        if matched_rule.sticky {
                            state.intent.membership = Some(tessera_core::observed::Intent {
                                value: tessera_core::observed::WindowMembership::All,
                                issued_after: self.state.observed_seq,
                            });
                            sticky_requests.push(state.id());
                        }
                        if matched_rule.open_in_main && !state.is_floating() {
                            open_in_main_windows.insert(state.id());
                        }
                        if matched_rule.open_fullscreen && !state.is_floating() {
                            // Shared Real gate: the capability answer maps to the
                            // fullscreen mode; Real zooms model-side until the
                            // per-OS facet places the window for real.
                            let support = tessera_core::capabilities::from_advertised(
                                self.backend.capabilities().is_available(
                                    tessera_backend::BackendOperation::WindowFullscreen,
                                ),
                            );
                            if tessera_core::capabilities::supports_real_fullscreen(support) {
                                // shortcut: rule-driven zoom stands in for the OS fullscreen
                                // call until the native fullscreen facet lands; revisit when a
                                // facet can place the window for real.
                                self.state.zoomed_window = Some(state.id());
                            } else {
                                // Typed refusal, never a silent maximize: the window keeps
                                // tiling while the Debug report names the missing capability.
                                let refusal =
                                    tessera_backend::BackendError::CapabilityUnavailable {
                                        operation:
                                            tessera_backend::BackendOperation::WindowFullscreen,
                                        detail: format!(
                                            "open-fullscreen rule for window {}",
                                            state.id().raw()
                                        ),
                                    };
                                let mut args = tessera_i18n::FluentArgs::new();
                                args.set("id", state.id().raw().to_string());
                                args.set("error", refusal.to_string());
                                self.record_observation_failure(
                                    tessera_backend::ObservationStage::WindowMetadata,
                                    self.localizer.text_with(
                                        crate::message_ids::OBSERVATION_WINDOW_FAILED,
                                        &args,
                                    ),
                                );
                            }
                        }
                        if let Some(placement) = matched_rule.float_placement
                            && state.is_floating()
                            && let Some(out) = outputs.iter().find(|o| o.id == state.output())
                        {
                            let ignore_menu_bar = self.state.policy.ignore_menu_bar;
                            let work_area_source = self.state.work_area_source;
                            if let Some(work_area) =
                                out.work_area(ignore_menu_bar, work_area_source)
                                && let Some(frame) = placement.resolve_in(work_area)
                                && let Some(space) =
                                    out.coordinate_space(ignore_menu_bar, work_area_source)
                                && let Ok(local_frame) = space.to_local_rect(frame)
                            {
                                float_placement_requests.push((state.id(), local_frame));
                            }
                        }
                    }
                    if legacy_assignment && assignments_supported {
                        let geometry = self.backend.output_geometry();
                        if window.output.is_some_and(|output| {
                            geometry.is_ok_and(|it| it.spans_workspaces(output))
                        }) {
                            assignments.consider_without_workspaces(&state, &rules, &title);
                        } else {
                            assignments.consider(&state, &rules, &title, snapshot.workspaces.len());
                        }
                    }
                }
                Some(state)
            })
            .collect();
        self.frames
            .rule_destinations
            .retain(|id, _| refreshed.iter().any(|window| window.id() == *id));

        for (window, minimum) in declared_minimums {
            let before = self
                .state
                .window(window)
                .and_then(|w| w.model.declared_minimum);
            let after = (!minimum.is_unknown()).then_some(minimum);
            if let Some(target) = refreshed.iter_mut().find(|w| w.id() == window) {
                target.model.declared_minimum = after;
            }
            self.state.set_declared_minimum(window, minimum);
            if self.observed_once && before != after {
                self.frames.owe(RelayoutCause::WindowTopology);
            }
        }
        for (window, maximum) in declared_maximums {
            let before = self
                .state
                .window(window)
                .and_then(|w| w.model.declared_maximum);
            let after = (!maximum.is_unknown()).then_some(maximum);
            if let Some(target) = refreshed.iter_mut().find(|w| w.id() == window) {
                target.model.declared_maximum = after;
            }
            self.state.set_declared_maximum(window, maximum);
            if self.observed_once && before != after {
                self.frames.owe(RelayoutCause::WindowTopology);
            }
        }
        if !snapshot.windows.is_empty() && without_metadata == snapshot.windows.len() {
            metadata_failures.push(
                self.localizer
                    .text(crate::message_ids::OBSERVATION_WINDOW_METADATA_UNSUPPORTED),
            );
        }
        for (window, intent) in assignments.intents(self.state.observed_seq) {
            if let Some(target) = refreshed.iter_mut().find(|w| w.id() == window) {
                target.intent.workspace = Some(intent);
            }
        }
        let warnings = assignments.commit(&mut self.frames.conciliator);
        self.diagnostics.add_assignment_warnings(warnings);

        for detail in metadata_failures {
            self.record_observation_failure(ObservationStage::WindowMetadata, detail);
        }
        for window in sticky_requests {
            if let Ok(facet) = self.backend.window_sticky() {
                let _ = facet.set_window_sticky(window, true);
            }
        }
        for (window, frame) in float_placement_requests {
            if let Some(entry) = refreshed.iter_mut().find(|w| w.id() == window) {
                entry.record_first_frame();
            }
            if let Ok(facet) = self.backend.geometry_submit() {
                let _ = facet.submit(window, frame);
            } else if let Ok(facet) = self.backend.geometry_request() {
                let _ = facet.request(window, frame);
            }
        }
        let mut ranks = window_ranks(previous_order);
        ranks.retain(|id, _| known.contains(id));
        sort_by_previous_rank(
            &mut refreshed,
            &ranks,
            self.state.policy.new_windows_to_main,
            &open_in_main_windows,
        );
        refreshed
    }

    /// Holds the planned output of the windows whose frame order is unsatisfied, and takes back
    /// the order and the output intent of a window that was moved to another output meanwhile.
    pub(super) fn hold_unsatisfied_outputs(
        &mut self,
        windows: &mut [Window],
        outputs: &[tessera_core::observed::Output],
    ) {
        let orders = self.frames.conciliator.orders_view(self.clock.now());
        let monitors_changed = outputs.len() != self.state.outputs.len()
            || outputs
                .iter()
                .any(|output| self.state.output(output.id).is_none());
        let settling = |window| monitors_changed || self.monitors.settling(window);
        let moved = hold_planned_outputs(windows, &self.state, outputs, &orders, settling);
        for (window, order) in moved {
            self.frames.conciliator.withdraw(window, order);
            self.state
                .drop_intent(window, tessera_core::WindowIntentKind::Output);
            self.moved_during_restore(window);
        }
    }

    /// Logs the windows of this observation that changed output under an
    /// unsatisfied frame order, and remembers the newly tiled ones.
    pub(super) fn trace_feedback(&mut self, outputs_before: &HashMap<WindowId, OutputId>) {
        let now = self.clock.now();
        let targets: HashMap<WindowId, Rect> = self
            .frames
            .conciliator
            .orders_view(now)
            .into_iter()
            .filter_map(|view| match view.order {
                Order::Frame(frame) => Some((view.window, frame)),
                _ => None,
            })
            .collect();
        for (id, window) in &self.state.windows {
            match outputs_before.get(id) {
                Some(old) if *old != window.observed.output => FeedbackProbe::output_changed(
                    &self.localizer,
                    *id,
                    (*old, window.observed.output),
                    window.observed.frame,
                    targets.get(id).copied(),
                ),
                None if window.is_tiled_on(self.state.workspace) => {
                    self.frames.feedback.admit(*id, now);
                }
                _ => {}
            }
        }
    }

    /// Forgets what the session kept of the windows of `previous_order` that
    /// are gone.
    pub(super) fn prune_gone_windows(&mut self, previous_order: &[WindowId]) {
        let alive: HashSet<WindowId> = self.state.windows.keys().copied().collect();
        let gone: Vec<WindowId> = previous_order
            .iter()
            .copied()
            .filter(|id| !alive.contains(id))
            .collect();
        let now = self.clock.now();
        for window in gone {
            self.frames.conciliator.forget(window);
            self.frames.feedback.gone(&self.localizer, window, now);
        }
        self.frames.retain_windows(|window| alive.contains(&window));
        self.overflow.retain(|window| alive.contains(&window));
        self.translator
            .retain_windows(|window| alive.contains(window));
        self.diagnostics
            .retain_assignment_warnings(|window| alive.contains(&window));
        self.diagnostics
            .retain_geometry_pending(|window| alive.contains(&window));
    }

    /// The error of the latest tick when it delivered no inventory.
    ///
    /// A tick whose inventory read failed still applies its events and
    /// returns `Ok`, but it observed nothing: the caller counts it as a failed
    /// poll, so a backend that never delivers an inventory ends the
    /// controller instead of idling forever. `None` once a tick has one.
    pub fn inventory_failure(&self) -> Option<AppError> {
        self.diagnostics
            .inventory_failure()
            .map(|failure| AppError::backend_runtime(&failure.detail))
    }

    /// Records an observation failure so the Debug tab reports it.
    ///
    /// The fallback the observation fell back to stays in place: the failure
    /// is reported, not repaired.
    pub(in crate::wiring) fn record_observation_failure(
        &mut self,
        stage: ObservationStage,
        detail: String,
    ) {
        self.diagnostics
            .record_observation_failure(stage, detail, &self.localizer);
    }
}

pub(super) fn window_ranks(previous_order: &[WindowId]) -> HashMap<WindowId, usize> {
    let mut ranks = HashMap::with_capacity(previous_order.len());
    for (index, id) in previous_order.iter().enumerate() {
        ranks.entry(*id).or_insert(index);
    }
    ranks
}

pub(super) fn sort_by_previous_rank(
    windows: &mut [Window],
    ranks: &HashMap<WindowId, usize>,
    to_main: bool,
    open_in_main_windows: &HashSet<WindowId>,
) {
    windows.sort_by_cached_key(|window| match ranks.get(&window.id()) {
        Some(rank) => (u8::from(to_main || !open_in_main_windows.is_empty()), *rank),
        None => {
            let goes_first = to_main || open_in_main_windows.contains(&window.id());
            (u8::from(!goes_first), 0)
        }
    });
}

/// Keeps the session's output for each window whose frame order is unsatisfied while the
/// observed frame is Tessera's own: a request in flight or its settled answer. A clamped
/// frame overhanging a monitor edge is attributed to the neighbour, and following it would
/// re-tile both outputs around a window still on its way. A frame the user moved elsewhere,
/// a given-up order, a pending output move, a planned output that is gone and an output just
/// plugged in (one the session did not know yet) follow the observation.
///
/// Returns the running orders of the windows that someone else moved to an output that is
/// neither the one they were on nor the one they are ordered to ([`OrderView::may_show`]). While
/// `settling`, the desktop moves windows by itself, so nobody is taken to have moved one.
pub(super) fn hold_planned_outputs(
    windows: &mut [Window],
    state: &Session,
    outputs: &[tessera_core::observed::Output],
    orders: &[OrderView],
    settling: impl Fn(WindowId) -> bool,
) -> Vec<(WindowId, Order)> {
    let mut moved = Vec::new();
    for window in windows {
        let Some(frame) = window.observed.frame else {
            continue;
        };
        let unsatisfied = orders.iter().find(|view| {
            view.window == window.id()
                && !view.given_up
                && matches!(view.order, Order::Frame(target) if target != frame)
        });
        let Some((view, planned)) = unsatisfied.zip(state.window(window.id())) else {
            continue;
        };
        let seen_on = window.observed.output;
        let present = |id| outputs.iter().any(|output| output.id == id);
        if state.output(seen_on).is_none() || !present(planned.observed.output) {
            continue;
        }
        let running = matches!(view.wait, OrderWait::Running { .. });
        let answered = view
            .outcome
            .is_some_and(|outcome| outcome.effective == frame);
        if answered || (running && (settling(window.id()) || view.may_show(frame))) {
            if planned.intent.output.is_none() {
                window.observed.output = planned.observed.output;
            }
        } else if running
            && present(planned.output())
            && ![planned.observed.output, planned.output()].contains(&seen_on)
        {
            moved.push((window.id(), view.order));
        }
    }
    moved
}
