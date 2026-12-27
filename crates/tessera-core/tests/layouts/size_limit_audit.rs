// SPDX-License-Identifier: GPL-3.0-or-later
//! Matrix of requested size limits against computed tiled frames.
use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{
    LayoutId, LayoutOptions, LayoutRequest, WindowId, WindowTile, compute_layout_with_floors,
};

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
