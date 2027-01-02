// SPDX-License-Identifier: GPL-3.0-or-later
//! Pointer resizes seen in the event stream: the ratio they leave, and the clamp the
//! window's size limits impose on them.

use super::super::*;

/// Whether this is the first report of a drag gesture on `window`, by the `last` report of its
/// kind: a drag asks at every step, and one report per gesture is enough.
fn starts_gesture(
    last: &mut Option<(WindowId, std::time::Instant)>,
    window: WindowId,
    now: std::time::Instant,
) -> bool {
    let same = last.is_some_and(|(held, at)| {
        held == window && now.saturating_duration_since(at) < std::time::Duration::from_secs(1)
    });
    *last = Some((window, now));
    !same
}

impl App {
    /// Applies a pointer resize. A BSP layout moves the split the drag
    /// touched, the four-column, grid, column and row layouts move the line weights, and
    /// both are remembered; the other layouts take it as a main-pane ratio
    /// recommendation, and those without an adjustable split are simply
    /// re-tiled, which preserves them.
    pub(super) fn apply_resized_ratio(&mut self, window: WindowId, frame: Rect) {
        if self.monitors.held() {
            return;
        }
        let lost = self.resize_inside_limits(window, frame);
        let limited = self.state.resize_clamp(window, frame);
        let now = self.clock.now();
        if let Some(reason) = lost
            && starts_gesture(&mut self.resize_loss, window, now)
        {
            tracing::warn!(
                ?window,
                ?frame,
                %reason,
                "{}",
                self.localizer.text(LOG_EVENTS_MOUSE_RESIZE_FAILED)
            );
        }
        if let Some(limited) = limited
            && starts_gesture(&mut self.resize_notice, window, now)
        {
            self.notify_resize_clamped(limited);
        }
    }

    /// Says that a drag ran into the size limit of window `limited`: the
    /// window stops there, it is not silently restored.
    fn notify_resize_clamped(&mut self, limited: WindowId) {
        if self.state.presentation_mode {
            return;
        }
        let title = match self.backend.window_metadata(limited) {
            Ok(Some(metadata)) => metadata.title,
            _ => String::new(),
        };
        let label = crate::wiring::overflow::notices::hud_window_label(&title, limited);
        let notice = HudNotice::new(
            HudMessage::ResizeClamped { window: &label },
            &self.localizer,
        );
        self.push_feedback(notice);
    }

    /// Stores the resize as splits, weights or a ratio, and returns why it is lost, if it is.
    fn resize_inside_limits(&mut self, window: WindowId, frame: Rect) -> Option<String> {
        // The dragged frame is evidence against learned limits on either axis.
        self.state.cap_learned_minimum(
            window,
            tessera_core::overflow::LearnedMinimum {
                width: frame.width(),
                height: frame.height(),
            },
        );
        crate::wiring::overflow::trace_learned_ceiling(
            &mut self.state,
            &self.localizer,
            window,
            |state| {
                state.disprove_learned_maximum(window, frame);
            },
        );
        let output = self.state.window(window).map(Window::output);
        let old_ratio =
            output.map(|output| self.state.effective(Some(output)).options.main_pane_ratio);
        let previous = self
            .state
            .window(window)
            .map(|snapshot| snapshot.observed.frame);
        let bsp = self.state.resize_bsp_split(window, frame);
        let weights = !bsp && self.state.resize_line_weights(window, frame);
        tracing::debug!(
            ?window,
            ?frame,
            ?previous,
            ?old_ratio,
            bsp,
            weights,
            "{}",
            self.localizer.text(LOG_EVENTS_POINTER_RESIZE_APPLIED)
        );
        if bsp || weights {
            self.persist_workspace_layouts();
        } else if let Some(output) = output
            && let Some(ratio) = self.state.recommend_main_pane_ratio(window, frame)
        {
            tracing::debug!(
                ?window,
                ?old_ratio,
                new_ratio = ratio,
                "{}",
                self.localizer.text(LOG_EVENTS_POINTER_RESIZE_RATIO)
            );
            return self
                .apply(Command::OnOutput {
                    output,
                    command: Box::new(Command::SetMainPaneRatio(ratio)),
                })
                .err()
                .map(|error| error.to_string());
        } else {
            tracing::debug!(
                ?window,
                ?frame,
                ?old_ratio,
                "{}",
                self.localizer.text(LOG_EVENTS_POINTER_RESIZE_KEPT)
            );
            return self
                .state
                .resize_is_lost(window, frame)
                .then(|| self.localizer.text(LOG_EVENTS_POINTER_RESIZE_KEPT));
        }
        None
    }
}
