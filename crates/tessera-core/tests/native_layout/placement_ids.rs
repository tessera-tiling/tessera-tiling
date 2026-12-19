// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::HashSet;

use tessera_core::layout::{LayoutId, LayoutOptions, WindowId, WindowTile, compute_layout};

use super::layout_fixtures::tiles_of;
use crate::native_layout::rects::rect;

fn tiling_layouts() -> impl Iterator<Item = LayoutId> {
    LayoutId::ALL
        .into_iter()
        .filter(|layout| *layout != LayoutId::Floating)
}

#[test]
fn placements_contain_every_window_id_from_input_slice() {
    let ids = [101, 202, 303, 404, 505];
    let input = tiles_of(&ids);
    let area = rect(0, 0, 1920, 1080);
    let options = LayoutOptions::default();

    for layout in tiling_layouts() {
        let placements = compute_layout(layout, area, &input, &options)
            .unwrap_or_else(|error| panic!("{layout:?} failed: {error}"));

        let placement_ids: HashSet<_> = placements.iter().map(|p| p.window).collect();
        for &id in &ids {
            let window_id = WindowId::new(id);
            assert!(
                placement_ids.contains(&window_id),
                "layout {layout:?} missing input window ID {id}"
            );
        }
    }
}

#[test]
fn placements_contain_no_foreign_or_invented_window_ids() {
    let ids = [7, 42, 99];
    let input = tiles_of(&ids);
    let area = rect(0, 0, 1280, 800);
    let options = LayoutOptions::default();
    let valid_ids: HashSet<_> = ids.iter().copied().map(WindowId::new).collect();

    for layout in tiling_layouts() {
        let placements = compute_layout(layout, area, &input, &options)
            .unwrap_or_else(|error| panic!("{layout:?} failed: {error}"));

        for placement in &placements {
            assert!(
                valid_ids.contains(&placement.window),
                "layout {layout:?} produced foreign or invented ID {:?}",
                placement.window
            );
        }

        let foreign_ids = [
            WindowId::new(0),
            WindowId::new(8),
            WindowId::new(100),
            WindowId::new(9999),
        ];
        for foreign_id in foreign_ids {
            assert!(
                !placements.iter().any(|p| p.window == foreign_id),
                "layout {layout:?} contains unrequested foreign ID {foreign_id:?}"
            );
        }
    }
}

#[test]
fn output_placement_count_matches_input_slice_length() {
    let area = rect(100, 50, 1600, 900);
    let options = LayoutOptions::default();

    for count in [0, 1, 2, 3, 5, 8, 13] {
        let ids: Vec<u64> = (1..=(count as u64)).collect();
        let input = tiles_of(&ids);

        for layout in tiling_layouts() {
            let placements = compute_layout(layout, area, &input, &options)
                .unwrap_or_else(|error| panic!("{layout:?} failed for count {count}: {error}"));

            assert_eq!(
                placements.len(),
                input.len(),
                "layout {layout:?} output count did not match input count {count}"
            );
        }
    }
}

#[test]
fn placement_lookup_by_window_id_returns_corresponding_slot_geometry() {
    let ids = [55, 66, 77];
    let input = tiles_of(&ids);
    let area = rect(0, 0, 900, 600);
    let options = LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 1.0 / 3.0,
        ..LayoutOptions::default()
    };

    let placements = compute_layout(LayoutId::ThreeColumnLeft, area, &input, &options)
        .expect("three-column layout should succeed");

    let expected_slots = [
        (55, rect(0, 0, 300, 600)),
        (66, rect(300, 0, 300, 600)),
        (77, rect(600, 0, 300, 600)),
    ];

    for (id, expected_frame) in expected_slots {
        let found = placements.iter().find(|p| p.window == WindowId::new(id));
        assert!(
            found.is_some(),
            "placement lookup failed for window ID {id}"
        );
        assert_eq!(
            found.unwrap().frame,
            expected_frame,
            "geometry mismatch for window ID {id}"
        );
    }

    assert!(
        placements
            .iter()
            .find(|p| p.window == WindowId::new(999))
            .is_none(),
        "lookup for non-existent ID 999 must return None"
    );
}

#[test]
fn placement_lookup_with_non_sequential_ids_preserves_slot_association() {
    let ids = [8888, 12, 50000, 3];
    let input = tiles_of(&ids);
    let area = rect(10, 20, 1000, 800);
    let options = LayoutOptions {
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        ..LayoutOptions::default()
    };

    let placements =
        compute_layout(LayoutId::Tall, area, &input, &options).expect("tall layout should succeed");

    assert_eq!(placements.len(), 4);
    for (idx, &id) in ids.iter().enumerate() {
        let placement = placements
            .iter()
            .find(|p| p.window == WindowId::new(id))
            .unwrap_or_else(|| panic!("missing placement for ID {id}"));

        assert_eq!(
            placement.window, placements[idx].window,
            "ID {id} did not map to slot {idx}"
        );
    }
}

#[test]
fn empty_input_slice_produces_empty_placements_and_lookup_misses() {
    let input: [WindowTile; 0] = [];
    let area = rect(0, 0, 1024, 768);
    let options = LayoutOptions::default();

    for layout in LayoutId::ALL {
        let placements = compute_layout(layout, area, &input, &options)
            .unwrap_or_else(|error| panic!("{layout:?} failed on empty slice: {error}"));

        assert!(
            placements.is_empty(),
            "layout {layout:?} must yield empty placements on empty input"
        );
        assert!(
            placements
                .iter()
                .find(|p| p.window == WindowId::new(1))
                .is_none(),
            "lookup in empty placement list must return None"
        );
    }
}

#[test]
fn floating_layout_produces_empty_placements_and_no_slot_lookup() {
    let ids = [1, 2, 3];
    let input = tiles_of(&ids);
    let area = rect(0, 0, 1024, 768);
    let options = LayoutOptions::default();

    let placements = compute_layout(LayoutId::Floating, area, &input, &options)
        .expect("floating layout must succeed");

    assert!(
        placements.is_empty(),
        "floating layout delegates frames to backend and must return empty placements"
    );
    assert!(
        placements
            .iter()
            .find(|p| p.window == WindowId::new(1))
            .is_none(),
        "lookup in floating layout must find no slots"
    );
}
