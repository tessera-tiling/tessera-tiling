// SPDX-License-Identifier: GPL-3.0-or-later
//! Aspect-ratio boundary checks for tiled placements.
//!
//! Two invariants are pinned here:
//!
//! 1. The master slot of the paned layouts (`tall`, `wide`) keeps a sane
//!    aspect ratio on a standard display, and the cells of the `grid` layout
//!    mirror the aspect ratio of the monitor they tile.
//! 2. No layout ever produces a slot that collapsed to zero width or zero
//!    height. A request that does not fit is rejected with an error instead
//!    of silently handing out a ribbon-shaped slot.

use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{
    LayoutError, LayoutId, LayoutOptions, WindowId, WindowTile, compute_layout,
};

/// Standard desktop displays used as the reference geometry.
const STANDARD_DISPLAYS: [(u32, u32); 6] = [
    (1920, 1080),
    (2560, 1440),
    (3840, 2160),
    (1366, 768),
    (1280, 1024),
    (2560, 1600),
];

/// The aspect-ratio band a master slot must stay inside.
const MIN_ASPECT: f64 = 0.2;
const MAX_ASPECT: f64 = 5.0;

/// How far a grid cell may drift from the aspect ratio of its monitor.
const GRID_ASPECT_TOLERANCE: f64 = 0.02;

use crate::native_layout::rects::rect;

fn tiles(count: u64) -> Vec<WindowTile> {
    (1..=count)
        .map(|id| WindowTile {
            window: WindowId::new(id),
        })
        .collect()
}

fn options(main_pane_ratio: f64) -> LayoutOptions {
    LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio,
        margins: Insets::default(),
    }
}

fn aspect(frame: Rect) -> f64 {
    f64::from(frame.width()) / f64::from(frame.height())
}

#[test]
fn paned_master_slot_aspect_ratio_stays_within_bounds() {
    for layout in [LayoutId::Tall, LayoutId::Wide] {
        for (width, height) in STANDARD_DISPLAYS {
            for ratio in [0.4, 0.5, 0.6] {
                for count in 1..=8u64 {
                    let placements = compute_layout(
                        layout,
                        rect(0, 0, width, height),
                        &tiles(count),
                        &options(ratio),
                    )
                    .expect("paned layout should fit a standard display");

                    let master = placements[0].frame;
                    let master_aspect = aspect(master);
                    assert!(
                        (MIN_ASPECT..=MAX_ASPECT).contains(&master_aspect),
                        "{layout:?} master slot {master:?} has aspect ratio {master_aspect} \
                         outside [{MIN_ASPECT}, {MAX_ASPECT}] on {width}x{height} with \
                         {count} windows at ratio {ratio}"
                    );
                }
            }
        }
    }
}

#[test]
fn grid_slot_aspect_ratios_mirror_the_monitor_aspect_ratio() {
    // A perfect square count makes the grid a regular `k x k` lattice, so each
    // cell must keep the aspect ratio of the monitor it tiles.
    let displays = STANDARD_DISPLAYS
        .iter()
        .copied()
        .chain([(1080u32, 1920u32)]);
    for (width, height) in displays {
        let monitor_aspect = f64::from(width) / f64::from(height);
        for count in [1u64, 4, 9, 16, 25] {
            let placements = compute_layout(
                LayoutId::Grid,
                rect(0, 0, width, height),
                &tiles(count),
                &options(0.5),
            )
            .expect("grid layout should fit a standard display");

            assert_eq!(placements.len(), count as usize);
            for placement in placements {
                let cell = placement.frame;
                let cell_aspect = aspect(cell);
                let drift = (cell_aspect - monitor_aspect).abs() / monitor_aspect;
                assert!(
                    drift <= GRID_ASPECT_TOLERANCE,
                    "grid cell {cell:?} has aspect ratio {cell_aspect}, which drifts {drift} \
                     from the monitor aspect ratio {monitor_aspect} on {width}x{height} with \
                     {count} windows"
                );
            }
        }
    }
}

#[test]
fn slots_never_collapse_to_zero_width_or_zero_height() {
    let areas = [
        (1920u32, 1080u32),
        (1280, 1024),
        (640, 480),
        (320, 240),
        (100, 100),
        (10, 10),
        (3, 3),
        (2, 2),
        (1, 1),
    ];
    for layout in [LayoutId::Tall, LayoutId::Wide, LayoutId::Grid] {
        for (width, height) in areas {
            for count in 1..=16u64 {
                match compute_layout(
                    layout,
                    rect(0, 0, width, height),
                    &tiles(count),
                    &options(0.5),
                ) {
                    Ok(placements) => {
                        assert_eq!(
                            placements.len(),
                            count as usize,
                            "{layout:?} returned the wrong number of slots on {width}x{height}"
                        );
                        for placement in placements {
                            let frame = placement.frame;
                            let slot_aspect = aspect(frame);
                            assert!(
                                slot_aspect.is_finite() && slot_aspect > 0.0,
                                "{layout:?} produced a slot with a non-positive aspect ratio \
                                 {slot_aspect} on {width}x{height} with {count} windows"
                            );
                        }
                    }
                    Err(error) => assert!(
                        matches!(
                            error,
                            LayoutError::DegenerateGeometry | LayoutError::EmptyArea
                        ),
                        "{layout:?} failed with an unexpected error {error:?} on {width}x{height} \
                         with {count} windows"
                    ),
                }
            }
        }
    }
}
