// SPDX-License-Identifier: GPL-3.0-or-later
//! The widget model of the preview: the scene it draws, the pose of every window in it
//! and the timeline it follows.

use tessera_core::layout::{LayoutId, LayoutOptions};
use tessera_ui::preview::{PreviewScene, build_scene, ease, window_pose};

fn tall() -> PreviewScene {
    build_scene(LayoutId::Tall, &LayoutOptions::default()).expect("tall builds scene")
}

#[test]
fn a_window_is_absent_until_it_arrives() {
    let scene = tall();
    let delay = scene.windows[1].enter_delay_ms;

    assert!(window_pose(&scene, 0, 1).is_none());
    assert!(window_pose(&scene, delay - 1, 1).is_none());
    assert!(window_pose(&scene, delay, 1).is_some());
}

#[test]
fn a_window_arrives_small_and_transparent_and_settles_on_its_frame() {
    let scene = tall();
    let delay = scene.windows[1].enter_delay_ms;

    let start = window_pose(&scene, delay, 1).expect("the window has arrived");
    assert_eq!(start.opacity, 0.0);
    assert_eq!(Some(start.rect), scene.entry_rect(1));

    let middle = window_pose(&scene, delay + scene.enter_ms / 2, 1).expect("still arriving");
    assert!(middle.opacity > 0.0 && middle.opacity < 1.0);

    let settled = window_pose(&scene, delay + scene.enter_ms, 1).expect("settled");
    assert_eq!(settled.opacity, 1.0);
    assert_eq!(Some(settled.rect), scene.step_rect(1, 1));
}

#[test]
fn open_windows_glide_to_their_new_frame_without_fading() {
    let scene = tall();
    let delay = scene.windows[1].enter_delay_ms;
    let before = scene.step_rect(0, 0).expect("first arrangement");
    let after = scene.step_rect(1, 0).expect("second arrangement");

    let pose = window_pose(&scene, delay + scene.enter_ms / 2, 0).expect("window is open");
    assert_eq!(pose.opacity, 1.0);
    assert!(pose.rect.width < before.width && pose.rect.width > after.width);

    let settled = window_pose(&scene, delay + scene.enter_ms, 0).expect("window is open");
    assert_eq!(settled.rect, after);
}

#[test]
fn the_settled_moment_shows_the_finished_arrangement() {
    let scene = tall();
    let last = scene.steps.len() - 1;
    for window in &scene.windows {
        let pose = window_pose(&scene, scene.settled_ms(), window.index).expect("all are open");
        assert_eq!(pose.opacity, 1.0);
        assert_eq!(Some(pose.rect), scene.step_rect(last, window.index));
    }
}

#[test]
fn every_window_fades_together_at_the_end_of_the_loop() {
    let scene = tall();
    let near_end = scene.loop_ms() - 1;
    for window in &scene.windows {
        let held = window_pose(&scene, scene.exit_start_ms(), window.index).expect("open");
        assert_eq!(held.opacity, 1.0);

        let fading = window_pose(&scene, near_end, window.index).expect("still drawn");
        assert!(fading.opacity < 0.01, "window {}", window.index);
    }
}

#[test]
fn the_timeline_loops() {
    let scene = tall();
    let loop_ms = scene.loop_ms();
    assert!(loop_ms > 0);

    for t in [0, 200, 1400, loop_ms - 1] {
        assert_eq!(
            window_pose(&scene, t, 0),
            window_pose(&scene, t + loop_ms, 0)
        );
        assert_eq!(
            window_pose(&scene, t, 0),
            window_pose(&scene, t + 2 * loop_ms, 0)
        );
    }
}

#[test]
fn opacity_stays_in_range_for_huge_times() {
    let scene = tall();
    for t in [u32::MAX / 2, u32::MAX - 1, u32::MAX] {
        for window in &scene.windows {
            if let Some(pose) = window_pose(&scene, t, window.index) {
                assert!((0.0..=1.0).contains(&pose.opacity), "t={t}");
            }
        }
    }
}

#[test]
fn an_out_of_bounds_window_has_no_pose() {
    assert_eq!(window_pose(&tall(), 500, 999), None);
}

#[test]
fn easing_is_clamped() {
    assert_eq!(ease(-1.0), 0.0);
    assert!((ease(2.0) - 1.0).abs() < 1e-6);
}
