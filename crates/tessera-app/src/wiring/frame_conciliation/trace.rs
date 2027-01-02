// SPDX-License-Identifier: GPL-3.0-or-later
//! Diagnostic events for the reconcile loop: what the conciliator saw, sent
//! and gave up on, per window, so a report of an odd layout can be traced
//! from the host log (`RUST_LOG=tessera_app=debug`).
//!
//! Every event is a structured `tracing` event whose window and geometries
//! are typed fields. Field values and the localized message are evaluated
//! only when the event is enabled, and the loops below are skipped when the
//! level is off, so a quiet log costs one level check per reconcile step.
//!
//! The decision itself is already typed data in the core (`Reconciliation`);
//! the core stays free of logging and the app reports it here.

use std::fmt;

use tessera_core::OutputId;
use tessera_core::conciliation::{
    Correction, Divergence, DivergenceKind, Reconciliation, SettleOutcome,
};
use tessera_core::geometry::Rect;
use tessera_core::layout::Placement;
use tessera_i18n::Localizer;

pub(in crate::wiring) const LOG_EFFECTS_DIVERGENCE: &str = "log-debug-effects-divergence";
pub(in crate::wiring) const LOG_EFFECTS_CORRECTION_SENT: &str = "log-debug-effects-correction-sent";
pub(in crate::wiring) const LOG_EFFECTS_GIVE_UP: &str = "log-debug-effects-give-up";
pub(in crate::wiring) const LOG_EFFECTS_CLAMP_EXPLAINED: &str = "log-debug-effects-clamp-explained";
pub(in crate::wiring) const LOG_EFFECTS_SETTLE_OUTCOME: &str = "log-debug-effects-settle-outcome";
pub(in crate::wiring) const LOG_EFFECTS_RELAYOUT: &str = "log-debug-effects-relayout";
pub(in crate::wiring) const LOG_EFFECTS_OUTPUT_PLAN: &str = "log-debug-effects-output-plan";

/// A frame as `WIDTHxHEIGHT+X+Y`, the form `xwininfo` prints, so a log line
/// compares directly with what the window manager reports.
pub(in crate::wiring) struct Geo(pub(in crate::wiring) Rect);

impl fmt::Display for Geo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}x{}{:+}{:+}",
            self.0.width(),
            self.0.height(),
            self.0.x(),
            self.0.y()
        )
    }
}

pub(in crate::wiring) fn log_reconciliation(
    localizer: &Localizer,
    reconciliation: &Reconciliation,
) {
    for divergence in &reconciliation.divergences {
        log_divergence(localizer, divergence);
    }
    for outcome in &reconciliation.explained {
        tracing::trace!(
            window = outcome.window.raw(),
            status = ?outcome.status,
            requested = %Geo(outcome.requested),
            effective = %Geo(outcome.effective),
            "{}",
            localizer.text(LOG_EFFECTS_CLAMP_EXPLAINED)
        );
    }
}

/// One divergence event at `$level`: the one place that names the fields of
/// each [`DivergenceKind`].
macro_rules! divergence_event {
    ($level:expr, $message:expr, $localizer:expr, $d:expr) => {
        match $d.kind {
            DivergenceKind::FrameMismatch {
                requested,
                observed,
            } => tracing::event!(
                $level,
                window = $d.window.raw(),
                kind = "frame-mismatch",
                attempts = $d.attempts,
                exhausted = $d.exhausted,
                requested = %Geo(requested),
                observed = %Geo(observed),
                "{}",
                $localizer.text($message)
            ),
            DivergenceKind::StillMapped => tracing::event!(
                $level,
                window = $d.window.raw(),
                kind = "still-mapped",
                attempts = $d.attempts,
                exhausted = $d.exhausted,
                "{}",
                $localizer.text($message)
            ),
            DivergenceKind::WrongWorkspace { expected, observed } => tracing::event!(
                $level,
                window = $d.window.raw(),
                kind = "wrong-workspace",
                attempts = $d.attempts,
                exhausted = $d.exhausted,
                expected = expected.raw(),
                observed = observed.raw(),
                "{}",
                $localizer.text($message)
            ),
            DivergenceKind::Missing => tracing::event!(
                $level,
                window = $d.window.raw(),
                kind = "missing",
                attempts = $d.attempts,
                exhausted = $d.exhausted,
                "{}",
                $localizer.text($message)
            ),
        }
    };
}

/// `trace` once the retries are exhausted, `debug` before.
fn log_divergence(localizer: &Localizer, divergence: &Divergence) {
    if divergence.exhausted {
        divergence_event!(
            tracing::Level::TRACE,
            LOG_EFFECTS_DIVERGENCE,
            localizer,
            divergence
        );
    } else {
        divergence_event!(
            tracing::Level::DEBUG,
            LOG_EFFECTS_DIVERGENCE,
            localizer,
            divergence
        );
    }
}

/// Reports the correction about to be sent.
pub(in crate::wiring) fn log_correction(localizer: &Localizer, correction: &Correction) {
    match *correction {
        Correction::RequestFrame { window, frame, .. } => tracing::debug!(
            window = window.raw(),
            correction = "request-frame",
            frame = %Geo(frame),
            "{}",
            localizer.text(LOG_EFFECTS_CORRECTION_SENT)
        ),
        Correction::Iconify { window } => tracing::debug!(
            window = window.raw(),
            correction = "iconify",
            "{}",
            localizer.text(LOG_EFFECTS_CORRECTION_SENT)
        ),
        Correction::MoveToWorkspace {
            window, workspace, ..
        } => tracing::debug!(
            window = window.raw(),
            correction = "move-to-workspace",
            workspace = workspace.raw(),
            "{}",
            localizer.text(LOG_EFFECTS_CORRECTION_SENT)
        ),
    }
}

/// Reports a give-up: the order the window keeps failing after the budget
/// is spent. Announced once per order, as the HUD is.
pub(in crate::wiring) fn log_give_up(localizer: &Localizer, divergence: &Divergence) {
    divergence_event!(
        tracing::Level::WARN,
        LOG_EFFECTS_GIVE_UP,
        localizer,
        divergence
    );
}

/// Reports the window manager's answer to a frame request.
pub(in crate::wiring) fn log_settle(localizer: &Localizer, outcome: &SettleOutcome) {
    tracing::debug!(
        window = outcome.window.raw(),
        status = ?outcome.status,
        requested = %Geo(outcome.requested),
        effective = %Geo(outcome.effective),
        "{}",
        localizer.text(LOG_EFFECTS_SETTLE_OUTCOME)
    );
}

/// Why a relayout is owed or an output is re-tiled. It is a structured field
/// of the log line, so every re-tile point reports its own cause.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::wiring) enum RelayoutCause {
    /// A window appeared, left, or changed its frame, state, tiling, sticky
    /// flag or workspace.
    WindowTopology,
    /// The output set, or the work area or coordinate space of an output,
    /// changed.
    OutputGeometry,
    /// The active workspace changed.
    WorkspaceChanged,
    /// A workspace got another layout, by command, preference, or the
    /// layout memory restoring it.
    WorkspaceLayout,
    /// The window manager's snapshot arrived after an invalidation.
    Snapshot,
    /// The backend reopened and the tiling is re-applied.
    BackendReopened,
    /// The controller started and tiled every output.
    Start,
    /// The configuration was reloaded.
    ConfigReload,
    /// Another configuration profile became active.
    ProfileSwitch,
    /// The layouts were reset.
    ResetLayouts,
    /// A preference that shapes the frames changed.
    Preferences,
    /// The window limit changed, or the windows above it were minimized.
    WindowLimit,
    /// The padding of the built-in output changed.
    ScreenPadding,
    /// A custom layout was activated or evaluated.
    CustomLayout,
    /// The windows were re-evaluated after an explicit request.
    ReevaluateWindows,
    /// The overflow handling needs the output re-tiled.
    Overflow,
    /// The conciliator released a window it gave up on.
    ConciliationReleased,
    /// An iconify the window manager refused is taken back.
    IconifyWithdrawn,
    /// A move to another workspace the window manager refused is taken back.
    MoveWithdrawn,
}

impl RelayoutCause {
    /// The stable kebab-case name written to the log.
    pub(in crate::wiring) fn as_str(self) -> &'static str {
        match self {
            Self::WindowTopology => "window-topology",
            Self::OutputGeometry => "output-geometry",
            Self::WorkspaceChanged => "workspace-changed",
            Self::WorkspaceLayout => "workspace-layout",
            Self::Snapshot => "snapshot",
            Self::BackendReopened => "backend-reopened",
            Self::Start => "start",
            Self::ConfigReload => "config-reload",
            Self::ProfileSwitch => "profile-switch",
            Self::ResetLayouts => "reset-layouts",
            Self::Preferences => "preferences",
            Self::WindowLimit => "window-limit",
            Self::ScreenPadding => "screen-padding",
            Self::CustomLayout => "custom-layout",
            Self::ReevaluateWindows => "reevaluate-windows",
            Self::Overflow => "overflow",
            Self::ConciliationReleased => "conciliation-released",
            Self::IconifyWithdrawn => "iconify-withdrawn",
            Self::MoveWithdrawn => "move-withdrawn",
        }
    }
}

/// Reports why an output is re-tiled, at the point the re-tile is queued.
pub(in crate::wiring) fn log_relayout(
    localizer: &Localizer,
    output: OutputId,
    cause: RelayoutCause,
) {
    tracing::debug!(
        output = output.raw(),
        relayout = cause.as_str(),
        "{}",
        localizer.text(LOG_EFFECTS_RELAYOUT)
    );
}

/// Reports the frame plan one output received in a relayout, one line per
/// placed window. `verbose` is the `debug-layout-info` preference: the plan
/// is then reported at `info`, so it reaches the log without `RUST_LOG`.
pub(in crate::wiring) fn log_output_plan(
    localizer: &Localizer,
    output: OutputId,
    placements: &[Placement],
    verbose: bool,
) {
    for placement in placements {
        let (output, window, planned) =
            (output.raw(), placement.window.raw(), Geo(placement.frame));
        let message = localizer.text(LOG_EFFECTS_OUTPUT_PLAN);
        if verbose {
            tracing::info!(output, window, planned = %planned, "{}", message);
        } else {
            tracing::debug!(output, window, planned = %planned, "{}", message);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_core::layout::WindowId;

    #[derive(Clone, Default)]
    struct Captured(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

    impl std::io::Write for Captured {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// What the plan logs at the default `info` filter, with `debug-layout-info` as `verbose`.
    fn logged_plan(verbose: bool) -> String {
        let buffer = Captured::default();
        let writer = buffer.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_max_level(tracing::Level::INFO)
            .with_writer(move || writer.clone())
            .finish();
        let placements = [Placement {
            window: WindowId::new(7),
            frame: Rect::new(10, 20, 300, 200).unwrap(),
        }];
        tracing::subscriber::with_default(subscriber, || {
            log_output_plan(
                &Localizer::with_locale("en"),
                OutputId::new(1),
                &placements,
                verbose,
            );
        });
        String::from_utf8(buffer.0.lock().unwrap().clone()).unwrap()
    }

    #[test]
    fn debug_layout_info_puts_the_frame_plan_in_the_default_log() {
        assert_eq!(logged_plan(false), "", "off: the plan stays at debug level");

        let verbose = logged_plan(true);
        assert!(verbose.contains("INFO"), "{verbose}");
        assert!(verbose.contains("300x200+10+20"), "{verbose}");
    }
}
