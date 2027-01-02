// SPDX-License-Identifier: GPL-3.0-or-later
//! What the session could not observe or restore, kept for the Debug tab.

use super::operation_trace::TraceFiles;
use std::path::Path;
use std::sync::Arc;
use tessera_backend::operation::{
    Clock, DiagnosticCode, OperationId, OperationTrace, SystemClock, TraceStage,
};
use tessera_backend::{BackendSlug, GeometryOutcome, ObservationFailure, ObservationStage};
use tessera_config::ConfigDiagnostic;
use tessera_core::backoff::MAX_WARNED_FAILURES;
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::model::{IdentityField, RuleSelector};
use tessera_core::rules::WindowRule;
use tessera_i18n::Localizer;

use super::WorkspaceWarning;

/// A rule selects by a field its backend never fills, so it never matches.
pub(super) const CONFIG_RULE_SELECTOR_UNSUPPORTED: tessera_i18n::Message =
    tessera_i18n::ids::ERROR_CONFIG_RULE_SELECTOR_UNSUPPORTED;

const LOG_DIAGNOSTICS_OBSERVATION_FAILED: &str = "log-warning-diagnostics-observation-failed";

/// The Fluent arguments of [`CONFIG_RULE_SELECTOR_UNSUPPORTED`]: the selector
/// `field` and the `backend` that never fills it.
pub(super) fn unsupported_selector_args(
    field: IdentityField,
    backend: BackendSlug,
) -> Vec<(&'static str, String)> {
    vec![
        ("field", field.as_str().to_owned()),
        ("backend", backend.as_str().to_owned()),
    ]
}

/// The observation failures of the latest tick, the warnings of the
/// per-workspace layouts that could not be restored, and those of the
/// workspace assignment rules that name a workspace the session does not have.
///
/// The session records failures here and the Debug tab reads them. The
/// fallbacks stay where they are; a
/// failure is reported here, not repaired.
pub(crate) struct Diagnostics {
    observation_failures: Vec<ObservationFailure>,
    /// Failures that already emitted a warning, so a repeating failure does
    /// not reload catalogs or spam the log on every tick.
    warned_failures: Vec<ObservationFailure>,
    /// The unsupported rule selectors the last config load already warned
    /// about, so a reload that keeps a rule does not warn again.
    warned_selectors: Vec<RuleSelector>,
    workspace_layout_warnings: Vec<WorkspaceWarning>,
    /// One warning for each open window a rule sent to a missing workspace.
    assignment_warnings: Vec<WorkspaceWarning>,
    /// The correlated request-id -> event -> final trail of geometry
    /// operations, stamped by an injectable clock so tests stay
    /// deterministic.
    operation_trace: OperationTrace,
    /// In-flight geometry operations keyed by their requested frame, so a
    /// later `GeometryReconciled` event can find the `OperationId` its
    /// `Sent` stage was recorded under. `Rect` has no `Hash`, so this is a
    /// linear scan; the list holds only frames still awaiting an answer.
    pending_geometry_operations: Vec<(OperationId, WindowId, Rect)>,
    /// The clock the trace stamps with; `SystemClock` in production,
    /// replaced by `FakeClock` in deterministic tests.
    operation_clock: Arc<dyn Clock>,
    /// The opt-in operation trace; `None` when disabled.
    trace_files: Option<TraceFiles>,
    /// Monotonic counter for fresh `OperationId`s.
    next_operation_id: u64,
}

impl Default for Diagnostics {
    fn default() -> Self {
        Self {
            observation_failures: Vec::new(),
            warned_failures: Vec::new(),
            warned_selectors: Vec::new(),
            workspace_layout_warnings: Vec::new(),
            assignment_warnings: Vec::new(),
            operation_trace: OperationTrace::new(),
            pending_geometry_operations: Vec::new(),
            operation_clock: Arc::new(SystemClock),
            trace_files: None,
            next_operation_id: OperationId::FIRST.0,
        }
    }
}

impl Diagnostics {
    /// Takes the failures a tick reported in place of the previous ones. A window the backend
    /// gave up reading is warned about in the log once, however many ticks repeat it.
    pub(super) fn replace_observation_failures(
        &mut self,
        failures: Vec<ObservationFailure>,
        localizer: &Localizer,
    ) {
        for failure in failures
            .iter()
            .filter(|failure| failure.stage == ObservationStage::WindowRead)
        {
            self.warn_once(failure, localizer);
        }
        self.observation_failures = failures;
    }

    /// Records an observation failure once, however often it repeats.
    pub(super) fn record_observation_failure(
        &mut self,
        stage: ObservationStage,
        detail: String,
        localizer: &Localizer,
    ) {
        let failure = ObservationFailure { stage, detail };
        self.warn_once(&failure, localizer);
        if !self.observation_failures.contains(&failure) {
            self.observation_failures.push(failure);
        }
    }

    fn warn_once(&mut self, failure: &ObservationFailure, localizer: &Localizer) {
        if !self.warned_failures.contains(failure) {
            tracing::warn!(stage = ?failure.stage, detail = failure.detail, "{}", localizer.text(LOG_DIAGNOSTICS_OBSERVATION_FAILED));
            // shortcut: re-warns after the history bound; key by window if the log spams.
            if self.warned_failures.len() >= MAX_WARNED_FAILURES {
                self.warned_failures.clear();
            }
            self.warned_failures.push(failure.clone());
        }
    }

    /// Reports, once per selector the load or reload returns a diagnostic for,
    /// the entries whose selectors `backend` never fills (so the entry can
    /// never match). An entry's selectors match as alternatives, so an entry is
    /// judged whole: one a `backend` field, the `any` field or a legacy `id`
    /// can match is portable and silent. A selector that stays in the rules
    /// across a reload is not reported again; one that leaves and returns is.
    pub(super) fn warn_unsupported_selectors(
        &mut self,
        entries: &[Vec<WindowRule>],
        backend: BackendSlug,
        primary_identity_field: IdentityField,
    ) -> Vec<ConfigDiagnostic> {
        let mut unsupported: Vec<RuleSelector> = Vec::new();
        for entry in entries {
            let reachable = entry.iter().any(|rule| {
                rule.selector.as_ref().is_none_or(|selector| {
                    selector.field == IdentityField::Any
                        || selector.field == primary_identity_field
                        || selector.field == IdentityField::ProcessName
                })
            });
            if reachable {
                continue;
            }
            for selector in entry.iter().filter_map(|rule| rule.selector.as_ref()) {
                if !unsupported.contains(selector) {
                    unsupported.push(selector.clone());
                }
            }
        }
        let reported = unsupported
            .iter()
            .filter(|selector| !self.warned_selectors.contains(selector))
            .map(|selector| ConfigDiagnostic {
                code: CONFIG_RULE_SELECTOR_UNSUPPORTED.as_str().to_owned(),
                field: Some(selector.field.as_str().to_owned()),
                detail: selector.pattern.to_string(),
                args: unsupported_selector_args(selector.field, backend),
            })
            .collect();
        self.warned_selectors = unsupported;
        reported
    }

    /// The selectors the configured rules use and the backend never fills.
    pub(super) fn unsupported_selectors(&self) -> &[RuleSelector] {
        &self.warned_selectors
    }

    /// The failure of the inventory read itself, when there is one.
    pub(super) fn inventory_failure(&self) -> Option<&ObservationFailure> {
        self.observation_failures
            .iter()
            .find(|failure| failure.stage == ObservationStage::Snapshot)
    }

    pub(super) fn observation_failures(&self) -> &[ObservationFailure] {
        &self.observation_failures
    }

    /// Forgets the layout warnings, before the saved layouts are read again.
    pub(super) fn clear_workspace_layout_warnings(&mut self) {
        self.workspace_layout_warnings.clear();
    }

    /// A saved layout names a workspace the session does not have.
    pub(super) fn warn_workspace_out_of_range(&mut self, index: u32) {
        self.workspace_layout_warnings
            .push(WorkspaceWarning::LayoutIndexOutOfRange { index });
    }

    pub(super) fn workspace_layout_warnings(&self) -> &[WorkspaceWarning] {
        &self.workspace_layout_warnings
    }

    /// Keeps the warnings an observation's assignments left, across
    /// observations.
    pub fn add_assignment_warnings(&mut self, warnings: Vec<WorkspaceWarning>) {
        self.assignment_warnings.extend(warnings);
    }

    /// The assignment rules that named a workspace the window cannot go to.
    pub fn assignment_warnings(&self) -> &[WorkspaceWarning] {
        &self.assignment_warnings
    }

    /// Forgets the assignment warnings of the windows that no longer exist,
    /// so the list never names more windows than are open.
    pub fn retain_assignment_warnings(&mut self, mut keep: impl FnMut(WindowId) -> bool) {
        self.assignment_warnings.retain(|warning| match *warning {
            WorkspaceWarning::AssignmentOutOfRange { window, .. }
            | WorkspaceWarning::AssignmentWithoutWorkspaces { window }
            | WorkspaceWarning::AssignmentCapability { window, .. }
            | WorkspaceWarning::AssignmentAmbiguousMonitor { window } => keep(window),
            WorkspaceWarning::LayoutIndexOutOfRange { .. } => true,
        });
    }

    /// Evicts in-flight geometry operations for windows that are no longer
    /// present, preventing unbound growth when a window vanishes before its
    /// outcome arrives.
    pub(super) fn retain_geometry_pending(&mut self, mut keep: impl FnMut(WindowId) -> bool) {
        let now = self.operation_clock.trace_now();
        let trace_files = &mut self.trace_files;
        self.pending_geometry_operations.retain(|(id, window, _)| {
            let kept = keep(*window);
            if !kept && let Some(trace) = trace_files {
                trace.ended(*id, DiagnosticCode::ExternalChange, now);
            }
            kept
        });
    }

    #[cfg(test)]
    pub(super) fn pending_geometry_operations_count(&self) -> usize {
        self.pending_geometry_operations.len()
    }

    /// Records a geometry dispatch before the backend receives it.
    pub(super) fn record_geometry_dispatched(
        &mut self,
        window: WindowId,
        requested: Rect,
    ) -> OperationId {
        let now = self.operation_clock.trace_now();
        // A newer frame replaces the older one for the window: only X11
        // reconciles, so without this the list would outgrow the windows.
        let trace_files = &mut self.trace_files;
        self.pending_geometry_operations.retain(|(id, w, _)| {
            let kept = *w != window;
            if !kept && let Some(trace) = trace_files {
                trace.ended(*id, DiagnosticCode::Superseded, now);
            }
            kept
        });
        let operation_id = OperationId(self.next_operation_id);
        self.next_operation_id = self.next_operation_id.saturating_add(1);
        self.operation_trace
            .record(operation_id, TraceStage::Sent, &*self.operation_clock);
        if let Some(trace) = &mut self.trace_files {
            trace.sent(operation_id, window, requested, now);
        }
        self.pending_geometry_operations
            .push((operation_id, window, requested));
        operation_id
    }

    /// Retires a request the backend did not accept.
    pub(super) fn record_geometry_failed(&mut self, id: OperationId) {
        self.pending_geometry_operations
            .retain(|(pending, _, _)| *pending != id);
        self.operation_trace
            .record(id, TraceStage::Final, &*self.operation_clock);
        if let Some(trace) = &mut self.trace_files {
            trace.ended(
                id,
                DiagnosticCode::RequestFailed,
                self.operation_clock.trace_now(),
            );
        }
    }

    /// Records the arrival of the matching `GeometryReconciled` event. Its
    /// `effective` is the frame the backend re-read from the server once the
    /// request settled (the `GeometryOutcome` contract), so the event is
    /// preceded by that reread.
    pub(super) fn record_geometry_event(&mut self, outcome: &GeometryOutcome) {
        if let Some(operation_id) = self.find_pending(outcome.window, outcome.requested) {
            self.operation_trace
                .record(operation_id, TraceStage::Event, &*self.operation_clock);
            if let Some(trace) = &mut self.trace_files {
                let now = self.operation_clock.trace_now();
                // A backend that does not date them leaves the drain instant, the latest they can be.
                trace.reread(
                    operation_id,
                    outcome.effective,
                    outcome.read_at.unwrap_or(now),
                );
                trace.event(operation_id, outcome, outcome.signalled_at.unwrap_or(now));
            }
        }
    }

    /// Records the re-read frame a synchronous backend answered with.
    pub(super) fn record_geometry_reread(&mut self, window: WindowId, outcome: &GeometryOutcome) {
        if let Some(operation_id) = self.find_pending(window, outcome.requested)
            && let Some(trace) = &mut self.trace_files
        {
            let at = outcome
                .read_at
                .unwrap_or_else(|| self.operation_clock.trace_now());
            trace.reread(operation_id, outcome.effective, at);
        }
    }

    /// Records the conciliation's conclusion for the matching operation,
    /// retiring it from the pending list.
    pub(super) fn record_geometry_finalized(&mut self, outcome: &GeometryOutcome) {
        if let Some(index) = self.pending_index(outcome.window, outcome.requested) {
            let (operation_id, _, _) = self.pending_geometry_operations.remove(index);
            self.operation_trace
                .record(operation_id, TraceStage::Final, &*self.operation_clock);
            if let Some(trace) = &mut self.trace_files {
                trace.finalized(operation_id, outcome, self.operation_clock.trace_now());
            }
        }
    }

    /// Closes the matching operation as an external change: the user's
    /// pointer, not the window manager, decided the frame it reports.
    pub(super) fn record_geometry_external_change(&mut self, outcome: &GeometryOutcome) {
        if let Some(index) = self.pending_index(outcome.window, outcome.requested) {
            let (operation_id, _, _) = self.pending_geometry_operations.remove(index);
            self.operation_trace
                .record(operation_id, TraceStage::Final, &*self.operation_clock);
            if let Some(trace) = &mut self.trace_files {
                trace.ended(
                    operation_id,
                    DiagnosticCode::ExternalChange,
                    self.operation_clock.trace_now(),
                );
            }
        }
    }

    /// Starts the operation trace; the trace and deadlines run on `clock`.
    pub(super) fn enable_operation_trace(
        &mut self,
        dir: &Path,
        name: &str,
        clock: Arc<dyn Clock>,
        locale: &str,
    ) -> std::io::Result<()> {
        self.trace_files = Some(TraceFiles::create(dir, name, clock.trace_now(), locale)?);
        self.operation_clock = clock;
        Ok(())
    }

    /// Closes the operations whose confirmation deadline has passed.
    pub(super) fn expire_geometry_pending(&mut self) {
        let now = self.operation_clock.trace_now();
        let Some(trace) = &mut self.trace_files else {
            return;
        };
        trace.expire(now);
        let live = trace.open_ids();
        self.pending_geometry_operations
            .retain(|(id, _, _)| live.contains(id));
    }

    /// The correlated request-id -> event -> final trail.
    pub(super) fn operation_trace(&self) -> &OperationTrace {
        &self.operation_trace
    }

    /// Replaces the trace's clock, for deterministic tests.
    pub(super) fn set_operation_clock(&mut self, clock: Arc<dyn Clock>) {
        self.operation_clock = clock;
    }

    fn pending_index(&self, window: WindowId, requested: Rect) -> Option<usize> {
        self.pending_geometry_operations
            .iter()
            .position(|(_, w, r)| *w == window && *r == requested)
    }

    fn find_pending(&self, window: WindowId, requested: Rect) -> Option<OperationId> {
        self.pending_index(window, requested)
            .map(|index| self.pending_geometry_operations[index].0)
    }
}

#[cfg(test)]
mod tests;
