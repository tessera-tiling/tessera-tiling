// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::HashMap;
use std::thread;

use tessera_core::geometry::Insets;
use tessera_core::layout::{LayoutId, LayoutOptions, WindowId, WindowTile, compute_layout};

use super::layout_fixtures::tiles_of;
use crate::native_layout::rects::rect;

fn calculate(layout: LayoutId, windows: &[WindowTile]) -> Vec<tessera_core::layout::Placement> {
    let options = LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.6,
        margins: Insets::default(),
    };
    compute_layout(layout, rect(-1280, 40, 1280, 800), windows, &options)
        .expect("layout should succeed")
}

#[test]
fn identical_window_inputs_always_produce_identical_placements() {
    for layout in LayoutId::ALL {
        let input = tiles_of(&[40, 10, 30, 20, 50]);
        let expected = calculate(layout, &input);
        for _ in 0..32 {
            assert_eq!(calculate(layout, &input), expected, "layout {layout:?}");
        }
    }
}

#[test]
fn reversing_input_order_reassigns_frames_deterministically() {
    for layout in [
        LayoutId::Tall,
        LayoutId::Wide,
        LayoutId::TwoPane,
        LayoutId::Column,
        LayoutId::Row,
        LayoutId::Grid,
    ] {
        let input = tiles_of(&[7, 3, 9, 1]);
        let mut reversed = input.clone();
        reversed.reverse();
        let forward = calculate(layout, &input);
        let backward = calculate(layout, &reversed);
        assert_ne!(forward, backward, "layout {layout:?}");
        assert_eq!(forward, calculate(layout, &input), "layout {layout:?}");
        assert_eq!(backward, calculate(layout, &reversed), "layout {layout:?}");
        assert_eq!(
            forward.iter().map(|p| p.window).collect::<Vec<_>>(),
            input.iter().map(|w| w.window).collect::<Vec<_>>()
        );
        assert_eq!(
            backward.iter().map(|p| p.window).collect::<Vec<_>>(),
            reversed.iter().map(|w| w.window).collect::<Vec<_>>()
        );
        assert_eq!(
            backward.iter().map(|p| p.frame).collect::<Vec<_>>(),
            forward.iter().map(|p| p.frame).collect::<Vec<_>>(),
            "reversing window input order must preserve layout slot geometry for {layout:?}"
        );
    }
}

#[test]
fn concurrent_layout_calculations_produce_bit_identical_coordinates() {
    let input = tiles_of(&[40, 10, 30, 20, 50]);
    for layout in LayoutId::ALL {
        let expected = calculate(layout, &input);
        let threads: Vec<_> = (0..8)
            .map(|_| {
                let input = input.clone();
                thread::spawn(move || calculate(layout, &input))
            })
            .collect();
        for worker in threads {
            let actual = worker.join().expect("layout thread should finish");
            assert_eq!(
                actual
                    .iter()
                    .map(|placement| placement.frame)
                    .collect::<Vec<_>>(),
                expected
                    .iter()
                    .map(|placement| placement.frame)
                    .collect::<Vec<_>>(),
                "layout {layout:?}"
            );
        }
    }
}

#[test]
fn hash_map_iteration_order_cannot_change_placement_order_or_frames() {
    let ids = [40, 10, 30, 20, 50, 60, 70];
    let area = rect(-1280, 40, 1280, 800);
    let options = LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.6,
        margins: Insets::default(),
    };
    for layout in LayoutId::ALL
        .into_iter()
        .filter(|layout| *layout != LayoutId::Floating)
    {
        let input: Vec<_> = ids
            .iter()
            .map(|id| {
                (
                    WindowId::new(*id),
                    WindowTile {
                        window: WindowId::new(*id),
                    },
                )
            })
            .collect::<HashMap<_, _>>()
            .into_values()
            .collect();
        let expected_order: Vec<_> = input.iter().map(|tile| tile.window).collect();
        let expected =
            compute_layout(layout, area, &input, &options).expect("layout should succeed");
        assert_eq!(
            expected
                .iter()
                .map(|placement| placement.window)
                .collect::<Vec<_>>(),
            expected_order,
            "layout {layout:?}"
        );
        assert_eq!(
            expected,
            compute_layout(layout, area, &input, &options).expect("layout should succeed"),
            "layout {layout:?}"
        );
        // Placement equality must be frame-aware, not just window-aware.
        let first = expected[0];
        let shifted = rect(
            first.frame.x() + 1,
            first.frame.y(),
            first.frame.width(),
            first.frame.height(),
        );
        assert_ne!(
            first,
            tessera_core::layout::Placement {
                window: first.window,
                frame: shifted
            }
        );
        assert_ne!(
            first,
            tessera_core::layout::Placement {
                window: WindowId::new(999),
                frame: first.frame
            }
        );
    }
}
