// SPDX-License-Identifier: GPL-3.0-or-later
//! Matrix of requested size limits against computed tiled frames.
use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{
    LayoutId, LayoutOptions, LayoutRequest, WindowId, WindowTile, compute_layout_with_floors,
};

use proptest::prelude::*;
use proptest::test_runner::{Config as ProptestConfig, RngSeed};

fn layout_strategy() -> impl Strategy<Value = LayoutId> {
    prop::sample::select(LayoutId::ALL.to_vec())
}

fn minimum_strategy() -> impl Strategy<Value = u32> {
    prop_oneof![Just(0), 80u32..=900]
}

fn maximum(minimum: u32, largest_floor: u32, area: u32, choice: u32) -> u32 {
    if choice == 0 {
        0
    } else {
        let lower = minimum.max(largest_floor).max(80);
        lower + (area - lower) * (choice - 1) / 999
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 2_000,
        failure_persistence: None,
        rng_seed: RngSeed::Fixed(0xCAFE_BABE_0005),
        ..ProptestConfig::default()
    })]
    #[test]
    fn generated_minimums_and_maximums_stay_in_disjoint_slots(
        layout in layout_strategy(),
        width in 900u32..=1800,
        height in 900u32..=1800,
        count in 1usize..=6,
        min_widths in prop::collection::vec(minimum_strategy(), 6),
        min_heights in prop::collection::vec(minimum_strategy(), 6),
        width_choices in prop::collection::vec(0u32..=1000, 6),
        height_choices in prop::collection::vec(0u32..=1000, 6),
    ) {
        let area = Rect::new(10, 40, width, height).unwrap();
        let windows: Vec<_> = (0..count)
            .map(|id| WindowTile { window: WindowId::new(id as u64) })
            .collect();
        let options = LayoutOptions::default();
        let min_w = min_widths[..count].to_vec();
        let min_h = min_heights[..count].to_vec();
        let largest_min_w = min_w.iter().copied().max().unwrap_or(0);
        let largest_min_h = min_h.iter().copied().max().unwrap_or(0);
        let max_w: Vec<_> = min_w.iter().zip(&width_choices)
            .map(|(minimum, choice)| maximum(*minimum, largest_min_w, width, *choice))
            .collect();
        let max_h: Vec<_> = min_h.iter().zip(&height_choices)
            .map(|(minimum, choice)| maximum(*minimum, largest_min_h, height, *choice))
            .collect();
        let compute = || {
            let mut request = LayoutRequest::new(layout, area, &windows, &options);
            request.ceiling_widths = &max_w;
            request.ceiling_heights = &max_h;
            compute_layout_with_floors(request, &min_w, &min_h)
        };
        let result = compute();
        prop_assert_eq!(result.clone(), compute(), "{:?} must be deterministic", layout);
        let placements = match result {
            Ok(placements) => placements,
            Err(error) => {
                prop_assert!(error.is_refusal(), "unexpected {layout:?} error: {error:?}");
                return Ok(());
            }
        };
        if layout == LayoutId::Floating {
            prop_assert!(placements.is_empty());
            return Ok(());
        }
        prop_assert_eq!(placements.len(), count);
        for (index, placement) in placements.iter().enumerate() {
            let frame = placement.frame;
            prop_assert!(area.intersection(frame) == Some(frame), "{layout:?}: {frame:?} outside {area:?}");
            prop_assert!(frame.width() >= min_w[index], "{layout:?}: width {frame:?}, minimum {}", min_w[index]);
            prop_assert!(frame.height() >= min_h[index], "{layout:?}: height {frame:?}, minimum {}", min_h[index]);
            prop_assert!(max_w[index] == 0 || frame.width() <= max_w[index], "{layout:?}: width {frame:?}, maximum {}", max_w[index]);
            prop_assert!(max_h[index] == 0 || frame.height() <= max_h[index], "{layout:?}: height {frame:?}, maximum {}", max_h[index]);
            for other in placements.iter().skip(index + 1) {
                if layout == LayoutId::Maximized
                    || (matches!(layout, LayoutId::TwoPane | LayoutId::TwoPaneRight)
                        && index >= options.main_pane_count)
                {
                    continue;
                }
                prop_assert!(frame.intersection(other.frame).is_none(), "{layout:?}: overlap {frame:?} {:?}", other.frame);
            }
        }
    }
}

#[test]
fn minimum_wins_when_it_exceeds_the_same_windows_maximum() {
    let area = Rect::new(0, 0, 1800, 1129).unwrap();
    let windows = [
        WindowTile {
            window: WindowId::new(1),
        },
        WindowTile {
            window: WindowId::new(2),
        },
    ];
    let options = LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        margins: Insets::default(),
    };
    let mut request = LayoutRequest::new(LayoutId::Tall, area, &windows, &options);
    request.ceiling_widths = &[300, 0];
    let placements = compute_layout_with_floors(request, &[600, 0], &[0, 0])
        .expect("contradictory bounds keep the minimum without overlapping");
    assert!(
        placements[0]
            .frame
            .intersection(placements[1].frame)
            .is_none()
    );
}
#[test]
fn size_limit_matrix_preserves_geometry_and_each_windows_limits() {
    let mut failures = Vec::new();
    let mut solvable = 0;
    let mut failing_cases = 0;
    for layout in LayoutId::ALL {
        if matches!(layout, LayoutId::Floating | LayoutId::Maximized) {
            continue;
        }
        for (width, height) in [(1800, 1129), (900, 1600)] {
            for count in 1..=6 {
                for limited in [1, count] {
                    for (kind, min_w, min_h, max_w, max_h) in [
                        ("min-width", 800, 0, 0, 0),
                        ("min-height", 0, 600, 0, 0),
                        ("min-both", 800, 600, 0, 0),
                        ("max-width", 0, 0, 500, 0),
                        ("max-height", 0, 0, 0, 400),
                        ("max-both", 0, 0, 500, 400),
                        ("fixed-width", 500, 0, 500, 0),
                        ("fixed-height", 0, 400, 0, 400),
                        ("fixed-both", 500, 400, 500, 400),
                    ] {
                        let area = Rect::new(10, 40, width, height).unwrap();
                        let windows: Vec<_> = (0..count)
                            .map(|id| WindowTile {
                                window: WindowId::new(id as u64),
                            })
                            .collect();
                        let options = LayoutOptions {
                            margins: Insets {
                                top: 5,
                                right: 5,
                                bottom: 5,
                                left: 5,
                            },
                            ..Default::default()
                        };
                        let mut mins_w = vec![0; count];
                        let mut mins_h = vec![0; count];
                        let mut maxs_w = vec![0; count];
                        let mut maxs_h = vec![0; count];
                        for i in 0..limited {
                            mins_w[i] = min_w;
                            mins_h[i] = min_h;
                            maxs_w[i] = max_w;
                            maxs_h[i] = max_h;
                        }
                        let mut request = LayoutRequest::new(layout, area, &windows, &options);
                        request.ceiling_widths = &maxs_w;
                        request.ceiling_heights = &maxs_h;
                        match compute_layout_with_floors(request, &mins_w, &mins_h) {
                            Err(error) if error.is_refusal() => continue,
                            Err(error) => failures.push(format!(
                                "{layout:?} {width}x{height} n={count} limited={limited} {kind}: unexpected {error:?}"
                            )),
                            Ok(placements) => {
                                solvable += 1;
                                let before = failures.len();
                                for (i, placement) in placements.iter().enumerate() {
                                    let frame = placement.frame;
                                    let right = i64::from(frame.x()) + i64::from(frame.width());
                                    let bottom = i64::from(frame.y()) + i64::from(frame.height());
                                    if frame.x() < area.x()
                                        || frame.y() < area.y()
                                        || right > i64::from(area.x()) + i64::from(width)
                                        || bottom > i64::from(area.y()) + i64::from(height)
                                    {
                                        failures.push(format!(
                                            "{layout:?} {width}x{height} n={count} limited={limited} {kind}: outside {frame:?}"
                                        ));
                                    }
                                    if i < limited
                                        && (frame.width() < min_w
                                            || frame.height() < min_h
                                            || (max_w != 0 && frame.width() > max_w)
                                            || (max_h != 0 && frame.height() > max_h))
                                    {
                                        failures.push(format!(
                                            "{layout:?} {width}x{height} n={count} limited={limited} {kind}: window {i} got {frame:?}"
                                        ));
                                    }
                                    for other in placements.iter().skip(i + 1) {
                                        if matches!(layout, LayoutId::TwoPane | LayoutId::TwoPaneRight)
                                            && i >= options.main_pane_count
                                        {
                                            continue;
                                        }
                                        if frame.intersection(other.frame).is_some() {
                                            failures.push(format!(
                                                "{layout:?} {width}x{height} n={count} limited={limited} {kind}: overlap {frame:?} {:?}",
                                                other.frame
                                            ));
                                        }
                                    }
                                }
                                if failures.len() != before {
                                    failing_cases += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    for failure in &failures {
        eprintln!("{failure}");
    }
    eprintln!(
        "solvable cases: {solvable}; passed: {}; failed: {failing_cases}; violations: {}",
        solvable - failing_cases,
        failures.len()
    );
    assert!(failures.is_empty(), "{} matrix violations", failures.len());
}
