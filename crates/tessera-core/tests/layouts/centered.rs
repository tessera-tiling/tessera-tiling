// SPDX-License-Identifier: GPL-3.0-or-later
//! The `centered` layout: a lone window centered within a share of the width,
//! and the `middle-wide` geometry for two or more windows.

use tessera_core::geometry::Rect;
use tessera_core::layout::{
    LayoutId, LayoutRequest, Placement, WidthLimits, WindowTile, compute_layout_with_floors,
};

use super::common::*;
use crate::layouts::geometry::tiles;
use crate::layouts::rects::rect;

fn frames(placements: Vec<Placement>) -> Vec<Rect> {
    placements.into_iter().map(|p| p.frame).collect()
}

fn centered(
    area: Rect,
    windows: &[WindowTile],
    width_limits: WidthLimits,
    floors: &[u32],
) -> Vec<Rect> {
    let opts = options(1, 0.5);
    frames(
        compute_layout_with_floors(
            LayoutRequest {
                width_limits,
                ..LayoutRequest::new(LayoutId::Centered, area, windows, &opts)
            },
            floors,
            &[],
        )
        .expect("centered places the windows"),
    )
}

#[test]
fn centered_is_a_paned_layout_keyed_centered() {
    assert_eq!(LayoutId::from_key("centered"), Some(LayoutId::Centered));
    assert!(LayoutId::Centered.is_paned());
}

#[test]
fn centered_puts_a_lone_window_at_sixty_percent_of_an_ultrawide_area() {
    assert_eq!(WidthLimits::default().centered_max_percent, 60);
    assert_eq!(
        centered(
            rect(0, 0, 3440, 1440),
            &tiles(1),
            WidthLimits::default(),
            &[]
        ),
        vec![rect(688, 0, 2064, 1440)]
    );
}

#[test]
fn centered_follows_the_configured_share_of_the_width() {
    let limits = |centered_max_percent| WidthLimits {
        centered_max_percent,
        ..WidthLimits::default()
    };
    assert_eq!(
        centered(rect(100, 20, 2000, 1000), &tiles(1), limits(30), &[]),
        vec![rect(800, 20, 600, 1000)]
    );
    assert_eq!(
        centered(rect(100, 20, 2000, 1000), &tiles(1), limits(100), &[]),
        vec![rect(100, 20, 2000, 1000)]
    );
}

#[test]
fn centered_lets_the_width_floor_of_a_lone_window_win_over_the_maximum() {
    assert_eq!(
        centered(
            rect(0, 0, 3440, 1440),
            &tiles(1),
            WidthLimits::default(),
            &[2500]
        ),
        vec![rect(470, 0, 2500, 1440)]
    );
}

#[test]
fn centered_with_two_or_more_windows_equals_middle_wide() {
    let area = rect(0, 0, 3440, 1440);
    let opts = options(1, 0.5);
    for count in 2..=5 {
        let windows = tiles(count);
        for floors in [vec![], vec![0, 900]] {
            let with = |layout| {
                compute_layout_with_floors(
                    LayoutRequest::new(layout, area, &windows, &opts),
                    &floors,
                    &[],
                )
            };
            assert_eq!(
                with(LayoutId::Centered),
                with(LayoutId::MiddleWide),
                "{count} windows, floors {floors:?}"
            );
        }
    }
}
