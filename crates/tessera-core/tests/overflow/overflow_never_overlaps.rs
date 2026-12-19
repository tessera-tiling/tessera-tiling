// SPDX-License-Identifier: GPL-3.0-or-later
//! Exhaustive guarantee: a window that does not fit never overlaps.
//!
//! The window manager may refuse to shrink a window below its real minimum
//! size. The core learns that minimum and uses it as a floor for the column
//! and the row the window occupies. This test sweeps every layout, several
//! window counts and several floor patterns, and asserts the two invariants
//! that keep the screen usable:
//!
//! 1. no two window frames overlap, and
//! 2. a window that has a floor either gets at least that width or height, or
//!    the layout refuses ([`LayoutError::is_refusal`]), which hands the
//!    decision to the overflow policy instead of overlapping.

use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{
    LayoutError, LayoutId, LayoutOptions, LayoutRequest, WindowFrameMargins, WindowMinimumSize,
    compute_layout_with_floors,
};

use crate::overflow::geometry::tiles;

/// Whether the layout may place two windows on the same frame on purpose.
///
/// `maximized` covers the area with every window. The two-pane layouts give
/// every main window the same frame and every other window the same secondary
/// frame. Neither is the overlap this test is about.
fn shares_a_frame_on_purpose(layout: LayoutId, count: usize, main_pane_count: usize) -> bool {
    match layout {
        LayoutId::Maximized => true,
        LayoutId::TwoPane | LayoutId::TwoPaneRight => main_pane_count > 1 || count > 2,
        _ => false,
    }
}

fn options(main_pane_count: usize) -> LayoutOptions {
    LayoutOptions {
        main_pane_count,
        main_pane_ratio: 0.5,
        margins: Insets {
            top: 10,
            right: 10,
            bottom: 10,
            left: 10,
        },
    }
}

fn frame_margins() -> WindowFrameMargins {
    WindowFrameMargins {
        enabled: true,
        smart: false,
        size: 10,
    }
}

fn compute(
    layout: LayoutId,
    count: usize,
    main_pane_count: usize,
    floors: &[u32],
    height_floors: &[u32],
) -> Result<Vec<tessera_core::layout::Placement>, LayoutError> {
    // A wide monitor, as a desktop with a large area.
    let area = Rect::new(1080, 30, 2560, 1410).unwrap();
    let tiles = tiles(count as u64);
    let opts = options(main_pane_count);
    compute_layout_with_floors(
        LayoutRequest {
            width: tessera_core::layout::OutputWidth::Estimated { mm: 0 },
            width_limits: tessera_core::layout::WidthLimits::DEFAULT,
            layout,
            area,
            windows: &tiles,
            options: &opts,
            frame_margins: frame_margins(),
            global_visible_window_count: count,
            minimum_size: WindowMinimumSize::default(),
            smart_gaps: Default::default(),
            zoomed: false,
            ceiling_widths: &[],
            ceiling_heights: &[],
        },
        floors,
        height_floors,
    )
}

/// Every layout, every window count and every floor pattern must never
/// produce overlapping frames.
#[test]
fn no_layout_ever_overlaps_two_windows() {
    for layout in LayoutId::ALL {
        if layout == LayoutId::Floating {
            // The floating layout places nothing at all.
            continue;
        }
        for count in 1..=6usize {
            for main_pane_count in [1usize, 2] {
                if shares_a_frame_on_purpose(layout, count, main_pane_count) {
                    continue;
                }
                // Floor patterns: none, one window, every window, and a floor
                // bigger than the area; the same for the heights.
                let one = |floor: u32| {
                    let mut floors = vec![0; count];
                    floors[count / 2] = floor;
                    floors
                };
                let patterns: Vec<(Vec<u32>, Vec<u32>)> = vec![
                    (vec![0; count], vec![0; count]),
                    (one(642), vec![0; count]),
                    (vec![642; count], vec![0; count]),
                    (vec![5000; count], vec![0; count]),
                    (vec![0; count], one(700)),
                    (vec![0; count], vec![700; count]),
                    (vec![0; count], vec![5000; count]),
                    (one(642), one(700)),
                ];
                for (floors, height_floors) in patterns {
                    let result = compute(layout, count, main_pane_count, &floors, &height_floors);
                    let placements = match result {
                        Ok(placements) => placements,
                        // The layout refused the floors: the overflow policy
                        // takes over, which is the documented fallback.
                        Err(error) if error.is_refusal() => continue,
                        Err(other) => panic!(
                            "{layout:?} with {count} windows, floors {floors:?} and height \
                             floors {height_floors:?}: {other:?}"
                        ),
                    };
                    assert_eq!(
                        placements.len(),
                        count,
                        "{layout:?} with {count} windows must place every window"
                    );
                    for (index, first) in placements.iter().enumerate() {
                        for second in placements.iter().skip(index + 1) {
                            assert!(
                                first.frame.intersection(second.frame).is_none(),
                                "{layout:?} with {count} windows, floors {floors:?} and height \
                                 floors {height_floors:?}: {:?} overlaps {:?}",
                                first.window,
                                second.window
                            );
                        }
                    }
                }
            }
        }
    }
}

/// A window with a floor gets at least that width, or the layout refuses
/// ([`LayoutError::is_refusal`]).
#[test]
fn a_window_with_a_floor_never_gets_less_than_its_minimum() {
    for layout in LayoutId::ALL {
        if !layout.honours_width_floors() {
            continue;
        }
        for count in 1..=6usize {
            for main_pane_count in [1usize, 2] {
                for index in 0..count {
                    let mut floors = vec![0; count];
                    floors[index] = 642;
                    let result = compute(layout, count, main_pane_count, &floors, &[]);
                    let placements = match result {
                        Ok(placements) => placements,
                        Err(error) if error.is_refusal() => continue,
                        Err(other) => panic!(
                            "{layout:?} with {count} windows and floors {floors:?}: {other:?}"
                        ),
                    };
                    let frame = placements[index].frame;
                    assert!(
                        frame.width() >= 642,
                        "{layout:?} with {count} windows: the window with the floor got \
                         {} px, less than the 642 px it needs",
                        frame.width()
                    );
                }
            }
        }
    }
}

/// A window with a height floor gets at least that height, or the layout
/// refuses ([`LayoutError::is_refusal`]); the other windows stay inside the
/// area.
#[test]
fn a_window_with_a_height_floor_never_gets_less_than_its_minimum() {
    let padded = Rect::new(1090, 40, 2540, 1390).unwrap();
    for layout in LayoutId::ALL {
        if !layout.honours_height_floors() {
            continue;
        }
        for count in 1..=6usize {
            for main_pane_count in [1usize, 2] {
                for index in 0..count {
                    let mut height_floors = vec![0; count];
                    height_floors[index] = 700;
                    let result = compute(layout, count, main_pane_count, &[], &height_floors);
                    let placements = match result {
                        Ok(placements) => placements,
                        Err(error) if error.is_refusal() => continue,
                        Err(other) => panic!(
                            "{layout:?} with {count} windows and height floors \
                             {height_floors:?}: {other:?}"
                        ),
                    };
                    let frame = placements[index].frame;
                    assert!(
                        frame.height() >= 700,
                        "{layout:?} with {count} windows: the window with the floor got \
                         {} px, less than the 700 px it needs",
                        frame.height()
                    );
                    for placement in &placements {
                        assert!(
                            padded.intersection(placement.frame) == Some(placement.frame),
                            "{layout:?} with {count} windows and height floors \
                             {height_floors:?}: {:?} leaves the work area",
                            placement.window
                        );
                    }
                }
            }
        }
    }
}

/// Every frame of a tiled layout stays inside the padded work area.
#[test]
fn a_tiled_layout_stays_inside_the_padded_area() {
    for layout in LayoutId::ALL {
        if layout == LayoutId::Floating {
            // The floating layout places nothing at all.
            continue;
        }
        for count in 1..=6usize {
            for main_pane_count in [1usize, 2] {
                let placements = match compute(layout, count, main_pane_count, &vec![0; count], &[])
                {
                    Ok(placements) => placements,
                    Err(error) if error.is_refusal() => continue,
                    Err(other) => panic!("{layout:?} with {count} windows: {other:?}"),
                };
                // Every frame stays inside the padded work area.
                let area = Rect::new(1080, 30, 2560, 1410).unwrap();
                let padded = area
                    .inset(Insets {
                        top: 10,
                        right: 10,
                        bottom: 10,
                        left: 10,
                    })
                    .unwrap();
                for placement in &placements {
                    assert!(
                        padded.intersection(placement.frame) == Some(placement.frame),
                        "{layout:?} with {count} windows: {:?} leaves the work area",
                        placement.window
                    );
                }
            }
        }
    }
}
