// SPDX-License-Identifier: GPL-3.0-or-later
//! The scene of a layout preview: its windows, steps and timings.

use tessera_core::geometry::Rect;
use tessera_core::layout::LayoutId;

use super::spacing::{LayoutSpacing, SceneInsets};
use super::{PreviewRect, WINDOW_GAP};
use crate::toolkit::drawn::CANVAS_PADDING;

/// Size a window starts from when it arrives, relative to its frame.
const ENTRY_SCALE: f64 = 0.9;

/// Where a window is at one moment, and how visible it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowPose {
    /// The window's rectangle as drawn.
    pub rect: PreviewRect,
    /// Visibility, from 0 to 1.
    pub opacity: f64,
}

/// A single window within a layout preview scene.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PreviewWindow {
    /// Window frame in the finished arrangement.
    pub frame: Rect,
    /// Delay before this window arrives, in milliseconds.
    pub enter_delay_ms: u32,
    /// Window index in the scene (0-based).
    pub index: usize,
    /// Whether the window takes the accent colors.
    pub accent: bool,
}

/// A complete preview scene with geometry and animation timings.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreviewScene {
    /// The layout shown in this scene.
    pub layout: LayoutId,
    /// Bounds of the preview screen.
    pub area: Rect,
    /// The windows in arrival order, with their final frames.
    pub windows: Vec<PreviewWindow>,
    /// One arrangement per arrival: `steps[n]` holds the frames of the first
    /// `n + 1` windows.
    pub steps: Vec<Vec<Rect>>,
    /// Duration of each change in milliseconds.
    pub enter_ms: u32,
    /// Duration the finished arrangement is held in milliseconds.
    pub hold_ms: u32,
    /// Duration the fade before the loop restarts in milliseconds.
    pub exit_ms: u32,
    /// The gap and the edges the user set; `None` for the picture's own look.
    pub spacing: Option<LayoutSpacing>,
}

impl PreviewScene {
    /// The same scene with the gap and the screen edges `spacing` names.
    #[must_use]
    pub fn with_spacing(self, spacing: Option<LayoutSpacing>) -> Self {
        Self { spacing, ..self }
    }

    /// The moment every window has arrived and settled, in milliseconds.
    ///
    /// A preview without animation draws this moment.
    pub fn settled_ms(&self) -> u32 {
        let last_delay = self.windows.last().map(|w| w.enter_delay_ms).unwrap_or(0);
        last_delay.saturating_add(self.enter_ms)
    }

    /// How many windows of the finished arrangement lie entirely under another one drawn
    /// before them (maximized: all but the first): the "+N" badge of a layout thumbnail.
    pub fn hidden_windows(&self) -> usize {
        self.windows
            .iter()
            .enumerate()
            .filter(|(index, window)| {
                self.windows[..*index]
                    .iter()
                    .any(|w| w.frame == window.frame)
            })
            .count()
    }

    /// The moment the windows start to fade, in milliseconds.
    pub fn exit_start_ms(&self) -> u32 {
        self.settled_ms().saturating_add(self.hold_ms)
    }

    /// Total animation loop length in milliseconds.
    pub fn loop_ms(&self) -> u32 {
        self.exit_start_ms().saturating_add(self.exit_ms)
    }

    /// How long the picture stays as drawn from `t_ms`, in milliseconds: 0 while a window
    /// arrives, moves or fades, otherwise the wait until the next of those starts (the loop
    /// restarts with the first arrival). A scene with no loop never changes: `u32::MAX`.
    ///
    /// A native view that redraws only when this runs out never ticks through the hold.
    pub fn still_for_ms(&self, t_ms: u32) -> u32 {
        let loop_ms = self.loop_ms();
        if loop_ms == 0 {
            return u32::MAX;
        }
        let cycle_ms = t_ms % loop_ms;
        let arrivals = self
            .windows
            .iter()
            .map(|window| (window.enter_delay_ms, self.enter_ms));
        let fade = (self.exit_start_ms(), self.exit_ms);

        let mut next_ms = loop_ms;
        for (start_ms, length_ms) in arrivals.chain([fade]) {
            if length_ms > 0 && (start_ms..start_ms.saturating_add(length_ms)).contains(&cycle_ms) {
                return 0;
            }
            if start_ms > cycle_ms {
                next_ms = next_ms.min(start_ms);
            }
        }
        next_ms - cycle_ms
    }

    /// Whether the picture moves: its scene has a loop and the person did not ask for reduced
    /// motion. A library reads its own setting and asks here; it never reads the loop length.
    pub fn animates(&self, reduced_motion: bool) -> bool {
        super::plan::PictureClock::of(self).animates(reduced_motion)
    }

    /// The drawn rectangle of window `index` in arrangement `step`.
    pub fn step_rect(&self, step: usize, index: usize) -> Option<PreviewRect> {
        let frame = self.steps.get(step)?.get(index)?;
        Some(drawn_rect(self.area, *frame, self.spacing))
    }

    /// The rectangle window `index` starts from when it arrives.
    pub fn entry_rect(&self, index: usize) -> Option<PreviewRect> {
        Some(self.step_rect(index, index)?.scaled(ENTRY_SCALE))
    }

    /// The newest arrival that has started at `cycle_ms`.
    pub(super) fn current_step(&self, cycle_ms: u32) -> Option<usize> {
        self.windows
            .iter()
            .take_while(|window| window.enter_delay_ms <= cycle_ms)
            .last()
            .map(|window| window.index)
    }
}

/// Maps a layout frame to its drawn rectangle.
///
/// The screen is inset by the canvas padding and each window gives up half of
/// the gap on every side, so neighbours never touch; `spacing` replaces both with the
/// distances the user set.
pub(super) fn drawn_rect(area: Rect, frame: Rect, spacing: Option<LayoutSpacing>) -> PreviewRect {
    let (width, height) = (f64::from(area.width()), f64::from(area.height()));
    let SceneInsets {
        gap,
        left,
        right,
        top,
        bottom,
    } = spacing.map_or(
        SceneInsets {
            gap: (WINDOW_GAP, WINDOW_GAP),
            left: CANVAS_PADDING,
            right: CANVAS_PADDING,
            top: CANVAS_PADDING,
            bottom: CANVAS_PADDING,
        },
        |spacing| spacing.insets(width, height),
    );
    let scale_x = (width - left - right) / width;
    let scale_y = (height - top - bottom) / height;
    let x = f64::from(frame.x() - area.x()) * scale_x;
    let y = f64::from(frame.y() - area.y()) * scale_y;

    PreviewRect {
        x: f64::from(area.x()) + left + x + gap.0 / 2.0,
        y: f64::from(area.y()) + top + y + gap.1 / 2.0,
        width: (f64::from(frame.width()) * scale_x - gap.0).max(1.0),
        height: (f64::from(frame.height()) * scale_y - gap.1).max(1.0),
    }
}

#[cfg(test)]
mod tests {
    use tessera_core::layout::LayoutOptions;

    use super::*;
    use crate::preview::{build_scene, window_pose};

    fn scene() -> PreviewScene {
        build_scene(LayoutId::ALL[0], &LayoutOptions::default()).expect("a scene")
    }

    fn poses(scene: &PreviewScene, t_ms: u32) -> Vec<Option<WindowPose>> {
        (0..scene.windows.len())
            .map(|index| window_pose(scene, t_ms, index))
            .collect()
    }

    #[test]
    fn a_scene_without_a_loop_never_changes() {
        let mut scene = scene();
        scene.enter_ms = 0;
        scene.hold_ms = 0;
        scene.exit_ms = 0;
        for window in &mut scene.windows {
            window.enter_delay_ms = 0;
        }
        assert_eq!(scene.still_for_ms(123), u32::MAX);
    }

    #[test]
    fn the_picture_moves_while_windows_arrive_and_fade_and_rests_between() {
        let scene = scene();
        assert_eq!(scene.still_for_ms(0), 0, "the first window arrives at once");
        assert_eq!(scene.still_for_ms(scene.enter_ms - 1), 0);
        // The first change settled; the second window arrives at the step delay.
        let second = scene.windows[1].enter_delay_ms;
        assert_eq!(scene.still_for_ms(scene.enter_ms), second - scene.enter_ms);
        // The finished arrangement holds until the fade.
        assert_eq!(scene.still_for_ms(scene.settled_ms()), scene.hold_ms);
        assert_eq!(scene.still_for_ms(scene.exit_start_ms()), 0);
        assert_eq!(scene.still_for_ms(scene.loop_ms() - 1), 0);
        // Time keeps counting past the loop's end.
        assert_eq!(scene.still_for_ms(scene.loop_ms() + 5), 0);
    }

    #[test]
    fn nothing_moves_inside_a_wait() {
        for layout in LayoutId::ALL {
            let Some(scene) = build_scene(layout, &LayoutOptions::default()) else {
                continue;
            };
            for t_ms in (0..scene.loop_ms()).step_by(13) {
                let wait = scene.still_for_ms(t_ms);
                if wait == 0 {
                    continue;
                }
                let shown = poses(&scene, t_ms);
                for probe in [t_ms + wait / 2, t_ms + wait - 1] {
                    assert_eq!(poses(&scene, probe), shown, "{layout:?} at {t_ms} + {wait}");
                }
            }
        }
    }
}
