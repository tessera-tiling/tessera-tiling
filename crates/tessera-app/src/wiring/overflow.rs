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
use tessera_core::overflow::{
    LearnedMinimum, OverflowAction, OverflowPolicy, floors_fit, resolve_for_window, slot_size,
};
use tessera_core::text::{WINDOW_LABEL_MAX_CHARS, sanitize_text};

use crate::wiring::frame_conciliation::trace::RelayoutCause;
use crate::wiring::*;

const LOG_OVERFLOW_LEARNED_WINDOW_MINIMUM_SIZE: &str =
    "log-debug-overflow-learned-window-minimum-size";

const LOG_OVERFLOW_IGNORED_MOVE: &str = "log-warning-overflow-ignored-move";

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
        let verdict = self.record_geometry_settle(outcome);
        self.learn_ceiling(outcome);
        self.apply_verdict(outcome, verdict)
    }

    /// Reacts to an answer the conciliator already knows: a clamp teaches the
    /// floor, a refusal schedules a retile. The caller records the settle.
    pub(in crate::wiring) fn react_to_geometry(
        &mut self,
        outcome: tessera_backend::GeometryOutcome,
    ) -> Result<(), EffectFailure> {
        self.learn_ceiling(outcome);
        self.apply_verdict(
            outcome,
            Verdict::of(crate::wiring::effects::geometry::settle_outcome(outcome)),
        )
    }

    /// Judges an answer for a ceiling the window keeps (see
    /// `tessera_core::conciliation::CeilingWitness`) and retiles the output when
    /// the ceiling the layout sees changed: learned, or a confirming request
    /// that must reach the window.
    fn learn_ceiling(&mut self, outcome: tessera_backend::GeometryOutcome) {
        // A backend that declares size limits is the authority: ceilings are learned from
        // clamps only where it cannot declare them (macOS, until KWin and GNOME are probed).
        if self.backend.window_size_limits().is_ok() {
            return;
        }
        let settled = crate::wiring::effects::geometry::settle_outcome(outcome);
        if !matches!(
            settled.status,
            tessera_core::conciliation::SettleStatus::Applied
                | tessera_core::conciliation::SettleStatus::Clamped
        ) {
            return;
        }
        let before = self.state.maximum_ceiling(outcome.window);
        self.state.observe_clamp(outcome.window, settled);
        if self.state.maximum_ceiling(outcome.window) != before
            && let Some(output) = self.state.window(outcome.window).map(Window::output)
        {
            self.push_retile(output, RelayoutCause::WindowTopology);
        }
    }

    /// Applies what the conciliator concluded from `outcome`: the floor it
    /// teaches or caps, and the single retile a refusal schedules. The
    /// judgment is the conciliator's; this only changes the session's state.
    fn apply_verdict(
        &mut self,
        outcome: tessera_backend::GeometryOutcome,
        verdict: Verdict,
    ) -> Result<(), EffectFailure> {
        let floor = match verdict {
            Verdict::Fits(size) => {
                // The frame the manager accepted retires the pending retile.
                self.overflow.frame_applied(outcome.window);
                // A frame the manager applied proves the floor wrong when it is smaller.
                let before = self.state.learned_minimum(outcome.window);
                self.state.cap_learned_minimum(outcome.window, size);
                // The same frame proves a learned ceiling wrong when it is larger.
                let accepted_max = tessera_core::overflow::LearnedMaximum {
                    width: size.width,
                    height: size.height,
                };
                self.state
                    .raise_learned_maximum(outcome.window, accepted_max);
                if self.state.learned_minimum(outcome.window) != before {
                    self.frames
                        .conciliator
                        .reopen(outcome.window, outcome.requested);
                    if let Some(output) = self.state.window(outcome.window).map(Window::output)
                        && self
                            .state
                            .windows
                            .values()
                            .any(|w| w.model.floating_by_overflow)
                    {
                        self.push_retile(output, RelayoutCause::WindowTopology);
                    }
                }
                return Ok(());
            }
            // Nothing is learned, so the layout must not retile and lose the
            // answer that explains the frame.
            Verdict::Nothing => return Ok(()),
            Verdict::Refused { floor, ceiling } => {
                if let Some(maximum) = ceiling {
                    self.state.record_learned_maximum(outcome.window, maximum);
                }
                floor
            }
        };
        if let Some(minimum) = floor
            && self
                .state
                .learn_floor(outcome.window, outcome.requested, minimum)
        {
            tracing::debug!(
                window = ?outcome.window,
                width = minimum.width,
                height = minimum.height,
                "{}",
                self.localizer.text(LOG_OVERFLOW_LEARNED_WINDOW_MINIMUM_SIZE)
            );
        }

        // A refilled conciliator budget expires the pending retile.
        self.overflow.observe_budget(
            outcome.window,
            outcome.requested,
            self.frames
                .conciliator
                .generation(outcome.window, &Order::Frame(outcome.requested)),
        );

        // At most one retile per refusal: a second refusal for the same
        // window arrives before the first retile was applied, and the manager
        // would refuse it again.
        if !self.overflow.schedule(outcome.window) {
            return Ok(());
        }

        let required_width = self
            .state
            .learned_minimum(outcome.window)
            .map_or(0, |minimum| minimum.width);
        self.apply_overflow_policy(
            outcome.window,
            required_width,
            self.refused_slot(outcome.window, outcome.requested),
        )
    }

    /// The space `window` must not be offered again after it refused the frame `requested`.
    fn refused_slot(&self, window: WindowId, requested: Rect) -> LearnedMinimum {
        if self.custom_layout().is_some() {
            // The readmission judges by the native layout and a custom one gives other frames:
            // what counts as larger later is the native slot of today.
            return self
                .state
                .window(window)
                .and_then(|snapshot| slot_size(&self.state, snapshot.output(), window))
                .unwrap_or_default();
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
        required_width: u32,
        refused: LearnedMinimum,
    ) -> Result<(), EffectFailure> {
        // The window is now the overflow handling's business: a layout that
        // fails again for it is reported, never handled a second time.
        self.overflow.handle(window);
        let policy = self.overflow_policy();
        let Some(snapshot) = self.state.window(window) else {
            return Ok(());
        };
        let source = snapshot.output();
        let action = resolve_for_window(&self.state, window, policy, required_width);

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

    /// Takes `window` out of the tiling and leaves it floating due to overflow.
    fn float_window(&mut self, window: WindowId, refused: LearnedMinimum) {
        if let Some(snapshot) = self.state.window_mut(window) {
            snapshot.model.floating_by_overflow = true;
            snapshot.model.overflow_refused = refused;
        }
        self.overflow.note_floated(window);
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
    fn announce_overflow(&mut self, window: WindowId, policy: OverflowPolicy) {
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

    /// Applies the overflow policy to the windows of `output` that do not fit.
    ///
    /// The layout failed because the learned minimums need more room than the
    /// output has. The window with the largest floor is the one that cannot be
    /// tiled, so the policy decides what happens to it.
    ///
    /// A window the overflow handling is already busy with is left alone: the
    /// policy was applied to it once, and the re-tile that follows settles it.
    pub(in crate::wiring) fn apply_overflow_policy_for_output(
        &mut self,
        output: OutputId,
    ) -> Result<(), EffectFailure> {
        let candidates: Vec<(WindowId, u32)> = self
            .state
            .windows
            .values()
            .filter(|window| window.output() == output && self.state.is_window_tiled(window))
            .map(|window| (window.id(), self.state.minimum_floor(window.id()).width))
            .filter(|(_, width)| *width > 0)
            .collect();
        // The largest floor is the most constrained window; the lowest id wins a tie.
        let Some((window, required_width)) = candidates
            .into_iter()
            .max_by_key(|(id, width)| (*width, std::cmp::Reverse(id.raw())))
            .filter(|(window, _)| !self.overflow.is_handled(*window))
        else {
            // Either nothing was learned (the configured minimum size is the
            // one that does not fit) or the policy already handled this
            // window. Either way, this output keeps the frames it has.
            return Ok(());
        };

        self.apply_overflow_policy(window, required_width, LearnedMinimum::default())?;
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
