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

#[test]
fn the_window_with_the_largest_minimum_height_floats_and_the_others_are_arranged() {
    let mut fx = rows("overflow-policy: float\n");
    declare_heights(&fx, &[(1, 450), (2, 500), (3, 100)]);
    settle(&mut fx);

    assert!(floats(&fx, 2));
    assert_eq!(tiled_ids(&fx, "A"), [1, 3]);
    let frames = frames(&fx);
    assert!(frames[0].height() >= 450, "{frames:?}");
    assert_eq!(
        (frames[2].width(), frames[0].height() + frames[2].height()),
        (AREA, 800),
        "the other two share the monitor"
    );
    assert_eq!(
        fx.take_feedback(),
        ["Window W2 cannot fit its size limits and now floats"]
    );
}

#[test]
fn the_window_moves_to_a_monitor_that_holds_its_height() {
    let mut fx = rows("");
    declare_heights(&fx, &[(1, 450), (2, 500), (3, 100)]);
    settle(&mut fx);

    assert_eq!(tiled_ids(&fx, "A"), [1, 3]);
    assert_eq!(tiled_ids(&fx, "B"), [2, 4, 5]);
}

#[test]
fn a_monitor_that_became_too_low_is_arranged_with_the_windows_that_fit() {
    let mut fx = rows("overflow-policy: float\n");
    declare_heights(&fx, &[(1, 300), (2, 350), (3, 100)]);
    settle(&mut fx);
    assert_eq!(tiled_ids(&fx, "A"), [1, 2, 3], "the heights fit at first");
    fx.take_feedback();

    let low = rect(0, 0, AREA, 500);
    edit(&fx, |inventory| inventory.outputs[0].frame = Some(low));
    fx.shared.work_areas.lock().unwrap().insert(SCREEN_A, low);
    settle(&mut fx);

    assert!(floats(&fx, 2));
    assert_eq!(tiled_ids(&fx, "A"), [1, 3]);
    assert!(fx.take_feedback().join("\n").contains("W2"));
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
