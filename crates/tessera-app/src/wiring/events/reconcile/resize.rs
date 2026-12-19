// SPDX-License-Identifier: GPL-3.0-or-later
//! Pointer resizes seen in the event stream: the ratio they leave, and the clamp the
//! window's size limits impose on them.

use super::super::*;

impl App {
    /// Applies a pointer resize. A BSP layout moves the split the drag
    /// touched, the four-column, grid, column and row layouts move the line weights, and
    /// both are remembered; the other layouts take it as a main-pane ratio
    /// recommendation, and those without an adjustable split are simply
    /// re-tiled, which preserves them.
    pub(super) fn apply_resized_ratio(&mut self, window: WindowId, frame: Rect) {
        self.resize_inside_limits(window, frame);
        self.notify_if_resize_clamped(window, frame);
    }

    /// Says once per drag gesture that the drag ran into the size limit of a
    /// window: the window stops there, it is not silently restored.
    fn notify_if_resize_clamped(&mut self, window: WindowId, frame: Rect) {
        let Some(limited) = self.state.resize_clamp(window, frame) else {
            return;
        };
        let now = self.clock.now();
        let same_gesture = self.resize_notice.is_some_and(|(held, last)| {
            held == window
                && now.saturating_duration_since(last) < std::time::Duration::from_secs(1)
        });
        self.resize_notice = Some((window, now));
        if same_gesture || self.state.presentation_mode {
            return;
        }
        let title = match self.backend.window_metadata(limited) {
            Ok(Some(metadata)) => metadata.title,
            _ => String::new(),
        };
        let label = crate::wiring::overflow::hud_window_label(&title, limited);
        let notice = HudNotice::new(
            HudMessage::ResizeClamped { window: &label },
            &self.localizer,
        );
        self.push_feedback(notice);
    }

    fn resize_inside_limits(&mut self, window: WindowId, frame: Rect) {
        // A frame the user dragged the window to proves any larger learned floor wrong.
        self.state.cap_learned_minimum(
            window,
            tessera_core::overflow::LearnedMinimum {
                width: frame.width(),
                height: frame.height(),
            },
        );
        let output = self.state.window(window).map(Window::output);
        let old_ratio = output.map(|output| self.state.output_options(output).main_pane_ratio);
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
        } else if let Some(ratio) = self.state.recommend_main_pane_ratio(window, frame) {
            tracing::debug!(
                ?window,
                ?old_ratio,
                new_ratio = ratio,
                "{}",
                self.localizer.text(LOG_EVENTS_POINTER_RESIZE_RATIO)
            );
            if let Err(error) = self.apply(Command::SetMainPaneRatio(ratio)) {
                tracing::warn!(
                    %error,
                    "{}",
                    self.localizer.text(LOG_EVENTS_MOUSE_RESIZE_FAILED)
                );
            }
        } else {
            tracing::debug!(
                ?window,
                ?frame,
                ?old_ratio,
                "{}",
                self.localizer.text(LOG_EVENTS_POINTER_RESIZE_KEPT)
            );
        }
    }
}
