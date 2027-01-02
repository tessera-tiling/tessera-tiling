// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::Rect;
use tessera_core::layout::{
    LayoutId, LayoutOptions, LayoutRequest, OutputWidth, WindowId, WindowTile,
    compute_layout_with_margins,
};
use tessera_ui::preferences::layout_preview_slug;
use tessera_ui::preview::{build_scene, build_scene_with};
use tessera_ui::toolkit::drawn::DrawnValues;

const PREVIEW_AREA: Rect = DrawnValues::DEFAULT.preview.area;

#[test]
fn every_layout_builds_a_scene_with_in_bounds_non_empty_frames() {
    let options = LayoutOptions::default();

    for layout in LayoutId::ALL {
        let scene = build_scene(layout, &options)
            .unwrap_or_else(|| panic!("failed to build preview scene for layout {layout:?}"));

        assert_eq!(scene.area, PREVIEW_AREA);
        assert!(
            !scene.windows.is_empty(),
            "layout {layout:?} has no windows"
        );

        for (i, window) in scene.windows.iter().enumerate() {
            assert_eq!(window.index, i);
            assert!(
                window.frame.width() > 0,
                "window {i} in layout {layout:?} has zero width"
            );
            assert!(
                window.frame.height() > 0,
                "window {i} in layout {layout:?} has zero height"
            );

            // In-bounds checks against PREVIEW_AREA
            assert!(
                window.frame.x() >= PREVIEW_AREA.x(),
                "window {i} in layout {layout:?} starts left of preview area"
            );
            assert!(
                window.frame.y() >= PREVIEW_AREA.y(),
                "window {i} in layout {layout:?} starts above preview area"
            );
            let right = window.frame.x() + window.frame.width() as i32;
            let bottom = window.frame.y() + window.frame.height() as i32;
            let preview_right = PREVIEW_AREA.x() + PREVIEW_AREA.width() as i32;
            let preview_bottom = PREVIEW_AREA.y() + PREVIEW_AREA.height() as i32;
            assert!(
                right <= preview_right,
                "window {i} in layout {layout:?} exceeds preview width"
            );
            assert!(
                bottom <= preview_bottom,
                "window {i} in layout {layout:?} exceeds preview height"
            );
        }
    }
}

#[test]
fn slugs_are_unique_and_non_empty() {
    let mut slugs: Vec<&'static str> = LayoutId::ALL
        .iter()
        .map(|&id| layout_preview_slug(id))
        .collect();
    assert!(slugs.iter().all(|slug| !slug.is_empty()));

    let layouts = slugs.len();
    slugs.sort_unstable();
    slugs.dedup();
    assert_eq!(slugs.len(), layouts);
}

#[test]
fn floating_frames_lie_inside_the_preview_area() {
    let options = LayoutOptions::default();
    let scene = build_scene(LayoutId::Floating, &options).expect("build floating scene");
    assert!(!scene.windows.is_empty());

    for window in &scene.windows {
        let frame = window.frame;
        assert!(frame.width() > 0 && frame.height() > 0);
        assert!(frame.x() >= PREVIEW_AREA.x());
        assert!(frame.y() >= PREVIEW_AREA.y());
        assert!(frame.x() + frame.width() as i32 <= PREVIEW_AREA.x() + PREVIEW_AREA.width() as i32);
        assert!(
            frame.y() + frame.height() as i32 <= PREVIEW_AREA.y() + PREVIEW_AREA.height() as i32
        );
    }
}

#[test]
fn extreme_ratio_and_oversized_main_pane_count_do_not_panic() {
    let extreme_ratios = [0.01, 0.99];
    let extreme_counts = [1, 9];

    for layout in LayoutId::ALL {
        for &ratio in &extreme_ratios {
            for &count in &extreme_counts {
                let options = LayoutOptions {
                    main_pane_count: count,
                    main_pane_ratio: ratio,
                    margins: Default::default(),
                };
                // A layout may decline extreme input, but a scene it does
                // build must still show real, drawable windows.
                if let Some(scene) = build_scene(layout, &options) {
                    assert!(
                        !scene.windows.is_empty(),
                        "{layout:?} at ratio {ratio}, count {count}: empty scene"
                    );
                    for window in &scene.windows {
                        assert!(
                            window.frame.width() > 0 && window.frame.height() > 0,
                            "{layout:?} at ratio {ratio}, count {count}: degenerate frame"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn arrivals_are_staggered_and_the_loop_covers_every_phase() {
    let options = LayoutOptions::default();
    let scene = build_scene(LayoutId::Tall, &options).expect("build tall scene");
    assert_eq!(scene.windows.len(), 4);

    assert_eq!(scene.windows[0].enter_delay_ms, 0);
    for pair in scene.windows.windows(2) {
        let gap = pair[1].enter_delay_ms - pair[0].enter_delay_ms;
        assert!(
            gap >= scene.enter_ms,
            "a window arrives only after the previous change has settled"
        );
    }

    let last_arrival = scene.windows.last().unwrap().enter_delay_ms;
    assert_eq!(scene.settled_ms(), last_arrival + scene.enter_ms);
    assert_eq!(scene.exit_start_ms(), scene.settled_ms() + scene.hold_ms);
    assert_eq!(scene.loop_ms(), scene.exit_start_ms() + scene.exit_ms);
}

#[test]
fn every_step_arranges_only_the_windows_already_open() {
    let options = LayoutOptions::default();
    for layout in LayoutId::ALL {
        let scene = build_scene(layout, &options).expect("build scene");
        assert_eq!(scene.steps.len(), scene.windows.len());
        for (step, frames) in scene.steps.iter().enumerate() {
            assert_eq!(frames.len(), step + 1, "{layout:?} step {step}");
        }

        let last = scene.steps.last().expect("a scene has steps");
        for window in &scene.windows {
            assert_eq!(
                window.frame, last[window.index],
                "{layout:?}: the final frame is the last arrangement"
            );
        }
    }
}

#[test]
fn a_new_window_makes_the_open_windows_move() {
    let options = LayoutOptions::default();
    let scene = build_scene(LayoutId::Tall, &options).expect("build tall scene");

    assert_eq!(
        scene.steps[0][0], PREVIEW_AREA,
        "one window takes the screen"
    );
    assert_eq!(
        scene.steps[1][0].width(),
        PREVIEW_AREA.width() / 2,
        "the second window takes half of it"
    );
}

#[test]
fn steps_come_from_the_core_layout_math() {
    let options = LayoutOptions::default();
    for layout in LayoutId::ALL {
        if layout == LayoutId::Floating {
            continue;
        }
        let scene = build_scene(layout, &options).expect("build scene");
        for (step, frames) in scene.steps.iter().enumerate() {
            let tiles: Vec<WindowTile> = (1..=(step as u64 + 1))
                .map(|id| WindowTile {
                    window: WindowId::new(id),
                })
                .collect();
            let mut request = LayoutRequest::new(layout, PREVIEW_AREA, &tiles, &options);
            // The picture represents a desktop. Its canvas width is not a monitor measurement.
            if layout == LayoutId::AdaptiveColumns {
                request.width = OutputWidth::Estimated { mm: 697 };
            }
            let placements = compute_layout_with_margins(request).expect("the layout computes");
            for (index, frame) in frames.iter().enumerate() {
                let expected = placements
                    .iter()
                    .find(|placement| placement.window == tiles[index].window)
                    .expect("every window is placed");
                assert_eq!(
                    *frame, expected.frame,
                    "{layout:?} step {step} window {index}"
                );
            }
        }
    }
}

#[test]
fn the_accent_goes_to_the_main_pane() {
    let options = LayoutOptions {
        main_pane_count: 2,
        ..LayoutOptions::default()
    };
    let scene = build_scene(LayoutId::Tall, &options).expect("build tall scene");
    let accent: Vec<bool> = scene.windows.iter().map(|window| window.accent).collect();
    assert_eq!(accent, [true, true, false, false]);
}

#[test]
fn without_a_main_pane_the_accent_goes_to_the_first_window() {
    for layout in [LayoutId::Floating, LayoutId::Bsp, LayoutId::Grid] {
        let scene = build_scene(layout, &LayoutOptions::default()).expect("build scene");
        let accent: Vec<bool> = scene.windows.iter().map(|window| window.accent).collect();
        assert_eq!(accent.first(), Some(&true), "{layout:?}");
        assert!(accent.iter().skip(1).all(|accent| !accent), "{layout:?}");
    }
}

#[test]
fn frames_follow_the_window_count() {
    use tessera_ui::preview::arrangement_frames;

    let options = LayoutOptions::default();
    let tall = LayoutId::ALL
        .into_iter()
        .find(|layout| layout.is_paned())
        .expect("a paned layout");

    let one = arrangement_frames(tall, 1, &options).expect("one window");
    assert_eq!(one.len(), 1);
    // Padding 3.5 and half a gap (1.0) on every side: the frame fills the area.
    assert!((one[0].x - 4.5).abs() < 1e-9 && (one[0].y - 4.5).abs() < 1e-9);
    assert!((one[0].width - 151.0).abs() < 1e-9 && (one[0].height - 91.0).abs() < 1e-9);

    assert_eq!(
        arrangement_frames(tall, 3, &options).map(|f| f.len()),
        Some(3)
    );

    let refused = LayoutOptions {
        main_pane_count: 0,
        ..LayoutOptions::default()
    };
    assert_eq!(arrangement_frames(tall, 3, &refused), None);
}

#[test]
fn windows_stacked_on_one_frame_count_as_hidden() {
    let options = LayoutOptions::default();
    assert_eq!(
        build_scene(LayoutId::Maximized, &options)
            .unwrap()
            .hidden_windows(),
        3
    );
    assert_eq!(
        build_scene(LayoutId::Tall, &options)
            .unwrap()
            .hidden_windows(),
        0
    );
}

/// A sample picture stands for a desktop monitor: the engine places the same number of windows on
/// one ten times as large as the picture, and each window has the same place on both.
#[test]
fn every_picture_shows_what_the_engine_does_with_as_many_windows() {
    let options = LayoutOptions::default();
    let monitor = Rect::new(0, 0, 1600, 1000).expect("a monitor");
    for layout in LayoutId::ALL {
        for count in 1..=6 {
            let scene = build_scene_with(layout, &options, count).expect("a scene");
            let windows: Vec<WindowTile> = (1..=count)
                .map(|id| WindowTile {
                    window: WindowId::new(id),
                })
                .collect();
            let mut request = LayoutRequest::new(layout, monitor, &windows, &options);
            request.width = OutputWidth::Measured { mm: 697 };
            let placed = compute_layout_with_margins(request).expect("the engine places them");
            if layout == LayoutId::Floating {
                assert!(
                    placed.is_empty(),
                    "the engine leaves floating windows alone"
                );
                continue;
            }
            assert_eq!(scene.windows.len(), placed.len(), "{layout:?}, {count}");
            for (tile, drawn) in windows.iter().zip(&scene.windows) {
                let real = placed
                    .iter()
                    .find(|placement| placement.window == tile.window)
                    .expect("a place for each window")
                    .frame;
                let edges = |frame: Rect| {
                    let (x, y) = (f64::from(frame.x()), f64::from(frame.y()));
                    let (width, height) = (f64::from(frame.width()), f64::from(frame.height()));
                    [x, y, x + width, y + height]
                };
                for (drawn, real) in edges(drawn.frame).into_iter().zip(edges(real)) {
                    assert!(
                        (drawn - real / 10.0).abs() <= 1.0,
                        "{layout:?}, {count} windows: the picture has {drawn}, the engine {real}"
                    );
                }
            }
        }
    }
}
