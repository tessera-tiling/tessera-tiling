// SPDX-License-Identifier: GPL-3.0-or-later
//! The minimum size of a window is a constraint of the layout solver, in every
//! registered layout, for every window position (the middle ones included) and
//! on both axes.
//!
//! The floors are the real minimums of the owner's session (`xprop`
//! `WM_NORMAL_HINTS`, frame extents 2/2/34/2): Ghostty 136x126, Waterfox
//! 638x120 and Thunar 99x98 client area, so 140x162, 642x156 and 103x134 as
//! outer frames. Every layout must either place every window at no less than
//! its floor, without overlapping any other, or refuse with the typed
//! [`LayoutError::FloorsExceedArea`]; a layout may refuse only when the floors
//! cannot fit, which the generous area of the first test rules out.

use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{
    LayoutError, LayoutId, LayoutOptions, LayoutRequest, Placement, WindowFrameMargins, WindowId,
    WindowMinimumSize, WindowTile, compute_layout_with_floors,
};

/// Outer minimum (width, height) of Ghostty, Waterfox and Thunar.
const GHOSTTY: (u32, u32) = (140, 162);
const WATERFOX: (u32, u32) = (642, 156);
const THUNAR: (u32, u32) = (103, 134);

/// The layouts whose frames are meant to share space.
fn shares_a_frame_on_purpose(layout: LayoutId, count: usize, main_pane_count: usize) -> bool {
    match layout {
        LayoutId::Maximized => true,
        LayoutId::TwoPane | LayoutId::TwoPaneRight => main_pane_count > 1 || count > 2,
        _ => false,
    }
}

/// Floors of `count` windows with Waterfox at `waterfox`; the others alternate
/// between Ghostty and Thunar.
fn minimums(count: usize, waterfox: usize) -> Vec<(u32, u32)> {
    (0..count)
        .map(|index| {
            if index == waterfox {
                WATERFOX
            } else if index % 2 == 0 {
                GHOSTTY
            } else {
                THUNAR
            }
        })
        .collect()
}

fn compute(
    layout: LayoutId,
    area: Rect,
    main_pane_count: usize,
    ratio: f64,
    margin: u32,
    minimums: &[(u32, u32)],
) -> Result<Vec<Placement>, LayoutError> {
    let tiles: Vec<WindowTile> = (0..minimums.len() as u64)
        .map(|id| WindowTile {
            window: WindowId::new(id),
        })
        .collect();
    let options = LayoutOptions {
        main_pane_count,
        main_pane_ratio: ratio,
        margins: Insets {
            top: 10,
            right: 10,
            bottom: 10,
            left: 10,
        },
    };
    let widths: Vec<u32> = minimums.iter().map(|minimum| minimum.0).collect();
    let heights: Vec<u32> = minimums.iter().map(|minimum| minimum.1).collect();
    compute_layout_with_floors(
        LayoutRequest {
            width: tessera_core::layout::OutputWidth::Estimated { mm: 0 },
            width_limits: tessera_core::layout::WidthLimits::DEFAULT,
            layout,
            area,
            windows: &tiles,
            options: &options,
            frame_margins: WindowFrameMargins {
                enabled: margin > 0,
                smart: false,
                size: margin,
            },
            global_visible_window_count: minimums.len(),
            minimum_size: WindowMinimumSize::default(),
            smart_gaps: Default::default(),
            zoomed: false,

            ceiling_widths: &[],
            ceiling_heights: &[],
        },
        &widths,
        &heights,
    )
}

/// What is wrong with `placements`, if anything.
fn violations(
    layout: LayoutId,
    main_pane_count: usize,
    minimums: &[(u32, u32)],
    placements: &[Placement],
) -> Vec<String> {
    let mut found = Vec::new();
    if placements.len() != minimums.len() {
        found.push(format!("placed {} of {}", placements.len(), minimums.len()));
        return found;
    }
    for (index, (placement, minimum)) in placements.iter().zip(minimums).enumerate() {
        let frame = placement.frame;
        if frame.width() < minimum.0 || frame.height() < minimum.1 {
            found.push(format!(
                "window {index} got {}x{}, below its minimum {}x{}",
                frame.width(),
                frame.height(),
                minimum.0,
                minimum.1
            ));
        }
    }
    if !shares_a_frame_on_purpose(layout, minimums.len(), main_pane_count) {
        for (index, first) in placements.iter().enumerate() {
            for (other, second) in placements.iter().enumerate().skip(index + 1) {
                if first.frame.intersection(second.frame).is_some() {
                    found.push(format!(
                        "window {index} {:?} overlaps window {other} {:?}",
                        first.frame, second.frame
                    ));
                }
            }
        }
    }
    found
}

/// Every layout, every window count from 3 (a window with a neighbour on each
/// side) to 6, Waterfox at every position, both pane counts, ratios from the
/// extremes to the middle, with and without frame margins, on an area where
/// the floors fit: the layout must place every window at its floor or above,
/// disjoint from the others, and must not refuse.
#[test]
fn every_layout_honours_every_floor_as_a_constraint_when_they_fit() {
    let area = Rect::new(0, 0, 3840, 2160).unwrap();
    let mut failures = Vec::new();
    for layout in LayoutId::ALL {
        if layout == LayoutId::Floating {
            // Floating returns the backend frames verbatim; it has no solver.
            continue;
        }
        for count in 3..=6usize {
            for waterfox in 0..count {
                for main_pane_count in [1usize, 2] {
                    for ratio in [0.1, 0.25, 0.5, 0.75, 0.9] {
                        for margin in [0u32, 8] {
                            let minimums = minimums(count, waterfox);
                            let case = format!(
                                "{layout:?} count {count} waterfox {waterfox} main \
                                 {main_pane_count} ratio {ratio} margin {margin}"
                            );
                            match compute(layout, area, main_pane_count, ratio, margin, &minimums) {
                                Ok(placements) => {
                                    for problem in
                                        violations(layout, main_pane_count, &minimums, &placements)
                                    {
                                        failures.push(format!("{case}: {problem}"));
                                    }
                                }
                                Err(error) => failures.push(format!("{case}: refused {error:?}")),
                            }
                        }
                    }
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} violations, first 25:\n{}",
        failures.len(),
        failures
            .iter()
            .take(25)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// On a tight area the same sweep may refuse, but only with the typed
/// refusal, and whatever it places still honours every floor.
#[test]
fn a_tight_area_places_at_the_floors_or_refuses_with_the_typed_error() {
    let area = Rect::new(0, 0, 1920, 1080).unwrap();
    let mut failures = Vec::new();
    for layout in LayoutId::ALL {
        if layout == LayoutId::Floating {
            continue;
        }
        for count in 3..=6usize {
            for waterfox in 0..count {
                for ratio in [0.1, 0.5, 0.9] {
                    let minimums = minimums(count, waterfox);
                    let case =
                        format!("{layout:?} count {count} waterfox {waterfox} ratio {ratio}");
                    match compute(layout, area, 1, ratio, 8, &minimums) {
                        Ok(placements) => {
                            for problem in violations(layout, 1, &minimums, &placements) {
                                failures.push(format!("{case}: {problem}"));
                            }
                        }
                        Err(
                            LayoutError::FloorsExceedArea
                            | LayoutError::StripFloorsExceedArea { .. },
                        ) => {}
                        Err(other) => failures.push(format!("{case}: untyped refusal {other:?}")),
                    }
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} violations, first 25:\n{}",
        failures.len(),
        failures
            .iter()
            .take(25)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

/// A window whose minimum is larger than the whole area can never be placed:
/// every layout refuses with the typed error, whichever position the window
/// holds and on whichever axis it is too big.
#[test]
fn a_floor_larger_than_the_area_is_refused_by_every_layout() {
    let area = Rect::new(0, 0, 1920, 1080).unwrap();
    let mut failures = Vec::new();
    for layout in LayoutId::ALL {
        if layout == LayoutId::Floating {
            continue;
        }
        for count in 1..=5usize {
            for big in 0..count {
                for (width, height) in [(5000u32, 100u32), (100, 5000)] {
                    let mut minimums = vec![(103u32, 134u32); count];
                    minimums[big] = (width, height);
                    let result = compute(layout, area, 1, 0.5, 0, &minimums);
                    if !matches!(
                        result,
                        Err(LayoutError::FloorsExceedArea
                            | LayoutError::StripFloorsExceedArea { .. })
                    ) {
                        failures.push(format!(
                            "{layout:?} count {count} window {big} minimum {width}x{height}: \
                             {result:?}"
                        ));
                    }
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} violations, first 25:\n{}",
        failures.len(),
        failures
            .iter()
            .take(25)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}

fn gap_tile(id: u64) -> WindowTile {
    WindowTile {
        window: WindowId::new(id),
    }
}

fn gap_options() -> LayoutOptions {
    LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        margins: Insets {
            top: 10,
            right: 10,
            bottom: 10,
            left: 10,
        },
    }
}

fn gap_frame_margins() -> WindowFrameMargins {
    WindowFrameMargins {
        enabled: true,
        smart: false,
        size: 10,
    }
}

/// A learned floor on a middle column must not eat the margin between columns.
#[test]
fn the_floor_does_not_eat_the_gap_between_the_columns() {
    // Work area of the right monitor: 2560 px wide, starting at 1080.
    let area = Rect::new(1080, 40, 2560, 1390).unwrap();
    let tiles = vec![gap_tile(1), gap_tile(2), gap_tile(3)];
    let opts = gap_options();
    let margins = gap_frame_margins();

    let request = LayoutRequest {
        width: tessera_core::layout::OutputWidth::Estimated { mm: 0 },
        width_limits: tessera_core::layout::WidthLimits::DEFAULT,
        layout: LayoutId::ThreeColumnRight,
        area,
        windows: &tiles,
        options: &opts,
        frame_margins: margins,
        global_visible_window_count: 3,
        minimum_size: WindowMinimumSize::default(),
        smart_gaps: Default::default(),
        zoomed: false,
        ceiling_widths: &[],
        ceiling_heights: &[],
    };

    // The Firefox-like window in the middle column learned a 642 px floor.
    let placements = compute_layout_with_floors(request, &[0, 642, 0], &[]).unwrap();

    // Every pair of neighbouring windows keeps the 10 px gap.
    let mut by_x: Vec<_> = placements.iter().collect();
    by_x.sort_by_key(|placement| placement.frame.x());
    for pair in by_x.windows(2) {
        let left = pair[0].frame;
        let right = pair[1].frame;
        let gap = right.x() - (left.x() + left.width() as i32);
        assert_eq!(
            gap, 10,
            "expected a 10 px gap between the columns, got {gap}"
        );
    }

    // The floored window keeps at least its learned minimum.
    let floored = placements
        .iter()
        .find(|placement| placement.window == WindowId::new(2))
        .expect("the floored window must be placed");
    assert!(
        floored.frame.width() >= 642,
        "the floored window must keep its 642 px floor, got {}",
        floored.frame.width()
    );
}
