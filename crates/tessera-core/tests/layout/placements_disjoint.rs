// SPDX-License-Identifier: GPL-3.0-or-later
//! Every layout keeps each frame inside the work area and, except where panes are shared
//! on purpose, the frames pairwise disjoint.

use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{LayoutError, LayoutId, LayoutOptions, compute_layout};

use crate::layout::geometry::tiles;
use crate::layout::seams::ContainsRect;

/// Every layout, window count, area and margin set keeps each frame inside the
/// area and the frames pairwise disjoint, except in layouts that share a pane
/// on purpose.
#[test]
fn every_layout_places_disjoint_contained_frames() {
    let areas = [
        Rect::new(0, 0, 1920, 1080).unwrap(),
        Rect::new(0, 0, 1080, 1920).unwrap(),
        Rect::new(-1920, -1080, 1920, 1080).unwrap(),
        Rect::new(-1080, -1920, 1080, 1920).unwrap(),
    ];
    let margin_sets = [
        Insets::default(),
        Insets {
            top: 8,
            right: 12,
            bottom: 8,
            left: 12,
        },
    ];
    for layout in LayoutId::ALL {
        for area in areas {
            for margins in margin_sets {
                let opts = LayoutOptions {
                    margins,
                    ..LayoutOptions::default()
                };
                for count in (1..=6).chain([50, 60]) {
                    let placements = match compute_layout(layout, area, &tiles(count), &opts) {
                        Ok(placements) => placements,
                        // BSP halves the area per window; a crowded scene is refused, never mis-placed.
                        Err(LayoutError::DegenerateGeometry)
                            if layout == LayoutId::Bsp && count > 6 =>
                        {
                            continue;
                        }
                        Err(e) => panic!("{layout:?} x{count} in {area:?} failed: {e:?}"),
                    };
                    if layout != LayoutId::Floating {
                        assert_eq!(placements.len(), count as usize, "{layout:?} x{count}");
                    }
                    // Two-pane layouts stack the overflow in the second pane.
                    let shares = match layout {
                        LayoutId::Maximized => true,
                        LayoutId::TwoPane | LayoutId::TwoPaneRight => count > 2,
                        _ => false,
                    };
                    for (i, p) in placements.iter().enumerate() {
                        assert!(
                            area.contains_rect(p.frame),
                            "{layout:?} x{count}: {:?} outside {area:?}",
                            p.frame
                        );
                        if !shares {
                            for q in &placements[i + 1..] {
                                assert!(
                                    p.frame.intersection(q.frame).is_none(),
                                    "{layout:?} x{count}: {:?} overlaps {:?}",
                                    p.frame,
                                    q.frame
                                );
                            }
                        }
                    }
                }
            }
        }
    }
}
