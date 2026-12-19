// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::layout::{LayoutId, LayoutOptions, compute_layout};

use super::layout_fixtures::tiles;
use crate::native_layout::rects::rect;

fn default_options() -> LayoutOptions {
    LayoutOptions::default()
}

#[test]
fn tall_layout_stack_height_evenness_for_window_counts_2_to_32() {
    let area = rect(0, 0, 1920, 1080);
    let opts = default_options();

    for count in 2..=32 {
        let placements = compute_layout(LayoutId::Tall, area, &tiles(count as u64), &opts)
            .unwrap_or_else(|err| panic!("Tall layout failed for count {count}: {err:?}"));

        assert_eq!(
            placements.len(),
            count,
            "placement count must match window count"
        );

        let stack_heights: Vec<u32> = placements[1..]
            .iter()
            .map(|placement| placement.frame.height())
            .collect();

        assert_eq!(
            stack_heights.len(),
            count - 1,
            "secondary stack has count - 1 windows"
        );

        let max_height = *stack_heights.iter().max().unwrap();
        let min_height = *stack_heights.iter().min().unwrap();
        let diff = max_height - min_height;

        assert!(
            diff <= 1,
            "Tall layout stack height difference must be <= 1 for window count {count}, got max={max_height}, min={min_height}, diff={diff}"
        );

        let sum_height: u32 = stack_heights.iter().sum();
        assert_eq!(
            sum_height,
            area.height(),
            "stack heights must sum to total area height for count {count}"
        );
    }
}

#[test]
fn wide_layout_stack_width_evenness_for_window_counts_2_to_32() {
    let area = rect(0, 0, 1920, 1080);
    let opts = default_options();

    for count in 2..=32 {
        let placements = compute_layout(LayoutId::Wide, area, &tiles(count as u64), &opts)
            .unwrap_or_else(|err| panic!("Wide layout failed for count {count}: {err:?}"));

        assert_eq!(
            placements.len(),
            count,
            "placement count must match window count"
        );

        let stack_widths: Vec<u32> = placements[1..]
            .iter()
            .map(|placement| placement.frame.width())
            .collect();

        assert_eq!(
            stack_widths.len(),
            count - 1,
            "secondary stack has count - 1 windows"
        );

        let max_width = *stack_widths.iter().max().unwrap();
        let min_width = *stack_widths.iter().min().unwrap();
        let diff = max_width - min_width;

        assert!(
            diff <= 1,
            "Wide layout stack width difference must be <= 1 for window count {count}, got max={max_width}, min={min_width}, diff={diff}"
        );

        let sum_width: u32 = stack_widths.iter().sum();
        assert_eq!(
            sum_width,
            area.width(),
            "stack widths must sum to total area width for count {count}"
        );
    }
}

#[test]
fn remainder_pixels_distributed_evenly_and_never_concentrated_in_single_slot() {
    let test_heights = [725, 999, 1000, 1081, 1337, 1445];
    let opts = default_options();

    for &h in &test_heights {
        let area = rect(0, 0, 1920, h);
        for count in 3..=16 {
            let placements = compute_layout(LayoutId::Tall, area, &tiles(count as u64), &opts)
                .unwrap_or_else(|err| {
                    panic!("Tall layout failed for height {h}, count {count}: {err:?}")
                });

            let stack_heights: Vec<u32> = placements[1..]
                .iter()
                .map(|placement| placement.frame.height())
                .collect();

            let stack_len = (count - 1) as u32;
            let base = h / stack_len;
            let remainder = (h % stack_len) as usize;

            let plus_one_count = stack_heights.iter().filter(|&&val| val == base + 1).count();
            let base_count = stack_heights.iter().filter(|&&val| val == base).count();

            assert_eq!(
                plus_one_count, remainder,
                "exactly remainder slots must receive +1 pixel for h={h}, count={count}"
            );
            assert_eq!(
                base_count,
                (stack_len as usize) - remainder,
                "remaining slots must be exactly base height for h={h}, count={count}"
            );

            if remainder >= 2 {
                for &val in &stack_heights {
                    assert!(
                        val <= base + 1,
                        "remainder must never concentrate into a single slot (val={val}, base={base}, remainder={remainder})"
                    );
                }
            }
        }
    }
}

#[test]
fn stacking_evenness_holds_across_screen_heights() {
    let screen_resolutions = [(1280, 720), (1920, 1080), (2560, 1440), (3840, 2160)];
    let opts = default_options();

    for (w, h) in screen_resolutions {
        let area = rect(0, 0, w, h);
        for count in 2..=32 {
            let tall_placements = compute_layout(LayoutId::Tall, area, &tiles(count as u64), &opts)
                .unwrap_or_else(|err| {
                    panic!("Tall failed for res {w}x{h}, count {count}: {err:?}")
                });

            let stack_heights: Vec<u32> = tall_placements[1..]
                .iter()
                .map(|p| p.frame.height())
                .collect();

            let max_h = *stack_heights.iter().max().unwrap();
            let min_h = *stack_heights.iter().min().unwrap();
            assert!(
                max_h - min_h <= 1,
                "Tall height evenness failed for res {w}x{h}, count {count}: max={max_h}, min={min_h}"
            );

            let wide_placements = compute_layout(LayoutId::Wide, area, &tiles(count as u64), &opts)
                .unwrap_or_else(|err| {
                    panic!("Wide failed for res {w}x{h}, count {count}: {err:?}")
                });

            let stack_widths: Vec<u32> = wide_placements[1..]
                .iter()
                .map(|p| p.frame.width())
                .collect();

            let max_w = *stack_widths.iter().max().unwrap();
            let min_w = *stack_widths.iter().min().unwrap();
            assert!(
                max_w - min_w <= 1,
                "Wide width evenness failed for res {w}x{h}, count {count}: max={max_w}, min={min_w}"
            );
        }
    }
}
