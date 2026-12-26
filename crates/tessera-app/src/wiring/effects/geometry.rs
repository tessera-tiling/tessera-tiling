// SPDX-License-Identifier: GPL-3.0-or-later
//! What the backend answers to a frame request: feedback, settle and the operation trace.

use super::*;

impl App {
    /// Records the answer of a synchronous frame request and reports only
    /// terminal mismatches, as the backend suppresses repeated identical
    /// requests after a clamp or refusal.
    ///
    /// The answer came after the latest inventory read, so the conciliator
    /// learns it with the next read (see [`App::capture`]).
    pub(super) fn record_geometry_feedback(&mut self, outcome: tessera_backend::GeometryOutcome) {
        // The synchronous answer is the confirmation: no event follows it.
        self.diagnostics.record_geometry_event(&outcome);
        if outcome.status == GeometryStatus::Rejected {
            self.monitors.refused(&self.state, outcome.window);
        }
        self.diagnostics.record_geometry_finalized(&outcome);
        let settled = settle_outcome(outcome);
        frame_conciliation::trace::log_settle(&self.localizer, &settled);
        self.frames.record_unobserved(settled);
        if self.state.presentation_mode
            || !self
                .store
                .config
                .preferences()
                .is_ok_and(|preferences| preferences.overflow_hud_warning)
        {
            return;
        }
        if !outcome.is_terminal_mismatch() {
            return;
        }

        let requested = rect_code(outcome.requested);
        let effective = rect_code(outcome.effective);
        let message = match outcome.status {
            GeometryStatus::Rejected | GeometryStatus::Suppressed => HudNotice::new(
                HudMessage::GeometryRejected {
                    layout: self
                        .state
                        .window(outcome.window)
                        .map_or(self.state.effective(None).layout(), |window| {
                            self.state.effective(Some(window.output())).layout()
                        }),
                },
                &self.localizer,
            ),
            GeometryStatus::Clamped => HudNotice::new(
                HudMessage::GeometryAdjusted {
                    requested: &requested,
                    effective: &effective,
                },
                &self.localizer,
            ),
            GeometryStatus::Applied => return,
        };
        self.feedback.push(message);
    }

    /// Carries out the give-ups the latest reconciliation reports, each once
    /// per generation of its order (the conciliator decides that and what
    /// each one means, see [`GiveUpAction`]): a refusal that teaches a window
    /// minimum goes to the overflow handling, which re-tiles, and the rest is
    /// announced on the HUD.
    pub(super) fn react_to_give_ups(&mut self) -> Result<(), EffectFailure> {
        for give_up in self.frames.reconciliation().give_up.clone() {
            frame_conciliation::trace::log_give_up(&self.localizer, &give_up.divergence);
            if let tessera_core::conciliation::GiveUpAction::Teach(refusal) = give_up.action {
                self.react_to_geometry(tessera_backend::GeometryOutcome::new(
                    refusal.window,
                    refusal.requested,
                    refusal.effective,
                    GeometryStatus::Rejected,
                ))?;
                continue;
            }
            let window = give_up.window;
            let app = self
                .window_app_label(window)
                .unwrap_or_else(|| window_code(window));
            self.push_feedback(HudNotice::new(
                HudMessage::WindowNotPlaced { app: &app },
                &self.localizer,
            ));
        }
        Ok(())
    }

    /// The name a diagnostic gives a window: its `WM_CLASS` class, or its
    /// instance when it has no class; `None` when it publishes neither.
    /// Any X client sets both, so the name is stripped of control and bidi
    /// characters and cut before it reaches the HUD, a rule row or an error.
    pub(in crate::wiring) fn window_app(&self, window: WindowId) -> Option<String> {
        let identity = &self.state.window(window)?.observed.identity;
        identity
            .app_names
            .first()
            .map(|name| sanitize_text(name, WINDOW_LABEL_MAX_CHARS))
            .filter(|name| !name.is_empty())
            .or_else(|| {
                [&*identity.class, &*identity.instance]
                    .into_iter()
                    .map(|name| sanitize_text(name, WINDOW_LABEL_MAX_CHARS))
                    .find(|name| !name.is_empty())
            })
    }

    /// [`Self::window_app`] as the desktop shows it to the user, where it knows a name for it.
    pub(in crate::wiring) fn window_app_label(&self, window: WindowId) -> Option<String> {
        self.window_app(window).map(|id| {
            self.backend
                .application_name_provider()
                .and_then(|provider| provider.application_name(None, &id))
                .map(|name| sanitize_text(&name, WINDOW_LABEL_MAX_CHARS))
                .filter(|name| !name.is_empty())
                .unwrap_or(id)
        })
    }

    /// Hands the conciliator the answer to a frame request that the latest
    /// inventory read already covers: a `GeometryReconciled` event, drained
    /// in the same backend tick as that read.
    pub(in crate::wiring) fn record_geometry_settle(
        &mut self,
        outcome: tessera_backend::GeometryOutcome,
    ) -> tessera_core::conciliation::Verdict {
        self.diagnostics.record_geometry_finalized(&outcome);
        let settled = settle_outcome(outcome);
        frame_conciliation::trace::log_settle(&self.localizer, &settled);
        self.frames.record_settle(settled)
    }

    /// The correlated request-id -> event -> final trail of geometry
    /// operations, for diagnostics and deterministic tests.
    pub fn operation_trace(&self) -> &tessera_backend::operation::OperationTrace {
        self.diagnostics.operation_trace()
    }

    /// Replaces the trace's clock, for deterministic tests.
    pub fn set_operation_clock(&mut self, clock: std::sync::Arc<dyn Clock>) {
        self.diagnostics.set_operation_clock(clock);
    }

    /// Starts the operation trace (`trace-<name>.ndjson`,
    /// `latency-metrics.csv`) under `dir`, stamped by `clock`.
    pub fn enable_operation_trace(
        &mut self,
        dir: &std::path::Path,
        name: &str,
        clock: std::sync::Arc<dyn Clock>,
    ) -> std::io::Result<()> {
        self.diagnostics
            .enable_operation_trace(dir, name, clock, self.localizer.locale())
    }
}

/// The conciliator's form of a backend geometry answer.
pub(in crate::wiring) fn settle_outcome(
    outcome: tessera_backend::GeometryOutcome,
) -> SettleOutcome {
    SettleOutcome {
        window: outcome.window,
        requested: outcome.requested,
        effective: outcome.effective,
        status: match outcome.status {
            GeometryStatus::Applied => SettleStatus::Applied,
            GeometryStatus::Clamped => SettleStatus::Clamped,
            GeometryStatus::Rejected => SettleStatus::Rejected,
            GeometryStatus::Suppressed => SettleStatus::Suppressed,
        },
    }
}
