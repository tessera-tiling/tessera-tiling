// SPDX-License-Identifier: GPL-3.0-or-later
use super::layout_fixtures::tiles;
use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{LayoutId, LayoutOptions, compute_layout};

fn work_area() -> Rect {
    Rect::new(0, 0, 901, 701).expect("work area must be non-empty")
}

fn assert_area_conserved(layout: LayoutId, window_count: u64) {
    let work_area = work_area();
    let options = LayoutOptions {
        margins: Insets::default(),
        ..LayoutOptions::default()
    };
    let placements = compute_layout(layout, work_area, &tiles(window_count), &options)
        .expect("layout should succeed");

    assert_eq!(placements.len(), window_count as usize);
    assert_eq!(
        placements
            .iter()
            .map(|placement| u64::from(placement.frame.width())
                * u64::from(placement.frame.height()))
            .sum::<u64>(),
        u64::from(work_area.width()) * u64::from(work_area.height()),
        "{layout:?} must conserve work-area pixels"
    );
}

fn assert_full_frames_cover_work_area(window_count: u64) {
    let work_area = work_area();
    let options = LayoutOptions {
        margins: Insets::default(),
        ..LayoutOptions::default()
    };
    let placements = compute_layout(
        LayoutId::Maximized,
        work_area,
        &tiles(window_count),
        &options,
    )
    .expect("layout should succeed");

    assert_eq!(placements.len(), window_count as usize);
    for placement in placements {
        assert_eq!(placement.frame, work_area);
    }
}

#[test]
fn full_layout_places_every_window_over_the_work_area() {
    assert_full_frames_cover_work_area(3);
}

#[test]
fn tall_layout_conserves_work_area_pixels() {
    assert_area_conserved(LayoutId::Tall, 5);
}

#[test]
fn wide_layout_conserves_work_area_pixels() {
    assert_area_conserved(LayoutId::Wide, 5);
}

#[test]
fn grid_layout_conserves_work_area_pixels_with_integer_rounding() {
    assert_area_conserved(LayoutId::Grid, 5);
}
