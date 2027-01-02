// SPDX-License-Identifier: GPL-3.0-or-later
//! Reading the session, and the autostart state it caches.

use super::*;

impl App {
    /// The localizer for the resolved startup language.
    pub fn localizer(&self) -> &Localizer {
        &self.localizer
    }

    /// Recreates the session localizer for `tag` after a runtime language
    /// switch and returns the normalized locale.
    ///
    /// Everything the session renders afterwards (preferences snapshots,
    /// feedback, announcements) speaks the new language; a tag this build does
    /// not ship degrades to English.
    pub(in crate::wiring) fn set_locale(&mut self, tag: &str) -> &'static str {
        self.localizer = Localizer::with_locale(tag);
        self.localizer.locale()
    }

    /// The configuration loaded at startup.
    pub fn config(&self) -> &AppConfig {
        &self.store.config
    }

    /// The core state built from the configuration.
    pub fn state(&self) -> &Session {
        &self.state
    }

    /// The conciliator's decision for the latest reconciliation: the
    /// requests it sent, the orders the observation fails, the frames the
    /// window manager explained and the requests still awaited.
    pub fn last_reconciliation(&self) -> &Reconciliation {
        self.frames.reconciliation()
    }

    /// The orders the latest reconciliation found unsatisfied, whether
    /// corrected in it or given up.
    pub fn divergences(&self) -> Vec<tessera_core::conciliation::Divergence> {
        self.frames.reconciliation().divergences.clone()
    }

    /// The orders the conciliator holds now (window, order, attempts, wait,
    /// outcome, whether given up, whether the window is slow). Reads only.
    pub fn orders_view(&self) -> Vec<tessera_core::conciliation::OrderView> {
        self.frames.conciliator.orders_view(self.clock.now())
    }

    /// The frames the latest reconciliation found explained by the window
    /// manager's answer (clamped, rejected or suppressed).
    pub fn geometry_outcomes(&self) -> Vec<SettleOutcome> {
        self.frames.reconciliation().explained.clone()
    }

    /// Replaces the session's time source with an injectable clock.
    pub fn set_clock(&mut self, clock: Box<dyn Clock>) {
        self.clock = clock;
    }

    /// Replaces the post-rename directory-flush callback used when persisting configuration.
    pub fn set_directory_flush(&mut self, flush: fn(&std::path::Path) -> std::io::Result<()>) {
        self.store.set_directory_flush(flush);
    }

    /// The selected backend session.
    pub fn backend(&self) -> &BackendSession {
        &self.backend
    }

    /// Operations tiling needs that the selected backend does not expose.
    ///
    /// A non-empty list means the session opened in diagnostic mode:
    /// tiling is off and the Debug tab lists what is missing.
    pub fn missing_tiling_operations(&self) -> Vec<tessera_backend::BackendOperation> {
        self.backend
            .capabilities()
            .operations()
            .missing_tiling_requirements()
    }

    /// Output labels and their internal core ids for the preferences model.
    pub fn output_names(&self) -> Vec<(OutputId, String)> {
        self.translator
            .output_names()
            .iter()
            .map(|(id, name)| (*id, name.clone()))
            .collect()
    }

    /// What changed in the session since the last call, for an open preferences window; the
    /// call clears it.
    pub fn take_preferences_changes(&mut self) -> SessionChanges {
        self.compare_preferences_values();
        self.preferences_changes.take()
    }

    /// Records [`SessionChange::Values`] when a value the preferences show is no longer the one
    /// of the last call. Comparing here catches every input, so none has to announce its change.
    pub(in crate::wiring) fn compare_preferences_values(&mut self) {
        let waiting = crate::platform::integration_deadline().is_some();
        let reached = !self.backend.capabilities().operations().is_empty();
        self.compare_integration_values(reached, waiting);
    }

    pub(super) fn compare_integration_values(&mut self, reached: bool, waiting: bool) {
        let state = &self.state;
        if self.preferences_seen.as_ref().is_some_and(|seen| {
            seen.welcome == self.welcome()
                && seen.waiting == waiting
                && seen.reached == reached
                && seen.workspace == state.workspace
                && seen.policy == state.policy
                && seen.layouts == *state.layouts()
                && seen.profile_covers == *state.profile_covers()
                && seen.last_write_failure == self.store.last_write_failure
                && seen.config == self.store.config
        }) {
            return;
        }
        let seen = PreferencesSeen {
            last_write_failure: self.store.last_write_failure.clone(),
            welcome: self.welcome(),
            reached,
            waiting,
            workspace: state.workspace,
            policy: Arc::clone(&state.policy),
            layouts: state.layouts().clone(),
            profile_covers: state.profile_covers().clone(),
            config: self.store.config.clone(),
        };
        // The first reading is what a window opens with, not a change.
        if self.preferences_seen.replace(seen).is_some() {
            self.record_preferences_change(SessionChange::Values);
        }
    }

    /// Records that `change` happened in the session, so the poller tells an open preferences
    /// window.
    pub(crate) fn record_preferences_change(&mut self, change: SessionChange) {
        self.preferences_changes.insert(change);
    }

    /// Takes the effects produced since the previous drain.
    pub(crate) fn drain_effects(&mut self) -> Vec<Effect> {
        std::mem::take(&mut self.effects)
    }

    /// Takes localized geometry feedback waiting for the HUD.
    pub fn drain_feedback(&mut self) -> Vec<HudNotice> {
        std::mem::take(&mut self.feedback)
    }

    /// Backend snapshots observed so far.
    pub(crate) fn observation_count(&self) -> u64 {
        self.state.observed_seq.raw()
    }

    /// Whether the session waits for a validated snapshot and dispatches no mutation.
    pub(crate) fn resync_required(&self) -> bool {
        self.state.validity.resync_required()
    }

    /// Whether start-at-login is verified as enabled.
    pub fn autostart_enabled(&self) -> bool {
        self.host.autostart.is_enabled()
    }

    /// What the platform verified about start-at-login; `Unavailable` when it could
    /// not be read, which is not the same as off.
    pub fn autostart_state(&self) -> &AutostartState {
        &self.host.autostart
    }

    /// What changes start at login; its errors speak the language of the session.
    pub(crate) fn autostart_provider(
        &self,
    ) -> Result<Box<dyn tessera_ui::autostart::AutostartProvider>, AppError> {
        (self.host.services.autostart)(self.localizer().locale())
    }

    /// Updates the cached autostart status.
    pub(crate) fn set_autostart_enabled(&mut self, enabled: bool) {
        self.set_autostart_state(if enabled {
            AutostartState::Enabled
        } else {
            AutostartState::Disabled
        });
    }

    /// Caches what the platform verified, unreadable included.
    pub(crate) fn set_autostart_state(&mut self, state: AutostartState) {
        self.host.autostart = state;
    }

    /// Re-reads start-at-login while the system still waits for the user to
    /// approve it. Any other state is left as cached: reading it can be costly
    /// (a service-manager call), and only this one changes behind the app's back.
    pub(crate) fn recheck_pending_autostart(
        &mut self,
        provider: &dyn tessera_ui::autostart::AutostartProvider,
    ) {
        if matches!(
            self.host.autostart,
            AutostartState::Unavailable {
                reason: AutostartError::ApprovalRequired
            }
        ) {
            self.host.autostart = provider.state();
        }
    }
}
