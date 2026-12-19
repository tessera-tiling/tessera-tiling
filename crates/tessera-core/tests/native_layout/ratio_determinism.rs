// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{
    LayoutId, LayoutOptions, Placement, WindowId, WindowTile, compute_layout,
};

fn placements(width: u32, ratio: f64) -> Vec<Placement> {
    let windows = [
        WindowTile {
            window: WindowId::new(1),
        },
        WindowTile {
            window: WindowId::new(2),
        },
    ];
    let options = LayoutOptions {
        main_pane_ratio: ratio,
        margins: Insets {
            left: 10,
            right: 10,
            top: 5,
            bottom: 5,
        },
        ..LayoutOptions::default()
    };
    compute_layout(
        LayoutId::Tall,
        Rect::new(20, 30, width, 210).unwrap(),
        &windows,
        &options,
    )
    .expect("valid tall layout")
}

#[test]
fn quarter_and_three_quarters_use_inset_width() {
    for (ratio, main_width, stack_width) in [(0.25, 200, 600), (0.75, 600, 200)] {
        let result = placements(820, ratio);
        assert_eq!(result[0].frame, Rect::new(30, 35, main_width, 200).unwrap());
        assert_eq!(
            result[1].frame,
            Rect::new(30 + main_width as i32, 35, stack_width, 200).unwrap()
        );
    }
}

#[test]
fn ratio_changes_reproduce_exact_rounded_coordinates() {
    for (ratio, boundary) in [(0.25, 230), (0.5, 431), (0.75, 631)] {
        let expected = placements(821, ratio);
        assert_eq!(expected[1].frame.x(), boundary);
        for other in [0.25, 0.5, 0.75, ratio] {
            let _ = placements(821, other);
            assert_eq!(placements(821, ratio), expected);
        }
    }
}

#[test]
fn column_widths_conserve_usable_width_across_ratios() {
    for width in [820, 821] {
        for ratio in [0.25, 0.4, 0.5, 0.6, 0.75] {
            let result = placements(width, ratio);
            let main = result[0].frame;
            let stack = result[1].frame;
            assert_eq!(main.width() + stack.width(), width - 20);
            assert_eq!(stack.x(), main.x() + main.width() as i32);
            assert_eq!(stack.x() + stack.width() as i32, 20 + width as i32 - 10);
        }
    }
}
