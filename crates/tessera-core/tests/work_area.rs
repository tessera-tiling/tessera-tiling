// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::geometry::{EdgeBand, EdgeReservation, Rect, work_area, work_area_or_frame};

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect::new(x, y, width, height).expect("valid test rect")
}

fn empty_reservation() -> EdgeReservation {
    EdgeReservation::default()
}

#[test]
fn empty_reservations_leave_monitor_unchanged() {
    let monitor = rect(0, 0, 1920, 1080);
    assert_eq!(work_area(monitor, monitor, &[]), Some(monitor));
    assert_eq!(
        work_area(monitor, monitor, &[empty_reservation()]),
        Some(monitor)
    );
}

#[test]
fn single_edge_reservations_inset_each_side() {
    let monitor = rect(0, 0, 1920, 1080);
    let band_x = EdgeBand {
        depth: 32,
        start: 0,
        end: 1920,
    };
    let band_y = EdgeBand {
        depth: 48,
        start: 0,
        end: 1080,
    };

    assert_eq!(
        work_area(
            monitor,
            monitor,
            &[EdgeReservation {
                top: band_x,
                ..empty_reservation()
            }]
        ),
        Some(rect(0, 32, 1920, 1048))
    );
    assert_eq!(
        work_area(
            monitor,
            monitor,
            &[EdgeReservation {
                bottom: band_x,
                ..empty_reservation()
            }]
        ),
        Some(rect(0, 0, 1920, 1048))
    );
    assert_eq!(
        work_area(
            monitor,
            monitor,
            &[EdgeReservation {
                left: band_y,
                ..empty_reservation()
            }]
        ),
        Some(rect(48, 0, 1872, 1080))
    );
    assert_eq!(
        work_area(
            monitor,
            monitor,
            &[EdgeReservation {
                right: band_y,
                ..empty_reservation()
            }]
        ),
        Some(rect(0, 0, 1872, 1080))
    );
}

#[test]
fn all_four_edges_combine_on_single_monitor() {
    let monitor = rect(0, 0, 1920, 1080);
    let reservation = EdgeReservation {
        left: EdgeBand {
            depth: 40,
            start: 0,
            end: 1080,
        },
        right: EdgeBand {
            depth: 20,
            start: 0,
            end: 1080,
        },
        top: EdgeBand {
            depth: 30,
            start: 0,
            end: 1920,
        },
        bottom: EdgeBand {
            depth: 50,
            start: 0,
            end: 1920,
        },
        owner: None,
    };
    assert_eq!(
        work_area(monitor, monitor, &[reservation]),
        Some(rect(40, 30, 1860, 1000))
    );
}

#[test]
fn exclusive_end_and_empty_range_do_not_overlap_monitor() {
    let monitor = rect(100, 0, 100, 100);
    let root = rect(0, 0, 300, 100);

    let before_monitor = EdgeReservation {
        top: EdgeBand {
            depth: 20,
            start: 0,
            end: 100,
        },
        ..empty_reservation()
    };
    assert_eq!(work_area(monitor, root, &[before_monitor]), Some(monitor));

    let empty_band = EdgeReservation {
        top: EdgeBand {
            depth: 20,
            start: 150,
            end: 150,
        },
        ..empty_reservation()
    };
    assert_eq!(work_area(monitor, root, &[empty_band]), Some(monitor));

    let overlapping = EdgeReservation {
        top: EdgeBand {
            depth: 20,
            start: 0,
            end: 101,
        },
        ..empty_reservation()
    };
    assert_eq!(
        work_area(monitor, root, &[overlapping]),
        Some(rect(100, 20, 100, 80))
    );
}

#[test]
fn owner_disjoint_from_monitor_is_ignored() {
    let left_monitor = rect(0, 0, 1920, 1080);
    let right_monitor = rect(1920, 0, 1920, 1080);
    let root = rect(0, 0, 3840, 1080);

    let left_dock = EdgeReservation {
        top: EdgeBand {
            depth: 40,
            start: 0,
            end: 3840,
        },
        owner: Some(left_monitor),
        ..empty_reservation()
    };

    assert_eq!(
        work_area(left_monitor, root, &[left_dock]),
        Some(rect(0, 40, 1920, 1040))
    );
    assert_eq!(
        work_area(right_monitor, root, &[left_dock]),
        Some(right_monitor)
    );
}

#[test]
fn full_consumption_returns_none_and_work_area_or_frame_falls_back_to_monitor() {
    let monitor = rect(0, 0, 800, 600);
    let consuming = EdgeReservation {
        top: EdgeBand {
            depth: 600,
            start: 0,
            end: 800,
        },
        ..empty_reservation()
    };

    assert_eq!(work_area(monitor, monitor, &[consuming]), None);
    assert_eq!(work_area_or_frame(monitor, monitor, &[consuming]), monitor);
}

#[test]
fn a_band_as_deep_as_the_root_is_dropped_and_the_other_edges_stay() {
    let root = rect(0, 0, 1920, 1080);
    let band = |depth| EdgeBand {
        depth,
        start: 0,
        end: 1920,
    };
    let reservation = EdgeReservation {
        left: band(1920),
        right: band(1919),
        top: band(5000),
        bottom: band(40),
        ..empty_reservation()
    }
    .within(root);
    assert_eq!(reservation.left.depth, 0);
    assert_eq!(reservation.right.depth, 1919);
    assert_eq!(reservation.top.depth, 0);
    assert_eq!(reservation.bottom.depth, 40);
}
