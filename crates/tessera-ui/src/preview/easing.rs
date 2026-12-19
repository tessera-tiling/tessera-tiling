// SPDX-License-Identifier: GPL-3.0-or-later
//! The easing curve, the layout-swap transition and the pose of a window along a scene's timeline.

use super::{PreviewScene, WindowPose};
/// Control points of the easing curve, shared with the SVG `keySplines`.
pub const EASING: [f64; 4] = [0.2, 0.0, 0.0, 1.0];

/// One coordinate of the cubic Bézier through 0, `first`, `second`, and 1.
fn bezier(first: f64, second: f64, t: f64) -> f64 {
    let inverse = 1.0 - t;
    3.0 * inverse * inverse * t * first + 3.0 * inverse * t * t * second + t * t * t
}

/// The value of the CSS-style easing `curve` (control points `x1, y1, x2, y2`) at `progress`.
fn cubic_bezier(curve: [f64; 4], progress: f64) -> f64 {
    if progress <= 0.0 {
        return 0.0;
    }
    if progress >= 1.0 {
        return 1.0;
    }
    let [x1, y1, x2, y2] = curve;

    // The curve's x grows with t, so bisection finds the t of `progress`.
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..32 {
        let middle = (low + high) / 2.0;
        if bezier(x1, x2, middle) < progress {
            low = middle;
        } else {
            high = middle;
        }
    }

    bezier(y1, y2, (low + high) / 2.0)
}

/// The eased value of `progress`, on the same curve as the SVG `keySplines`.
pub fn ease(progress: f64) -> f64 {
    cubic_bezier(EASING, progress)
}

/// Eased progress of a change on `curve` that started `elapsed_ms` ago.
fn curve_progress(curve: [f64; 4], elapsed_ms: u32, duration_ms: u32) -> f64 {
    if duration_ms == 0 {
        return 1.0;
    }
    cubic_bezier(curve, f64::from(elapsed_ms) / f64::from(duration_ms))
}

/// Eased progress of a change that started `elapsed_ms` ago.
fn change_progress(elapsed_ms: u32, duration_ms: u32) -> f64 {
    curve_progress(EASING, elapsed_ms, duration_ms)
}

/// How long the windows take to move from the old layout to the new one when the shown
/// layout changes, in milliseconds (the `.lv i` transition of `left`, `top`,
/// `width` and `height`).
pub const SWAP_MS: u32 = 220;
/// How long a window takes to fade in or out in the same change, in milliseconds.
pub const SWAP_FADE_MS: u32 = 180;
/// The `cubic-bezier(.2, .8, .2, 1)` of the move.
const SWAP_EASING: [f64; 4] = [0.2, 0.8, 0.2, 1.0];
/// The CSS `ease` that the `opacity .18s` falls back to.
const SWAP_FADE_EASING: [f64; 4] = [0.25, 0.1, 0.25, 1.0];

/// Whether a layout change that started `elapsed_ms` ago still moves windows.
pub fn swapping(elapsed_ms: u32) -> bool {
    elapsed_ms < SWAP_MS
}

/// A window `elapsed_ms` into the change from the pose it had in the old layout (`from`)
/// to its pose in the new one (`to`, a moving target while the new loop runs). A window
/// the old layout lacked fades in where it stands; one the new layout lacks yet fades out
/// where it stood. Past `SWAP_MS` the window is just at `to`.
pub fn swap_pose(
    from: Option<WindowPose>,
    to: Option<WindowPose>,
    elapsed_ms: u32,
) -> Option<WindowPose> {
    if !swapping(elapsed_ms) {
        return to;
    }
    let (start, end) = match (from, to) {
        (None, None) => return None,
        (Some(from), Some(to)) => (from.rect, to.rect),
        (Some(pose), None) | (None, Some(pose)) => (pose.rect, pose.rect),
    };
    let opacity = |pose: Option<WindowPose>| pose.map_or(0.0, |pose| pose.opacity);
    let fade = curve_progress(SWAP_FADE_EASING, elapsed_ms, SWAP_FADE_MS);
    let (from_opacity, to_opacity) = (opacity(from), opacity(to));
    Some(WindowPose {
        rect: start.lerp(end, curve_progress(SWAP_EASING, elapsed_ms, SWAP_MS)),
        opacity: from_opacity + (to_opacity - from_opacity) * fade,
    })
}

/// Where every window of `scene` is at `t_ms`, in window order.
pub fn scene_poses(scene: &PreviewScene, t_ms: u32) -> Vec<Option<WindowPose>> {
    (0..scene.windows.len())
        .map(|index| window_pose(scene, t_ms, index))
        .collect()
}

/// Where window `index` is at `t_ms`, or `None` while it has not arrived.
///
/// The timeline loops every `scene.loop_ms()`. A scene with no loop is a
/// static picture of the finished arrangement.
pub fn window_pose(scene: &PreviewScene, t_ms: u32, index: usize) -> Option<WindowPose> {
    let window = scene.windows.get(index)?;
    let loop_ms = scene.loop_ms();
    let cycle_ms = if loop_ms == 0 {
        scene.settled_ms()
    } else {
        t_ms % loop_ms
    };
    if cycle_ms < window.enter_delay_ms {
        return None;
    }

    let step = scene.current_step(cycle_ms)?;
    let target = scene.step_rect(step, index)?;
    let from = if step == index {
        scene.entry_rect(index)?
    } else {
        scene.step_rect(step - 1, index)?
    };

    let elapsed_ms = cycle_ms - scene.windows.get(step)?.enter_delay_ms;
    let progress = change_progress(elapsed_ms, scene.enter_ms);
    let mut opacity = if step == index { progress } else { 1.0 };

    if scene.exit_ms > 0
        && let Some(fading_ms) = cycle_ms.checked_sub(scene.exit_start_ms())
    {
        opacity *= 1.0 - change_progress(fading_ms, scene.exit_ms);
    }

    Some(WindowPose {
        rect: from.lerp(target, progress),
        opacity,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preview::{PreviewRect, PreviewWindow, build_scene};
    use crate::toolkit::drawn::PREVIEW_AREA;
    use tessera_core::layout::{LayoutId, LayoutOptions};

    /// The big preview of the Layouts page loops: windows arrive one after the other (so a
    /// frame 1.5 s into the loop shows two, not the four of "Janelas de exemplo"), and only the
    /// finished arrangement shows all of them. That one must tile: four windows, fully visible,
    /// none partly over another (maximized stacks them and floating overlaps them by design).
    #[test]
    fn the_finished_arrangement_shows_every_sample_window_tiled() {
        let overlap = |a: PreviewRect, b: PreviewRect| {
            a.x + a.width > b.x + 0.01
                && b.x + b.width > a.x + 0.01
                && a.y + a.height > b.y + 0.01
                && b.y + b.height > a.y + 0.01
        };
        for layout in LayoutId::ALL {
            if layout == LayoutId::Floating {
                continue;
            }
            let scene = build_scene(layout, &LayoutOptions::default()).expect("a scene");
            let poses = scene_poses(&scene, scene.settled_ms());
            let rects: Vec<_> = poses
                .iter()
                .map(|pose| pose.expect("every window has arrived"))
                .inspect(|pose| assert!((pose.opacity - 1.0).abs() < 1e-9, "{layout:?}"))
                .map(|pose| pose.rect)
                .collect();
            assert_eq!(rects.len(), 4, "{layout:?}");
            for (at, a) in rects.iter().enumerate() {
                for b in &rects[at + 1..] {
                    // Windows stacked on one frame are the "+N" pill, not an overlap.
                    assert!(a == b || !overlap(*a, *b), "{layout:?}: {a:?} over {b:?}");
                }
            }
            // Before the last arrival the picture holds fewer windows: the loop, not a fault.
            let early = scene_poses(&scene, 1_500).iter().flatten().count();
            assert!(early < 4, "{layout:?}: {early} windows at 1.5 s");
        }
    }

    #[test]
    fn zero_length_loop_is_a_static_final_frame() {
        let scene = PreviewScene {
            layout: LayoutId::Tall,
            area: PREVIEW_AREA,
            windows: vec![PreviewWindow {
                frame: PREVIEW_AREA,
                enter_delay_ms: 0,
                index: 0,
                accent: false,
            }],
            steps: vec![vec![PREVIEW_AREA]],
            enter_ms: 0,
            hold_ms: 0,
            spacing: None,
            exit_ms: 0,
        };
        assert_eq!(scene.loop_ms(), 0);

        let expected = scene.step_rect(0, 0);
        for t_ms in [0, u32::MAX] {
            let pose = window_pose(&scene, t_ms, 0).expect("the window is visible");
            assert_eq!(pose.opacity, 1.0);
            assert_eq!(Some(pose.rect), expected);
        }
    }

    #[test]
    fn the_easing_curve_starts_at_rest_and_lands_on_the_target() {
        assert_eq!(ease(0.0), 0.0);
        assert!((ease(1.0) - 1.0).abs() < 1e-6);
        assert!(ease(0.5) > 0.5, "the curve spends its time settling");

        let samples: Vec<f64> = (0..=100)
            .map(|step| ease(f64::from(step) / 100.0))
            .collect();
        assert!(samples.windows(2).all(|pair| pair[0] <= pair[1]));
    }
}

#[cfg(test)]
mod swap_tests {
    use super::*;
    use crate::preview::PreviewRect;

    fn pose(x: f64, opacity: f64) -> Option<WindowPose> {
        Some(WindowPose {
            rect: PreviewRect {
                x,
                y: 0.0,
                width: 10.0,
                height: 10.0,
            },
            opacity,
        })
    }

    #[test]
    fn the_swap_starts_on_the_old_pose_and_lands_on_the_new_one() {
        let (from, to) = (pose(0.0, 1.0), pose(40.0, 1.0));
        assert_eq!(swap_pose(from, to, 0), from);
        assert_eq!(swap_pose(from, to, SWAP_MS), to);
        assert_eq!(swap_pose(from, to, SWAP_MS + 500), to);
        assert!(swapping(SWAP_MS - 1) && !swapping(SWAP_MS));
    }

    #[test]
    fn the_move_eases_out_and_never_overshoots() {
        let (from, to) = (pose(0.0, 1.0), pose(40.0, 1.0));
        let at = |ms| swap_pose(from, to, ms).expect("a pose").rect.x;
        // cubic-bezier(.2, .8, .2, 1) is steep at first: most of the way in the first half.
        assert!(at(SWAP_MS / 2) > 30.0, "{}", at(SWAP_MS / 2));
        let xs: Vec<f64> = (0..=SWAP_MS).step_by(10).map(at).collect();
        assert!(
            xs.windows(2)
                .all(|pair| pair[0] <= pair[1] && pair[1] <= 40.0)
        );
    }

    #[test]
    fn a_window_only_one_side_has_fades_in_place() {
        let shown = pose(12.0, 1.0);
        let fading_in = swap_pose(None, shown, SWAP_FADE_MS / 2).expect("a pose");
        assert_eq!(Some(fading_in.rect), shown.map(|pose| pose.rect));
        assert!(0.0 < fading_in.opacity && fading_in.opacity < 1.0);
        let fading_out = swap_pose(shown, None, SWAP_FADE_MS / 2).expect("a pose");
        assert_eq!(Some(fading_out.rect), shown.map(|pose| pose.rect));
        assert!(0.0 < fading_out.opacity && fading_out.opacity < 1.0);
        assert_eq!(swap_pose(None, None, 10), None);
        assert_eq!(swap_pose(shown, None, SWAP_MS), None);
        // The fade (180 ms) ends before the move (220 ms): between them it is complete.
        let faded = swap_pose(shown, None, SWAP_FADE_MS + 5).expect("a pose");
        assert!(faded.opacity.abs() < 1e-9);
    }

    #[test]
    fn the_opacity_blends_old_to_new() {
        let mixed = swap_pose(pose(0.0, 0.2), pose(0.0, 1.0), SWAP_FADE_MS).expect("a pose");
        assert!((mixed.opacity - 1.0).abs() < 1e-9);
        let start = swap_pose(pose(0.0, 0.2), pose(0.0, 1.0), 0).expect("a pose");
        assert!((start.opacity - 0.2).abs() < 1e-9);
    }
}
