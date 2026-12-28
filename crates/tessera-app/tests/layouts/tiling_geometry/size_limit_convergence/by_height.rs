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

fn assert_wide_fit(fx: &Fixture, output_name: &str, floors: &[(u64, u32)]) {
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
    assert_eq!(
        state.effective(Some(output)).layout(),
        tessera_core::layout::LayoutId::Wide
    );
    assert!(
        placements[1].frame.y() >= placements[0].frame.y() + placements[0].frame.height() as i32
    );
    assert_eq!(state.effective(Some(output)).options.main_pane_count, 1);
}

#[test]
fn a_height_conflict_floats_a_window_without_expanding_the_main_group() {
    let mut fx = rows("overflow-policy: float\n");
    declare_heights(&fx, &[(1, 450), (2, 500), (3, 100)]);
    settle(&mut fx);

    assert_eq!(tiled_ids(&fx, "A"), [1, 3]);
    assert_wide_fit(&fx, "A", &[(1, 450), (3, 100)]);
    assert!(floats(&fx, 2));
}

#[test]
fn a_shorter_monitor_uses_overflow_in_the_selected_layout() {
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

    assert_eq!(tiled_ids(&fx, "A"), [1, 3]);
    assert_wide_fit(&fx, "A", &[(1, 300), (3, 100)]);
    assert!(floats(&fx, 2));
}

#[test]
fn a_height_conflict_moves_an_eligible_window_to_a_monitor_with_room() {
    let mut fx = rows("");
    declare_heights(&fx, &[(1, 450), (2, 500), (3, 100)]);
    settle(&mut fx);

    assert_eq!(tiled_ids(&fx, "A"), [1, 3]);
    assert_eq!(tiled_ids(&fx, "B"), [2, 4, 5]);
    assert_wide_fit(&fx, "A", &[(1, 450), (3, 100)]);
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
