// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]

use tessera_backend_x11::xfwm4::ewmh::{DockStrut, dock_reservations, parse_strut_partial};
use tessera_backend_x11::xfwm4::randr::MonitorGeometry;
use tessera_core::geometry::{EdgeBand, Rect, work_area};

use crate::common;
use common::cardinals;

fn rect_of(geometry: MonitorGeometry) -> Option<Rect> {
    Rect::new(geometry.x, geometry.y, geometry.width, geometry.height)
}

/// The work area of `monitor` under range-only struts (docks without a frame).
fn work_area_for_monitor(
    monitor: MonitorGeometry,
    root: MonitorGeometry,
    struts: &[[u32; 12]],
) -> Option<Rect> {
    let docks: Vec<_> = struts
        .iter()
        .map(|&strut| DockStrut { strut, frame: None })
        .collect();
    work_area(
        rect_of(monitor)?,
        rect_of(root)?,
        &dock_reservations(&docks, root),
    )
}

fn empty_strut() -> [u32; 12] {
    [0; 12]
}

#[test]
fn partial_strut_end_is_exclusive_and_empty_range_does_not_overlap() {
    let monitor = MonitorGeometry {
        x: 100,
        y: 0,
        width: 100,
        height: 100,
    };
    let root = MonitorGeometry {
        x: 0,
        y: 0,
        width: 200,
        height: 100,
    };
    let mut top = empty_strut();
    top[2] = 10;
    top[8] = 0;
    top[9] = 100;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[top]),
        Rect::new(100, 0, 100, 100)
    );
    top[8] = 100;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[top]),
        Rect::new(100, 0, 100, 100)
    );
    top[9] = 101;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[top]),
        Rect::new(100, 10, 100, 90)
    );
}

/// xfwm4-4.20.0 `clientValidateNetStrut` (`src/netwm.c:993-1028`) zeroes a
/// strut cardinal that is greater than or equal to the corresponding screen
/// dimension. A degenerate strut is dropped instead of collapsing the whole
/// work area.
#[test]
fn degenerate_strut_is_discarded_and_keeps_the_other_edges_valid() {
    let monitor = MonitorGeometry {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    let root = monitor;

    // Zero cardinals never inset anything.
    assert_eq!(
        work_area_for_monitor(monitor, root, &[empty_strut()]),
        Rect::new(0, 0, 1920, 1080)
    );

    // Left strut exactly as wide as the screen is degenerate and discarded.
    let mut left_equal = empty_strut();
    left_equal[0] = 1920;
    left_equal[4] = 0;
    left_equal[5] = 1079;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[left_equal]),
        Rect::new(0, 0, 1920, 1080)
    );

    // Left strut wider than the screen is degenerate and discarded.
    let mut left_above = empty_strut();
    left_above[0] = 1921;
    left_above[4] = 0;
    left_above[5] = 1079;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[left_above]),
        Rect::new(0, 0, 1920, 1080)
    );

    // Top strut taller than the screen is degenerate and discarded.
    let mut top_above = empty_strut();
    top_above[2] = 1081;
    top_above[8] = 0;
    top_above[9] = 1919;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[top_above]),
        Rect::new(0, 0, 1920, 1080)
    );

    // Right strut exactly as wide as the screen is degenerate and discarded.
    let mut right_equal = empty_strut();
    right_equal[1] = 1920;
    right_equal[6] = 0;
    right_equal[7] = 1079;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[right_equal]),
        Rect::new(0, 0, 1920, 1080)
    );

    // Bottom strut exactly as tall as the screen is degenerate and discarded.
    let mut bottom_equal = empty_strut();
    bottom_equal[3] = 1080;
    bottom_equal[10] = 0;
    bottom_equal[11] = 1919;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[bottom_equal]),
        Rect::new(0, 0, 1920, 1080)
    );

    // Only the offending edge is dropped: the valid top edge of the same strut
    // still insets the work area.
    let mut mixed = empty_strut();
    mixed[0] = 1920;
    mixed[2] = 30;
    mixed[8] = 0;
    mixed[9] = 1919;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[mixed]),
        Rect::new(0, 30, 1920, 1050)
    );

    // A degenerate strut must not annul the other, valid struts of the screen.
    let mut valid_top = empty_strut();
    valid_top[2] = 30;
    valid_top[8] = 0;
    valid_top[9] = 1919;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[left_above, valid_top]),
        Rect::new(0, 30, 1920, 1050)
    );

    // A valid strut that covers the whole screen is not degenerate, so it is
    // still honored (and empties the work area).
    let mut left_full = empty_strut();
    left_full[0] = 1919;
    left_full[4] = 0;
    left_full[5] = 1079;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[left_full]),
        Rect::new(1919, 0, 1, 1080)
    );
}

#[test]
fn strut_cardinal_decoding_and_byte_length_validation() {
    let raw_values: [u32; 12] = [
        50,   // left
        60,   // right
        32,   // top
        48,   // bottom
        100,  // left_start_y
        900,  // left_end_y
        150,  // right_start_y
        950,  // right_end_y
        200,  // top_start_x
        1800, // top_end_x
        250,  // bottom_start_x
        1750, // bottom_end_x
    ];

    let bytes = cardinals(&raw_values);
    assert_eq!(bytes.len(), 48);

    let parsed = parse_strut_partial(&bytes);
    assert_eq!(parsed, Some(raw_values));

    // Reject incorrect byte lengths.
    assert_eq!(parse_strut_partial(&[]), None);
    assert_eq!(parse_strut_partial(&bytes[..47]), None);
    assert_eq!(parse_strut_partial(&cardinals(&raw_values[..11])), None);

    let mut oversized = bytes.clone();
    oversized.extend_from_slice(&[0; 4]);
    assert_eq!(parse_strut_partial(&oversized), None);
}

#[test]
fn legacy_strut_fallback_requires_absent_partial_and_valid_format() {
    let root = MonitorGeometry {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    let legacy = cardinals(&[10, 20, 30, 40]);
    let partial = cardinals(&[1, 2, 3, 4, 0, 1079, 0, 1079, 0, 1919, 0, 1919]);
    assert_eq!(
        tessera_backend_x11::xfwm4::ewmh::parse_dock_strut(None, Some((&legacy, 32)), root),
        Some([10, 20, 30, 40, 0, 1080, 0, 1080, 0, 1920, 0, 1920])
    );
    assert_eq!(
        tessera_backend_x11::xfwm4::ewmh::parse_dock_strut(
            Some((&partial, 32)),
            Some((&legacy, 32)),
            root
        ),
        Some([1, 2, 3, 4, 0, 1079, 0, 1079, 0, 1919, 0, 1919])
    );
    assert_eq!(
        tessera_backend_x11::xfwm4::ewmh::parse_dock_strut(
            Some((&[0; 16], 8)),
            Some((&legacy, 32)),
            root
        ),
        None
    );
    assert_eq!(
        tessera_backend_x11::xfwm4::ewmh::parse_dock_strut(None, Some((&legacy, 8)), root),
        None
    );
    assert_eq!(
        tessera_backend_x11::xfwm4::ewmh::parse_dock_strut(None, Some((&legacy[..15], 32)), root),
        None
    );
}

#[test]
fn primary_and_secondary_outputs_with_different_bounding_boxes() {
    // Primary: 1920x1080 at (0, 0)
    let primary = MonitorGeometry {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    // Secondary: 2560x1440 at (1920, 0)
    let secondary = MonitorGeometry {
        x: 1920,
        y: 0,
        width: 2560,
        height: 1440,
    };
    // Root bounding box enclosing both outputs
    let root = MonitorGeometry {
        x: 0,
        y: 0,
        width: 4480,
        height: 1440,
    };

    // 1. Top bar on primary only (32px high, x: 0..1919)
    let mut top_bar_primary = empty_strut();
    top_bar_primary[2] = 32;
    top_bar_primary[8] = 0;
    top_bar_primary[9] = 1919;

    assert_eq!(
        work_area_for_monitor(primary, root, &[top_bar_primary]),
        Rect::new(0, 32, 1920, 1048)
    );
    assert_eq!(
        work_area_for_monitor(secondary, root, &[top_bar_primary]),
        Rect::new(1920, 0, 2560, 1440)
    );

    // 2. Bottom dock on secondary only (48px high, x: 1920..4479)
    let mut bottom_dock_secondary = empty_strut();
    bottom_dock_secondary[3] = 48;
    bottom_dock_secondary[10] = 1920;
    bottom_dock_secondary[11] = 4479;

    assert_eq!(
        work_area_for_monitor(primary, root, &[bottom_dock_secondary]),
        Rect::new(0, 0, 1920, 1080)
    );
    assert_eq!(
        work_area_for_monitor(secondary, root, &[bottom_dock_secondary]),
        Rect::new(1920, 0, 2560, 1392)
    );

    // 3. Left dock on primary only (60px wide, y: 0..1079)
    let mut left_dock_primary = empty_strut();
    left_dock_primary[0] = 60;
    left_dock_primary[4] = 0;
    left_dock_primary[5] = 1079;

    assert_eq!(
        work_area_for_monitor(primary, root, &[left_dock_primary]),
        Rect::new(60, 0, 1860, 1080)
    );
    assert_eq!(
        work_area_for_monitor(secondary, root, &[left_dock_primary]),
        Rect::new(1920, 0, 2560, 1440)
    );

    // 4. Right dock on secondary only (70px wide, y: 0..1439)
    let mut right_dock_secondary = empty_strut();
    right_dock_secondary[1] = 70;
    right_dock_secondary[6] = 0;
    right_dock_secondary[7] = 1439;

    assert_eq!(
        work_area_for_monitor(primary, root, &[right_dock_secondary]),
        Rect::new(0, 0, 1920, 1080)
    );
    assert_eq!(
        work_area_for_monitor(secondary, root, &[right_dock_secondary]),
        Rect::new(1920, 0, 2490, 1440)
    );

    // 5. Global top bar spanning full root width (24px high, x: 0..4479)
    let mut global_top_bar = empty_strut();
    global_top_bar[2] = 24;
    global_top_bar[8] = 0;
    global_top_bar[9] = 4479;

    assert_eq!(
        work_area_for_monitor(primary, root, &[global_top_bar]),
        Rect::new(0, 24, 1920, 1056)
    );
    assert_eq!(
        work_area_for_monitor(secondary, root, &[global_top_bar]),
        Rect::new(1920, 24, 2560, 1416)
    );
}

#[test]
fn strut_cardinals_independent_and_combined_insets() {
    let monitor = MonitorGeometry {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    let root = monitor;

    // Left strut
    let mut left = empty_strut();
    left[0] = 50;
    left[4] = 0;
    left[5] = 1079;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[left]),
        Rect::new(50, 0, 1870, 1080)
    );

    // Right strut
    let mut right = empty_strut();
    right[1] = 60;
    right[6] = 0;
    right[7] = 1079;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[right]),
        Rect::new(0, 0, 1860, 1080)
    );

    // Top strut
    let mut top = empty_strut();
    top[2] = 30;
    top[8] = 0;
    top[9] = 1919;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[top]),
        Rect::new(0, 30, 1920, 1050)
    );

    // Bottom strut
    let mut bottom = empty_strut();
    bottom[3] = 40;
    bottom[10] = 0;
    bottom[11] = 1919;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[bottom]),
        Rect::new(0, 0, 1920, 1040)
    );

    // All four struts combined
    assert_eq!(
        work_area_for_monitor(monitor, root, &[left, right, top, bottom]),
        Rect::new(50, 30, 1810, 1010)
    );
}

#[test]
fn edge_coordinate_clamping_exact_boundaries() {
    let monitor = MonitorGeometry {
        x: 100,
        y: 200,
        width: 1000,
        height: 800,
    };
    let root = MonitorGeometry {
        x: 0,
        y: 0,
        width: 2000,
        height: 1200,
    };

    // Horizontal clamping for top strut (monitor x: 100..1099)
    // 1 pixel before monitor left: x=99
    let mut before_left = empty_strut();
    before_left[2] = 50;
    before_left[8] = 0;
    before_left[9] = 99;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[before_left]),
        Rect::new(100, 200, 1000, 800)
    );

    // 1 pixel at monitor left edge: x=100
    let mut at_left = empty_strut();
    at_left[2] = 50;
    at_left[8] = 100;
    at_left[9] = 100;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[at_left]),
        Rect::new(100, 200, 1000, 800)
    );
    // Note: root.y + top_height = 0 + 50 = 50. But monitor.y is 200.
    // monitor_top (200) < root.y (0) + 50 is false, so it does not inset top of monitor at y=200!
    // To test horizontal edge clamping on an inset, root.y + top_height must reach into monitor.y:
    let mut top_reaching = empty_strut();
    top_reaching[2] = 250; // root.y + 250 = 250 > monitor.y (200)

    // Range entirely before monitor: 0..99
    top_reaching[8] = 0;
    top_reaching[9] = 99;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[top_reaching]),
        Rect::new(100, 200, 1000, 800)
    );

    // Touching first pixel of monitor: [100, 101)
    top_reaching[8] = 100;
    top_reaching[9] = 101;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[top_reaching]),
        Rect::new(100, 250, 1000, 750)
    );

    // Touching last pixel of monitor: [1099, 1100)
    top_reaching[8] = 1099;
    top_reaching[9] = 1100;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[top_reaching]),
        Rect::new(100, 250, 1000, 750)
    );

    // Range entirely after monitor: 1100..1200
    top_reaching[8] = 1100;
    top_reaching[9] = 1200;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[top_reaching]),
        Rect::new(100, 200, 1000, 800)
    );

    // Vertical clamping for left strut (monitor y: 200..999)
    let mut left_reaching = empty_strut();
    left_reaching[0] = 150; // root.x + 150 = 150 > monitor.x (100)

    // Range entirely above monitor: 0..199
    left_reaching[4] = 0;
    left_reaching[5] = 199;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[left_reaching]),
        Rect::new(100, 200, 1000, 800)
    );

    // Touching first pixel line: [200, 201)
    left_reaching[4] = 200;
    left_reaching[5] = 201;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[left_reaching]),
        Rect::new(150, 200, 950, 800)
    );

    // Touching last pixel line: [999, 1000)
    left_reaching[4] = 999;
    left_reaching[5] = 1000;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[left_reaching]),
        Rect::new(150, 200, 950, 800)
    );

    // Range entirely below monitor: 1000..1100
    left_reaching[4] = 1000;
    left_reaching[5] = 1100;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[left_reaching]),
        Rect::new(100, 200, 1000, 800)
    );
}

#[test]
fn negative_root_coordinates_preserve_geometry_and_trimming() {
    // Secondary monitor to the left of Primary:
    // Secondary: (-1920, 0, 1920, 1080)
    // Primary:   (0, 0, 1920, 1080)
    // Root:      (-1920, 0, 3840, 1080)
    let secondary = MonitorGeometry {
        x: -1920,
        y: 0,
        width: 1920,
        height: 1080,
    };
    let primary = MonitorGeometry {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    let root = MonitorGeometry {
        x: -1920,
        y: 0,
        width: 3840,
        height: 1080,
    };

    // Left strut at root left edge (x = -1920), width 50
    let mut left_strut = empty_strut();
    left_strut[0] = 50;
    left_strut[4] = 0;
    left_strut[5] = 1079;

    assert_eq!(
        work_area_for_monitor(secondary, root, &[left_strut]),
        Rect::new(-1870, 0, 1870, 1080)
    );
    assert_eq!(
        work_area_for_monitor(primary, root, &[left_strut]),
        Rect::new(0, 0, 1920, 1080)
    );

    // Right strut at root right edge (x = 1920), width 60
    let mut right_strut = empty_strut();
    right_strut[1] = 60;
    right_strut[6] = 0;
    right_strut[7] = 1079;

    assert_eq!(
        work_area_for_monitor(primary, root, &[right_strut]),
        Rect::new(0, 0, 1860, 1080)
    );
    assert_eq!(
        work_area_for_monitor(secondary, root, &[right_strut]),
        Rect::new(-1920, 0, 1920, 1080)
    );

    // Both negative X and negative Y root coordinates
    // Secondary: (-1280, -1024, 1280, 1024)
    // Primary:   (0, 0, 1920, 1080)
    // Root:      (-1280, -1024, 3200, 2104)
    let secondary_neg = MonitorGeometry {
        x: -1280,
        y: -1024,
        width: 1280,
        height: 1024,
    };
    let primary_pos = MonitorGeometry {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    let root_neg = MonitorGeometry {
        x: -1280,
        y: -1024,
        width: 3200,
        height: 2104,
    };

    // Top panel at root origin top_start_x = 0, top_end_x = 1919 (over Primary)
    let mut top_over_primary = empty_strut();
    top_over_primary[2] = 1024 + 32; // Inset reaches into primary y (0 < -1024 + 1056 = 32)
    top_over_primary[8] = 0;
    top_over_primary[9] = 1919;

    assert_eq!(
        work_area_for_monitor(primary_pos, root_neg, &[top_over_primary]),
        Rect::new(0, 32, 1920, 1048)
    );
    assert_eq!(
        work_area_for_monitor(secondary_neg, root_neg, &[top_over_primary]),
        Rect::new(-1280, -1024, 1280, 1024)
    );

    // Bottom strut at root bottom edge (root y + height = -1024 + 2104 = 1080)
    let mut bottom_over_primary = empty_strut();
    bottom_over_primary[3] = 40;
    bottom_over_primary[10] = 0;
    bottom_over_primary[11] = 1919;

    assert_eq!(
        work_area_for_monitor(primary_pos, root_neg, &[bottom_over_primary]),
        Rect::new(0, 0, 1920, 1040)
    );
    assert_eq!(
        work_area_for_monitor(secondary_neg, root_neg, &[bottom_over_primary]),
        Rect::new(-1280, -1024, 1280, 1024)
    );
}

#[test]
fn bounds_trimming_edge_cases_and_exhaustion() {
    let monitor = MonitorGeometry {
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    let root = monitor;

    // Empty struts list returns original monitor frame
    assert_eq!(
        work_area_for_monitor(monitor, root, &[]),
        Rect::new(0, 0, 1920, 1080)
    );

    // Zero-dimension strut cardinals do not alter work area
    let zero_strut = empty_strut();
    assert_eq!(
        work_area_for_monitor(monitor, root, &[zero_strut]),
        Rect::new(0, 0, 1920, 1080)
    );

    // Strut as wide as the whole screen is degenerate and is discarded by
    // xfwm4-4.20.0 `clientValidateNetStrut` (`src/netwm.c:993-1028`), so the
    // work area keeps the full monitor instead of collapsing to None.
    let mut full_width = empty_strut();
    full_width[0] = 1920;
    full_width[4] = 0;
    full_width[5] = 1079;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[full_width]),
        Rect::new(0, 0, 1920, 1080)
    );

    // Strut taller than the whole screen is degenerate and is discarded too.
    let mut excess_height = empty_strut();
    excess_height[2] = 2000;
    excess_height[8] = 0;
    excess_height[9] = 1919;
    assert_eq!(
        work_area_for_monitor(monitor, root, &[excess_height]),
        Rect::new(0, 0, 1920, 1080)
    );

    // Strut that does not reach an interior monitor in a multi-monitor layout
    let root_wide = MonitorGeometry {
        x: 0,
        y: 0,
        width: 3000,
        height: 1000,
    };
    let interior_monitor = MonitorGeometry {
        x: 1000,
        y: 0,
        width: 1000,
        height: 1000,
    };
    let mut left_dock = empty_strut();
    left_dock[0] = 500;
    left_dock[4] = 0;
    left_dock[5] = 999;
    // 500px left dock only reaches x=0..499, interior monitor is at x=1000..1999
    assert_eq!(
        work_area_for_monitor(interior_monitor, root_wide, &[left_dock]),
        Rect::new(1000, 0, 1000, 1000)
    );

    let mut right_dock = empty_strut();
    right_dock[1] = 500;
    right_dock[6] = 0;
    right_dock[7] = 999;
    // 500px right dock reaches x=2500..2999, interior monitor is at x=1000..1999
    assert_eq!(
        work_area_for_monitor(interior_monitor, root_wide, &[right_dock]),
        Rect::new(1000, 0, 1000, 1000)
    );
}

const fn geometry(x: i32, y: i32, width: u32, height: u32) -> MonitorGeometry {
    MonitorGeometry {
        x,
        y,
        width,
        height,
    }
}

fn top_strut(height: u32, start_x: u32, end_x: u32) -> [u32; 12] {
    let mut strut = [0; 12];
    strut[2] = height;
    strut[8] = start_x;
    strut[9] = end_x;
    strut
}

fn left_strut(width: u32, start_y: u32, end_y: u32) -> [u32; 12] {
    let mut strut = [0; 12];
    strut[0] = width;
    strut[4] = start_y;
    strut[5] = end_y;
    strut
}

#[test]
fn a_dock_frame_becomes_the_owner_and_its_root_relative_strut_becomes_a_band() {
    let root = geometry(0, 0, 4480, 1440);
    let docks = [
        DockStrut {
            strut: top_strut(32, 0, 4479),
            frame: Some(geometry(0, 0, 1920, 32)),
        },
        // Root-relative: a left panel on the right monitor reaches 1920 + 60.
        DockStrut {
            strut: left_strut(1980, 0, 1439),
            frame: Some(geometry(1920, 0, 60, 1440)),
        },
        DockStrut {
            strut: top_strut(40, 1920, 4479),
            frame: None,
        },
    ];

    let reservations = dock_reservations(&docks, root);

    assert_eq!(reservations.len(), 3);
    assert_eq!(reservations[0].owner, Rect::new(0, 0, 1920, 32));
    assert_eq!(
        reservations[0].top,
        EdgeBand {
            depth: 32,
            start: 0,
            end: 4479
        }
    );
    assert_eq!(reservations[1].owner, Rect::new(1920, 0, 60, 1440));
    assert_eq!(
        reservations[1].left,
        EdgeBand {
            depth: 1980,
            start: 0,
            end: 1439
        }
    );
    assert_eq!(reservations[2].owner, None, "no frame: range-only");
}

#[test]
fn a_dock_with_an_empty_frame_is_dropped() {
    let root = geometry(0, 0, 4480, 1440);
    let docks = [
        DockStrut {
            strut: top_strut(32, 0, 4479),
            frame: Some(geometry(0, 0, 0, 32)),
        },
        DockStrut {
            strut: top_strut(24, 0, 4479),
            frame: Some(geometry(0, 0, 1920, 24)),
        },
    ];

    let reservations = dock_reservations(&docks, root);

    assert_eq!(reservations.len(), 1);
    assert_eq!(reservations[0].top.depth, 24);
}
