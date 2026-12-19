// SPDX-License-Identifier: GPL-3.0-or-later
//! Debug evidence for suspected feedback loops between Tessera's writes and
//! what it observes: how often each output is re-tiled and why, windows that
//! change output while their frame order is unsatisfied, and tiled windows
//! that vanish right after admission. Ids only, never a window title.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::time::{Duration, Instant};

use tessera_core::OutputId;
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_i18n::Localizer;

use super::trace::{Geo, RelayoutCause};

pub(in crate::wiring) const LOG_FEEDBACK_RELAYOUT_RATE: &str = "log-debug-feedback-relayout-rate";
pub(in crate::wiring) const LOG_FEEDBACK_OUTPUT_CHANGE: &str = "log-debug-feedback-output-change";
pub(in crate::wiring) const LOG_FEEDBACK_SHORT_LIVED: &str = "log-debug-feedback-short-lived";

/// The span one relayout summary covers.
const RELAYOUT_SECOND: Duration = Duration::from_secs(1);
/// A tiled window gone sooner than this after admission is reported.
const SHORT_LIVED: Duration = Duration::from_secs(2);

#[derive(Debug, Default)]
pub(in crate::wiring) struct FeedbackProbe {
    /// When the current second of relayout counts started.
    since: Option<Instant>,
    /// The relayouts of the current second, per output and cause.
    relayouts: BTreeMap<(OutputId, &'static str), u32>,
    /// When each tiled window was admitted, while it is younger than [`SHORT_LIVED`].
    admitted: HashMap<WindowId, Instant>,
}

impl FeedbackProbe {
    /// Counts one queued re-tile of `output`.
    pub(in crate::wiring) fn relayout(
        &mut self,
        localizer: &Localizer,
        output: OutputId,
        cause: RelayoutCause,
        now: Instant,
    ) {
        self.flush_due(localizer, now);
        self.since.get_or_insert(now);
        *self.relayouts.entry((output, cause.as_str())).or_default() += 1;
    }

    /// Logs the counts of a second that is over, one line per output.
    pub(in crate::wiring) fn flush_due(&mut self, localizer: &Localizer, now: Instant) {
        if self
            .since
            .is_none_or(|since| now.saturating_duration_since(since) < RELAYOUT_SECOND)
        {
            return;
        }
        self.since = None;
        let counts = std::mem::take(&mut self.relayouts);
        let mut lines: BTreeMap<OutputId, String> = BTreeMap::new();
        for ((output, cause), count) in counts {
            let summary = lines.entry(output).or_default();
            let gap = if summary.is_empty() { "" } else { " " };
            let _ = write!(summary, "{gap}{cause}={count}");
        }
        for (output, summary) in lines {
            tracing::debug!(
                output = output.raw(),
                causes = %summary,
                "{}",
                localizer.text(LOG_FEEDBACK_RELAYOUT_RATE)
            );
        }
    }

    /// Reports a window whose observed output changed while its frame order
    /// is unsatisfied: it has a target and the observed frame is not it.
    pub(in crate::wiring) fn output_changed(
        localizer: &Localizer,
        window: WindowId,
        (old, new): (OutputId, OutputId),
        frame: Option<Rect>,
        target: Option<Rect>,
    ) {
        let Some(target) = target.filter(|target| frame != Some(*target)) else {
            return;
        };
        tracing::debug!(
            window = window.raw(),
            old_output = old.raw(),
            new_output = new.raw(),
            target = %Geo(target),
            "{}",
            localizer.text(LOG_FEEDBACK_OUTPUT_CHANGE)
        );
    }

    /// Remembers when a tiled window was admitted.
    pub(in crate::wiring) fn admit(&mut self, window: WindowId, now: Instant) {
        self.admitted
            .retain(|_, at| now.saturating_duration_since(*at) < SHORT_LIVED);
        self.admitted.insert(window, now);
    }

    /// Reports a window that is gone within [`SHORT_LIVED`] of its admission.
    pub(in crate::wiring) fn gone(
        &mut self,
        localizer: &Localizer,
        window: WindowId,
        now: Instant,
    ) {
        let Some(at) = self.admitted.remove(&window) else {
            return;
        };
        let lived = now.saturating_duration_since(at);
        if lived < SHORT_LIVED {
            tracing::debug!(
                window = window.raw(),
                lived_ms = u64::try_from(lived.as_millis()).unwrap_or(u64::MAX),
                "{}",
                localizer.text(LOG_FEEDBACK_SHORT_LIVED)
            );
        }
    }
}

#[cfg(test)]
mod tests;
