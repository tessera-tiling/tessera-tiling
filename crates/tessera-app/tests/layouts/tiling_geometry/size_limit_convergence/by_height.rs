// SPDX-License-Identifier: GPL-3.0-or-later
//! Minimum heights that do not fit a monitor are handled as minimum widths are: the most
//! constrained window leaves, the rest is arranged, and nothing fails in silence.

use super::readmission::{desk, edit, tiled_on};
use super::*;

const ROWS: &str = "\
per-workspace-layouts: false
layouts: [wide, column]
independent-layouts-per-output: true
tessera-output-layouts: { A: wide, B: column }
";

/// A has one window over two, B two columns; every window only declares a minimum height.
fn rows(extra: &str) -> Fixture {
    let mut inventory = desk();
    inventory.windows.truncate(5);
    let mut fx = fixture_with(&format!("{ROWS}{extra}"), Some(inventory));
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(Input::Start).unwrap();
    settle(&mut fx);
    fx.take_feedback();
    fx
}

fn declare_heights(fx: &Fixture, heights: &[(u64, u32)]) {
    let mut known = fx.shared.metadata.lock().unwrap();
    for (id, height) in heights {
        known.insert(
            WindowId::new(*id),
            WindowMetadata {
                title: format!("W{id}"),
                minimum_size: Some(MinimumClientSize {
                    width: 0,
                    height: *height,
                }),
                ..WindowMetadata::default()
            },
        );
    }
}

fn tiled_ids(fx: &Fixture, monitor: &str) -> Vec<u64> {
    (1..=6)
        .filter(|id| tiled_on(fx, *id) == Some(monitor))
        .collect()
}

fn assert_derived_wide_fit(fx: &Fixture, output_name: &str, floors: &[(u64, u32)]) {
    let output = output_id(&fx.session, output_name);
    let state = fx.session.state();
    let area = state.output_work_area(output).unwrap();
    let placements = state.placements_for_output(output).unwrap();
    assert_eq!(placements.len(), floors.len());
    for (placement, (window, floor)) in placements.iter().zip(floors) {
        assert_eq!(placement.window, WindowId::new(*window));
        assert!(placement.frame.height() >= *floor, "{placement:?}");
        assert_eq!(area.intersection(placement.frame), Some(placement.frame));
    }
    for (index, first) in placements.iter().enumerate() {
        for second in &placements[index + 1..] {
            assert!(first.frame.intersection(second.frame).is_none());
        }
    }
    assert_eq!(placements[0].frame.y(), placements[1].frame.y());
    assert!(
        placements[2].frame.y() >= placements[0].frame.y() + placements[0].frame.height() as i32
    );
    assert_eq!(state.effective(Some(output)).options.main_pane_count, 1);
}

#[test]
fn a_height_floor_that_fits_in_derived_wide_columns_keeps_all_windows_tiled() {
    let mut fx = rows("overflow-policy: float\n");
    declare_heights(&fx, &[(1, 450), (2, 500), (3, 100)]);
    settle(&mut fx);

    assert_eq!(tiled_ids(&fx, "A"), [1, 2, 3]);
    assert_derived_wide_fit(&fx, "A", &[(1, 450), (2, 500), (3, 100)]);
    assert!(fx.take_feedback().is_empty());
}

#[test]
fn a_shorter_monitor_uses_derived_wide_columns_before_floating() {
    let mut fx = rows("overflow-policy: float\n");
    declare_heights(&fx, &[(1, 300), (2, 350), (3, 100)]);
    settle(&mut fx);
    assert_eq!(
        tiled_ids(&fx, "A"),
        [1, 2, 3],
        "the configured layout initially fits"
    );
    fx.take_feedback();

    let low = rect(0, 0, AREA, 500);
    edit(&fx, |inventory| inventory.outputs[0].frame = Some(low));
    fx.shared.work_areas.lock().unwrap().insert(SCREEN_A, low);
    settle(&mut fx);

    assert_eq!(tiled_ids(&fx, "A"), [1, 2, 3]);
    assert_derived_wide_fit(&fx, "A", &[(1, 300), (2, 350), (3, 100)]);
    assert!(fx.take_feedback().is_empty());
}

#[test]
fn a_derived_wide_layout_keeps_windows_on_the_monitor_that_can_fit_them() {
    let mut fx = rows("");
    declare_heights(&fx, &[(1, 450), (2, 500), (3, 100)]);
    settle(&mut fx);

    assert_eq!(tiled_ids(&fx, "A"), [1, 2, 3]);
    assert_eq!(tiled_ids(&fx, "B"), [4, 5]);
    assert_derived_wide_fit(&fx, "A", &[(1, 450), (2, 500), (3, 100)]);
}

#[test]
fn a_minimum_size_of_the_preferences_that_does_not_fit_is_named() {
    let mut fx = rows("window-minimum-height: 390\n");
    let before = frames(&fx);
    let low = rect(0, 0, AREA, 700);
    edit(&fx, |inventory| inventory.outputs[0].frame = Some(low));
    fx.shared.work_areas.lock().unwrap().insert(SCREEN_A, low);
    settle(&mut fx);

    assert_eq!(frames(&fx), before, "every window keeps its frame");
    assert_eq!(tiled_ids(&fx, "A"), [1, 2, 3]);
    assert_eq!(
        fx.take_feedback(),
        ["The minimum window size in the preferences does not fit monitor A"]
    );
}
