// SPDX-License-Identifier: GPL-3.0-or-later
//! Physical-pixel to logical-desktop conversion for a per-monitor DPI backend.
//!
//! Fixtures mirror a 150 % primary monitor (2880x1620 physical) with a 100 % monitor on its right.

use tessera_core::geometry::{
    CoordinateSpace, LayoutMonitor, MonitorBounds, Point, RationalScale, Rect, monitor_for,
    monitor_for_observed, place_layout,
};
use tessera_core::geometry::{Edges, Insets};
use tessera_core::geometry_policy::{MonitorSpace, replacement_margins};

fn rect(x: i32, y: i32, w: u32, h: u32) -> Rect {
    Rect::new(x, y, w, h).expect("non-empty fixture rect")
}

fn scale(dpi: u32) -> RationalScale {
    RationalScale::from_dpi(dpi, dpi).expect("supported dpi")
}

fn bounds(key: u64, frame: Rect, primary: bool) -> MonitorBounds {
    MonitorBounds {
        key,
        bounds: frame,
        primary,
    }
}

fn pair() -> [LayoutMonitor; 2] {
    [
        LayoutMonitor {
            monitor: bounds(1, rect(0, 0, 2880, 1620), true),
            scale: scale(144),
        },
        LayoutMonitor {
            monitor: bounds(2, rect(2880, 0, 1920, 1080), false),
            scale: scale(96),
        },
    ]
}

fn spaces() -> [MonitorSpace; 2] {
    let facts = pair();
    let origins = place_layout(&facts).expect("touching monitors place");
    std::array::from_fn(|i| {
        MonitorSpace::new(
            facts[i].monitor.bounds,
            CoordinateSpace::new_with_rotation(origins[i].origin, facts[i].scale, None),
        )
    })
}

#[test]
fn layout_frame_conversion_matches_windows_fixture() {
    let [primary, right] = spaces();
    assert_eq!(primary.logical_frame().unwrap(), rect(0, 0, 1920, 1080));
    assert_eq!(right.logical_frame().unwrap(), rect(1920, 0, 1920, 1080));
}

#[test]
fn scale_conversion_at_150_percent_matches_windows_fixture() {
    let [primary, right] = spaces();
    let logical = rect(100, 100, 600, 400);
    let physical = rect(150, 150, 900, 600);
    assert_eq!(primary.physical_rect(logical).unwrap(), physical);
    assert_eq!(primary.logical_rect(physical).unwrap(), logical);
    // A pixel maps to the logical unit that holds it and never leaves the logical frame.
    assert_eq!(
        primary.logical_point(Point::new(1500, 600)).unwrap(),
        Point::new(1000, 400)
    );
    assert_eq!(
        primary.logical_point(Point::new(2879, 1619)).unwrap(),
        Point::new(1919, 1079)
    );
    // The second monitor is offset by its logical origin and scaled 1:1.
    assert_eq!(
        right.logical_point(Point::new(2883, 10)).unwrap(),
        Point::new(1923, 10)
    );
    assert_eq!(
        right.physical_rect(rect(1930, 20, 100, 50)).unwrap(),
        rect(2890, 20, 100, 50)
    );
}

#[test]
fn overlap_resolution_matches_windows_fixture() {
    let facts = pair().map(|f| f.monitor);
    // Centre on the right monitor wins over a larger overlap on the left one.
    assert_eq!(
        monitor_for_observed(rect(2000, 100, 1800, 300), &facts),
        Some(1)
    );
    // Logical targets pick the largest intersection.
    let logical = [
        bounds(1, rect(0, 0, 1920, 1080), true),
        bounds(2, rect(1920, 0, 1920, 1080), false),
    ];
    assert_eq!(monitor_for(rect(1500, 100, 800, 300), &logical), Some(0));
    // An equal overlap goes to the smallest stable key, not to enumeration order.
    let reversed = [logical[1], logical[0]];
    assert_eq!(monitor_for(rect(1620, 100, 600, 300), &reversed), Some(1));
    // Off every monitor falls back to the primary one.
    assert_eq!(monitor_for(rect(9000, 9000, 10, 10), &logical), Some(0));
}

fn edges(left: i32, top: i32, right: i32, bottom: i32) -> Edges {
    Edges::new(left, top, right, bottom)
}

fn insets(top: u32, right: u32, bottom: u32, left: u32) -> Insets {
    Insets {
        top,
        right,
        bottom,
        left,
    }
}

#[test]
fn a_frame_on_target_is_never_placed_again() {
    let target = edges(100, 100, 500, 400);
    let window = edges(92, 100, 508, 408);
    assert_eq!(
        replacement_margins(target, target, window, insets(0, 0, 0, 0)),
        None
    );
}

#[test]
fn margins_that_did_not_change_are_not_worth_a_second_placement() {
    let target = edges(100, 100, 500, 400);
    let observed = edges(100, 100, 480, 400); // the window refused the size
    let window = edges(92, 100, 488, 408);
    assert_eq!(
        replacement_margins(target, observed, window, insets(0, 8, 8, 8)),
        None
    );
}

#[test]
fn margins_rescaled_by_a_move_between_dpis_are_placed_again() {
    let target = edges(100, 100, 500, 400);
    let observed = edges(104, 100, 496, 396);
    let window = edges(88, 100, 512, 412); // 16 left, 16 right, 16 bottom now
    assert_eq!(
        replacement_margins(target, observed, window, insets(0, 8, 8, 8)),
        Some(insets(0, 16, 16, 16))
    );
}
