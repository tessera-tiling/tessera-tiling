// SPDX-License-Identifier: GPL-3.0-or-later
//! The single layout metadata table: key per `LayoutId`.

use std::collections::HashSet;

use tessera_core::geometry::Rect;
use tessera_core::layout::{
    LAYOUT_META, LayoutId, LayoutOptions, WindowId, WindowTile, compute_layout,
};

#[test]
fn table_has_one_row_per_layout_in_all_order() {
    assert_eq!(LAYOUT_META.len(), LayoutId::ALL.len());

    for (row, id) in LAYOUT_META.iter().zip(LayoutId::ALL) {
        assert_eq!(row.id, id, "LAYOUT_META must follow LayoutId::ALL order");
        assert_eq!(id.meta(), row);
    }
}

#[test]
fn keys_are_unique_and_non_empty() {
    let keys: HashSet<_> = LAYOUT_META.iter().map(|row| row.key).collect();

    assert_eq!(keys.len(), LAYOUT_META.len());
    assert!(keys.iter().all(|key| !key.is_empty()));
}

#[test]
fn keys_match_layout_type_keys() {
    let expected = [
        (LayoutId::Tall, "tall"),
        (LayoutId::TallRight, "tall-right"),
        (LayoutId::Wide, "wide"),
        (LayoutId::TwoPane, "two-pane"),
        (LayoutId::TwoPaneRight, "two-pane-right"),
        (LayoutId::ThreeColumnLeft, "3column-left"),
        (LayoutId::MiddleWide, "middle-wide"),
        (LayoutId::ThreeColumnRight, "3column-right"),
        (LayoutId::FourColumnLeft, "4column-left"),
        (LayoutId::FourColumnRight, "4column-right"),
        (LayoutId::Maximized, "maximized"),
        (LayoutId::Column, "column"),
        (LayoutId::Row, "row"),
        (LayoutId::Floating, "floating"),
        (LayoutId::WidescreenTall, "widescreen-tall"),
        (LayoutId::WidescreenTallRight, "widescreen-tall-right"),
        (LayoutId::Bsp, "bsp"),
        (LayoutId::Grid, "grid"),
    ];

    for (id, key) in expected {
        assert_eq!(id.key(), key);
        assert_eq!(LayoutId::from_key(key), Some(id));
    }
    assert_eq!(LayoutId::from_key("nonexistent"), None);
}

#[test]
fn layout_from_key_rejects_unknown_keys() {
    for name in [
        "not-a-layout",
        "not-a-real-layout",
        "custom-split-xyz",
        "unknown_layout",
        "",
        "invalid",
    ] {
        assert_eq!(LayoutId::from_key(name), None, "key {name:?}");
    }
}

#[test]
fn paned_is_pinned_for_every_layout() {
    use LayoutId::*;
    let non_paned = [Floating, Maximized, Bsp, Grid, AdaptiveColumns];

    for row in &LAYOUT_META {
        let expected = !non_paned.contains(&row.id);
        assert_eq!(row.paned, expected, "paned of {:?}", row.id);
        assert_eq!(row.id.is_paned(), expected, "is_paned of {:?}", row.id);
    }
    assert_eq!(
        LAYOUT_META.iter().filter(|row| row.paned).count(),
        15,
        "15 paned layouts"
    );
}

/// The main pane facts of a layout are what its geometry does with the options.
#[test]
fn the_main_pane_facts_match_the_geometry() {
    let area = Rect::new(0, 0, 2560, 1400).unwrap();
    let windows: Vec<_> = (1..=4)
        .map(|id| WindowTile {
            window: WindowId::new(id),
        })
        .collect();
    let base = LayoutOptions::default();
    for layout in LayoutId::ALL {
        let frames = |options| compute_layout(layout, area, &windows, &options);
        let ratio = LayoutOptions {
            main_pane_ratio: 0.33,
            ..base
        };
        let count = LayoutOptions {
            main_pane_count: 2,
            ..base
        };
        assert_eq!(
            layout.uses_main_pane_ratio(),
            frames(ratio) != frames(base),
            "{layout:?}: the ratio"
        );
        assert_eq!(
            layout.is_paned(),
            frames(count) != frames(base),
            "{layout:?}: the count"
        );
    }
}
