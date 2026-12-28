// SPDX-License-Identifier: GPL-3.0-or-later
//! The overflow rule's session side: what the session does when the windows of an
//! output do not fit their area.
//!
//! The window manager refuses or clamps a geometry request when the window is
//! larger than the space the layout reserved for it. This module turns that
//! refusal into a decision: the neighbours give up room, the window leaves
//! the tiling, moves to another output, or is minimized.
//!
//! The policy never allows an overlap, and the effects it queues are executed
//! by the caller, so a re-tile that fails again cannot recurse into the policy.

use tessera_core::conciliation::{Order, Verdict};
use tessera_core::geometry::Rect;
use tessera_core::observed::OverflowFloat;
use tessera_core::overflow::{
    LearnedMinimum, OverflowAction, OverflowPolicy, configured_minimum_exceeds, floors_fit,
    resolve_for_window, window_to_take_out,
};
use tessera_core::text::{WINDOW_LABEL_MAX_CHARS, sanitize_text};

use crate::wiring::frame_conciliation::trace::RelayoutCause;
use crate::wiring::*;

const LOG_OVERFLOW_IGNORED_MOVE: &str = "log-warning-overflow-ignored-move";

pub(super) struct PendingOverflowMove {
    pub(super) window: WindowId,
    pub(super) source: OutputId,
    refused: LearnedMinimum,
    destinations: std::vec::IntoIter<OutputId>,
}

pub(in crate::wiring) fn trace_learned_ceiling(
    state: &mut tessera_core::model::Session,
    localizer: &tessera_i18n::Localizer,
    window: WindowId,
    update: impl FnOnce(&mut tessera_core::model::Session),
) {
    if !tracing::enabled!(tracing::Level::DEBUG) {
        update(state);
        return;
    }
    let before = state.learned_maximum(window).unwrap_or_default();
    update(state);
    let after = state.learned_maximum(window).unwrap_or_default();
    for (axis, old, new) in [
        ("width", before.width, after.width),
        ("height", before.height, after.height),
    ] {
        if old == new {
            continue;
        }
        let (message, size) = if new == 0 {
            ("log-debug-overflow-dropped-window-size-ceiling", old)
        } else {
            ("log-debug-overflow-learned-window-size-ceiling", new)
        };
        tracing::debug!(?window, axis, size, "{}", localizer.text(message));
    }
}

impl App {
    /// Reconciles one geometry outcome reported by the window manager.
    ///
    /// A clamp teaches the window's real minimum size, which the layout then
    /// uses as the floor of the column it occupies, so the window never
    /// overlaps its neighbour. A refusal schedules at most one retile: the
    /// manager refuses every request it cannot satisfy, so a retile per
    /// refusal would never settle.
    pub(in crate::wiring) fn reconcile_geometry(
        &mut self,
        outcome: tessera_backend::GeometryOutcome,
    ) -> Result<(), EffectFailure> {
        // A window the pointer holds sits where the user drags it, not where
        // the manager answered the request: the operation ends as an external
        // change, and nothing is learned from the user's gesture (no floor, no
        // float). The conciliator keeps its order and applies it after the
        // release.
        if outcome.status != tessera_backend::GeometryStatus::Applied
            && self.held_windows().contains(&outcome.window)
        {
            self.diagnostics.record_geometry_external_change(&outcome);
            return Ok(());
        }
        if !self
            .frames
            .conciliator
            .accepts_outcome(crate::wiring::effects::geometry::settle_outcome(outcome))
        {
            return Ok(());
        }
        if self.is_provisional(outcome.window, outcome.requested)
            || self.held_windows().contains(&outcome.window)
        {
            self.record_geometry_settle(outcome);
            return Ok(());
        }
        let verdict = self.record_geometry_settle(outcome);
        self.apply_verdict(outcome, verdict)
    }

    /// Reacts to an answer the conciliator already knows: a clamp teaches the
    /// floor, a refusal schedules a retile. The caller records the settle.
    pub(in crate::wiring) fn react_to_geometry(
        &mut self,
        outcome: tessera_backend::GeometryOutcome,
    ) -> Result<(), EffectFailure> {
        if !self
            .frames
            .conciliator
            .accepts_outcome(crate::wiring::effects::geometry::settle_outcome(outcome))
        {
            return Ok(());
        }
        if self.is_provisional(outcome.window, outcome.requested)
            || self.held_windows().contains(&outcome.window)
        {
            return Ok(());
        }
        self.apply_verdict(
            outcome,
            Verdict::of(crate::wiring::effects::geometry::settle_outcome(outcome)),
        )
    }

    /// Applies what the conciliator concluded from `outcome`: the floor it
    /// teaches or caps, and the single retile a refusal schedules. The
    /// judgment is the conciliator's; this only changes the session's state.
    fn apply_verdict(
        &mut self,
        outcome: tessera_backend::GeometryOutcome,
        verdict: Verdict,
    ) -> Result<(), EffectFailure> {
        let window = outcome.window;
        self.state
            .measure_size_reply(crate::wiring::effects::geometry::settle_outcome(outcome));
        match verdict {
            Verdict::Fits(size) => {
                // The frame the manager accepted retires the pending retile.
                self.overflow.frame_applied(outcome.window);
                // A frame the manager applied proves the floor wrong when it is smaller.
                let before = self.state.learned_minimum(outcome.window);
                self.state.cap_learned_minimum(outcome.window, size);
                trace_learned_ceiling(&mut self.state, &self.localizer, outcome.window, |state| {
                    state.disprove_learned_maximum(outcome.window, outcome.effective);
                });
                if self.state.learned_minimum(outcome.window) != before {
                    self.frames
                        .conciliator
                        .reopen(outcome.window, outcome.requested);
                    if let Some(output) = self.state.window(outcome.window).map(Window::output)
                        && self.state.windows.values().any(Window::waits_for_space)
                    {
                        self.push_retile(output, RelayoutCause::WindowTopology);
                    }
                }
                return Ok(());
            }
            Verdict::Nothing | Verdict::Refused { .. } => {}
        }
        self.apply_size_conflict(window, outcome.requested, false)
    }

    pub(super) fn corroborate_size_limit(
        &mut self,
        window: WindowId,
        planned: Rect,
        observed: Rect,
    ) -> Result<(), EffectFailure> {
        let before = self.state.minimum_floor(window);
        let mut changed = false;
        trace_learned_ceiling(&mut self.state, &self.localizer, window, |state| {
            changed = state.corroborate_size_reply(window, planned, observed);
        });
        if changed {
            if self.state.minimum_floor(window) != before {
                tracing::debug!(?window, floor = ?self.state.minimum_floor(window), "{}",
                    self.localizer.text("log-debug-overflow-learned-window-minimum-size"));
            }
            self.apply_size_conflict(window, planned, true)?;
        }
        Ok(())
    }

    fn apply_size_conflict(
        &mut self,
        window: WindowId,
        requested: Rect,
        changed: bool,
    ) -> Result<(), EffectFailure> {
        let Some(output) = self.state.window(window).map(Window::output) else {
            return Ok(());
        };
        let floor = self.state.minimum_floor(window);
        let script = self.custom_layout_of(Some(output)).is_some();
        if !script && changed && !floors_fit(&self.state, output) {
            return self.apply_overflow_policy_for_output(output);
        }
        if requested.width() >= floor.width && requested.height() >= floor.height {
            if changed && !script {
                self.push_retile(output, RelayoutCause::WindowTopology);
            }
            return Ok(());
        }

        // A refilled conciliator budget expires the pending retile.
        self.overflow.observe_budget(
            window,
            requested,
            self.frames
                .conciliator
                .generation(window, &Order::Frame(requested)),
        );

        // At most one retile per refusal: a second refusal for the same
        // window arrives before the first retile was applied, and the manager
        // would refuse it again.
        if !self.overflow.schedule(window) {
            return Ok(());
        }

        self.apply_overflow_policy(window, self.refused_slot(window, requested))
    }

    /// Whether the script that arranges the output of `window` did not give it `frame`. The
    /// answer of the script replaces such a frame, so a refusal of it takes no window out.
    fn is_provisional(&self, window: WindowId, frame: Rect) -> bool {
        let Some(output) = self.state.window(window).map(Window::output) else {
            return false;
        };
        let frame = self
            .frames
            .conciliator
            .planned_frame(window)
            .unwrap_or(frame);
        self.custom_layout_of(Some(output)).is_some_and(|layout| {
            !self
                .frames
                .is_script_frame(output, &layout.key, window, frame)
        })
    }

    /// The space `window` must not be offered again after it refused the frame `requested`.
    fn refused_slot(&self, window: WindowId, requested: Rect) -> LearnedMinimum {
        if self
            .custom_layout_of(self.state.window(window).map(Window::output))
            .is_some()
        {
            return LearnedMinimum {
                width: requested.width(),
                height: requested.height(),
            };
        }
        let floor = self.state.minimum_floor(window);
        if requested.width() < floor.width || requested.height() < floor.height {
            // The minimum explains the refusal, and the layout holds every minimum.
            return LearnedMinimum::default();
        }
        LearnedMinimum {
            width: requested.width(),
            height: requested.height(),
        }
    }

    /// Applies the configured overflow policy to a window the layout cannot fit.
    ///
    /// The policy never allows an overlap: the window either keeps its space
    /// and the neighbours give up theirs, or it leaves the tiling.
    ///
    /// The effects it queues are executed by the caller, so a retile that
    /// fails again cannot recurse into this method.
    ///
    /// `refused` is the slot the window manager refused, zero when the minimum sizes
    /// exceed the area.
    fn apply_overflow_policy(
        &mut self,
        window: WindowId,
        refused: LearnedMinimum,
    ) -> Result<(), EffectFailure> {
        // The window is now the overflow handling's business: a layout that
        // fails again for it is reported, never handled a second time.
        self.overflow.handle(window);
        let Some(snapshot) = self.state.window(window) else {
            return Ok(());
        };
        let source = snapshot.output();
        let policy = if snapshot.model.user_float().is_none() {
            self.overflow_policy()
        } else if floors_fit(&self.state, source) {
            // The user set this window to tiled: its neighbours give up the space.
            OverflowPolicy::ShrinkNeighbors
        } else {
            return self.apply_overflow_policy_for_output(source);
        };
        if policy == OverflowPolicy::MoveToOutput
            && (self.custom_layout_of(Some(source)).is_some() || !floors_fit(&self.state, source))
            && !self.state.minimum_floor(window).is_unknown()
        {
            return self.try_overflow_move(PendingOverflowMove {
                window,
                source,
                refused,
                destinations: self.state.ordered_outputs().into_iter(),
            });
        }
        let action = resolve_for_window(&self.state, window, policy);

        let applied = match action {
            OverflowAction::Retile => {
                // The neighbours give up the space the window needs. The
                // layout re-runs with the learned floor, which is the only
                // way the window stops overlapping its neighbour.
                if floors_fit(&self.state, source) {
                    self.queue_retile(source);
                    OverflowPolicy::ShrinkNeighbors
                } else {
                    // The floors do not fit at all, so shrinking the
                    // neighbours is no longer an option.
                    self.float_window(window, refused);
                    OverflowPolicy::Float
                }
            }
            OverflowAction::Float => {
                self.float_window(window, refused);
                OverflowPolicy::Float
            }
            OverflowAction::MoveToOutput(output) => {
                // The window leaves its output for one with room. The move
                // reaches the window manager first, so the re-tiles that
                // follow already see the window on its new output.
                self.move_window_to_output_state(window, output);
                self.effects
                    .push(Effect::MoveWindowToOutput { window, output });
                // The window left one output and joined another: both are
                // re-tiled, so neither keeps a stale frame.
                self.queue_retile(source);
                self.queue_retile(output);
                OverflowPolicy::MoveToOutput
            }
            OverflowAction::Minimize => {
                self.minimize_window(window);
                OverflowPolicy::Minimize
            }
        };

        self.announce_overflow(window, applied);
        Ok(())
    }

    pub(super) fn try_overflow_move(
        &mut self,
        mut move_: PendingOverflowMove,
    ) -> Result<(), EffectFailure> {
        let window = move_.window;
        let source = move_.source;
        if !self
            .state
            .window(window)
            .is_some_and(|target| target.output() == source && self.state.is_window_tiled(target))
        {
            return Ok(());
        }
        if let Some(layout) = self.custom_layout_of(Some(source)) {
            let floor = self.state.minimum_floor(window);
            if !self
                .frames
                .script_frame(source, &layout.key, window)
                .is_some_and(|frame| frame.width() < floor.width || frame.height() < floor.height)
            {
                return Ok(());
            }
        } else if floors_fit(&self.state, source) {
            self.queue_retile(source);
            return Ok(());
        }
        while let Some(output) = move_.destinations.next() {
            let Some(candidate) =
                tessera_core::overflow::overflow_move_candidate(&self.state, window, output)
            else {
                continue;
            };
            if let Some(script) = self.custom_layout_of(Some(output)).cloned() {
                if self.script_exchange.is_some() {
                    let mut remaining = vec![output];
                    remaining.extend(move_.destinations);
                    move_.destinations = remaining.into_iter();
                    if !self
                        .pending_overflow_moves
                        .iter()
                        .any(|pending| pending.window == window)
                    {
                        self.pending_overflow_moves.push_back(move_);
                    }
                    return Ok(());
                }
                return self.stage_script_trial(
                    candidate,
                    vec![
                        Effect::MoveWindowToOutput { window, output },
                        Effect::Retile { output: source },
                    ],
                    [(output, script)].into(),
                    Some(move_),
                );
            }
            if tessera_core::overflow::slot_size(&candidate, output, window).is_some() {
                self.state = candidate;
                self.effects
                    .push(Effect::MoveWindowToOutput { window, output });
                self.queue_retile(source);
                self.queue_retile(output);
                self.announce_overflow(window, OverflowPolicy::MoveToOutput);
                return Ok(());
            }
        }
        self.float_window(window, move_.refused);
        self.announce_overflow(window, OverflowPolicy::Float);
        Ok(())
    }

    /// Takes `window` out of the tiling and leaves it floating due to overflow.
    fn float_window(&mut self, window: WindowId, refused: LearnedMinimum) {
        let float = Some(OverflowFloat { refused });
        let floats = self
            .state
            .window_mut(window)
            .is_some_and(|snapshot| snapshot.model.set_overflow_float(float));
        if floats {
            self.overflow.note_floated(window);
            if let Some(snapshot) = self.state.window(window)
                && let Some(frame) = snapshot.observed.frame
                && let Some(area) = self.state.output_work_area(snapshot.output())
            {
                let target = tessera_core::overflow::overflow_float_frame(
                    frame,
                    area,
                    self.state.minimum_floor(window),
                );
                if target != frame {
                    self.frames.conciliator.order_frame(window, target);
                }
            }
        }
        if let Some(output) = self.state.window(window).map(Window::output) {
            self.queue_retile(output);
        }
    }

    /// Takes `window` out of the tiling and minimizes it.
    ///
    /// The iconify is an order: the conciliator sends it with the next
    /// reconciliation, retries it and reports it when the window stays mapped.
    /// The state counts the window as minimized meanwhile via `Session.overlay`,
    /// so the re-tile already leaves its room to the neighbours; a send that
    /// fails takes that back.
    ///
    /// An iconify the conciliator gave up on is a spent order that
    /// `order` would keep quiet about, so a new overflow request starts it
    /// afresh.
    fn minimize_window(&mut self, window: WindowId) {
        let spent = self
            .frames
            .conciliator
            .orders_view(self.clock.now())
            .iter()
            .any(|view| {
                view.window == window
                    && view.order == Order::from(StateOrder::Iconify)
                    && view.given_up
            });
        if spent {
            self.frames.conciliator.reissue(window, StateOrder::Iconify);
        } else {
            self.frames.conciliator.order(window, StateOrder::Iconify);
        }
        self.state.request_minimized(window, true);
        if let Some(output) = self.state.window(window).map(Window::output) {
            self.queue_retile(output);
        }
    }

    /// Moves `window` to `output` in the core state.
    ///
    /// The core moves the window out of the tiling order and appends it to
    /// the new one, which is the expected behavior for a move to another screen: the
    /// thrown window becomes a secondary pane on its new output instead of
    /// silently keeping a main-pane slot there.
    fn move_window_to_output_state(&mut self, window: WindowId, output: OutputId) {
        if let Err(error) = self.state.move_window_to_output(window, output) {
            tracing::warn!(
                %error,
                "{}",
                self.localizer.text(LOG_OVERFLOW_IGNORED_MOVE)
            );
        }
    }

    /// Queues a re-tile of `output` without executing it yet.
    fn queue_retile(&mut self, output: OutputId) {
        self.overflow.record_retile();
        self.push_retile(output, RelayoutCause::Overflow);
    }

    /// How many re-tiles the overflow handling scheduled.
    ///
    /// A refusal schedules at most one re-tile; a window that moves to
    /// another output is re-tiled on both outputs as part of that one.
    pub fn overflow_retiles(&self) -> u64 {
        self.overflow.retiles()
    }

    /// The overflow policy in effect: the one the user configured, except that a window past
    /// its size limits floats and is readmitted when it fits again (`overflow::readmit`); it
    /// is never minimized, which would hide it.
    pub(in crate::wiring) fn overflow_policy(&self) -> OverflowPolicy {
        match self
            .store
            .config
            .preferences()
            .map(|preferences| preferences.overflow_policy)
        {
            Ok(OverflowPolicy::Minimize) => OverflowPolicy::Float,
            Ok(policy) => policy,
            Err(_) => OverflowPolicy::default(),
        }
    }

    /// What a notice calls `window`: its title, or its id when it has none or cannot be read.
    pub(in crate::wiring) fn window_label(&mut self, window: WindowId) -> String {
        let title = match self.backend.window_metadata(window) {
            Ok(Some(metadata)) => metadata.title,
            Ok(None) => String::new(),
            Err(error) => {
                let mut args = tessera_i18n::FluentArgs::new();
                args.set("id", window.raw().to_string());
                args.set("error", error.to_string());
                let detail = self
                    .localizer
                    .text_with(crate::message_ids::OBSERVATION_WINDOW_FAILED, &args);
                self.record_observation_failure(ObservationStage::WindowMetadata, detail);
                String::new()
            }
        };
        hud_window_label(&title, window)
    }

    /// Announces the applied overflow policy in the HUD.
    ///
    /// The warning is off by default: the policy is visible in the layout
    /// itself, so the HUD only speaks up when the user asked for it.
    pub(super) fn announce_overflow(&mut self, window: WindowId, policy: OverflowPolicy) {
        if self.state.presentation_mode {
            return;
        }
        // A float or a move caused by size limits is never silent; the
        // preference only gates the quieter shrink of the neighbours.
        let always = policy != OverflowPolicy::ShrinkNeighbors;
        let enabled = always
            || self
                .store
                .config
                .preferences()
                .is_ok_and(|preferences| preferences.overflow_hud_warning);
        if !enabled {
            return;
        }

        let window_label = self.window_label(window);

        let message = if policy == OverflowPolicy::Float {
            HudMessage::SizeLimitFloated {
                window: &window_label,
            }
        } else {
            HudMessage::OverflowApplied {
                policy,
                window: &window_label,
            }
        };
        let message = HudNotice::new(message, &self.localizer);
        self.push_feedback(message);
    }

    /// Capture the cause before Preferences rolls back the proposed size.
    pub(in crate::wiring) fn room_error(&self, output: OutputId, error: &CoreError) -> AppError {
        let failure = AppError::command(error);
        if !error.is_size_refusal() {
            return failure;
        }
        let name = self
            .translator
            .output_names()
            .get(&output)
            .cloned()
            .unwrap_or_default();
        failure.with_room(name, configured_minimum_exceeds(&self.state, output))
    }

    /// A command outside the Preferences window reports a refusal through the notifier.
    pub(crate) fn notify_room_error(&mut self, error: &AppError) {
        if let Some(notice) = error.room_notice(&self.localizer) {
            self.push_feedback(notice);
        }
    }

    /// Tells the user that the windows of `output` do not fit and none of them can leave, or
    /// that the minimum size of the preferences is what does not fit.
    pub(in crate::wiring) fn announce_windows_do_not_fit(&mut self, output: OutputId) {
        if self.state.presentation_mode {
            return;
        }
        let names = self.translator.output_names();
        let name = names.get(&output).map_or("", String::as_str);
        let message = if configured_minimum_exceeds(&self.state, output) {
            HudMessage::MinimumSizeDoesNotFit { output: name }
        } else {
            HudMessage::WindowsDoNotFit { output: name }
        };
        let notice = HudNotice::new(message, &self.localizer);
        self.push_feedback(notice);
    }

    /// Applies the overflow policy to the windows of `output` that do not fit.
    ///
    /// The layout failed because the learned minimums need more room than the
    /// output has. The policy decides what happens to the window that
    /// [`window_to_take_out`] picks.
    ///
    /// A window the overflow handling is already busy with is left alone: the
    /// policy was applied to it once, and the re-tile that follows settles it.
    pub(in crate::wiring) fn apply_overflow_policy_for_output(
        &mut self,
        output: OutputId,
    ) -> Result<(), EffectFailure> {
        let window = if configured_minimum_exceeds(&self.state, output) {
            None
        } else {
            window_to_take_out(&self.state, output)
        };
        let Some(window) = window else {
            // This output keeps the frames it has.
            if self.overflow.note_stuck(output, true) {
                self.announce_windows_do_not_fit(output);
            }
            return Ok(());
        };
        if self.overflow.is_handled(window) {
            return Ok(());
        }

        self.apply_overflow_policy(window, LearnedMinimum::default())?;
        Ok(())
    }
}

/// What the overflow warning calls a window: its title, stripped of control
/// and bidi characters and cut (any X client sets it, up to 64 KiB), or its id
/// when the title is empty.
pub(in crate::wiring) fn hud_window_label(title: &str, window: WindowId) -> String {
    let label = sanitize_text(title, WINDOW_LABEL_MAX_CHARS);
    if label.is_empty() {
        window.raw().to_string()
    } else {
        label
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hostile_title_reaches_the_overflow_hud_cleaned_and_cut() {
        let title = format!("Bank\u{202e}\u{2028}\u{1b}[2J{}", "A".repeat(64 * 1024));
        let label = hud_window_label(&title, WindowId::new(7));
        assert_eq!(
            label,
            format!("Bank[2J{}…", "A".repeat(WINDOW_LABEL_MAX_CHARS - 7))
        );
        assert_eq!(label.chars().count(), WINDOW_LABEL_MAX_CHARS + 1);

        let hud = tessera_ui::hud_text(
            HudMessage::OverflowApplied {
                policy: OverflowPolicy::default(),
                window: &label,
            },
            &tessera_i18n::Localizer::with_locale("en"),
        );
        assert!(
            !hud.chars()
                .any(|c| c == '\u{202e}' || c == '\u{2028}' || c == '\u{1b}')
        );
        assert!(hud.chars().count() < 200, "{}", hud.chars().count());
    }

    #[test]
    fn a_title_of_only_hostile_characters_falls_back_to_the_window_id() {
        assert_eq!(hud_window_label("\u{202e}\n", WindowId::new(7)), "7");
        assert_eq!(hud_window_label("", WindowId::new(7)), "7");
    }
}
