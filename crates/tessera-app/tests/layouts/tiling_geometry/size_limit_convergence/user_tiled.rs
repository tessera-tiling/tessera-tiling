// SPDX-License-Identifier: GPL-3.0-or-later
//! A window the user set to tiled keeps its tile when the windows of its monitor do not fit:
//! the overflow rule takes the next one, and says so when it can take none.

use super::readmission::{DESK, MINIMUMS, NEIGHBOUR, WAITING, crowded, desk, edit, tiled_on};
use super::*;

use tessera_backend::{BackendEvent, ShortcutAction};

const NOTICE: &str = "The windows of monitor A do not fit";

/// The desk with room for everyone, where the user floated and tiled `ids` again.
fn retiled_by_the_user(ids: &[u64]) -> Fixture {
    let mut fx = fixture_with(DESK, Some(desk()));
    *fx.shared.apply_frames.lock().unwrap() = true;
    fx.handle(Input::Start).unwrap();
    for id in ids {
        for floating in [true, false] {
            fx.handle(Input::Command(Command::SetWindowFloating {
                window: WindowId::new(*id),
                floating,
            }))
            .unwrap();
        }
    }
    settle(&mut fx);
    fx.take_feedback();
    fx
}

fn tiled_ids(fx: &Fixture, monitor: &str) -> Vec<u64> {
    (1..=7)
        .filter(|id| tiled_on(fx, *id) == Some(monitor))
        .collect()
}

#[test]
fn the_next_window_leaves_when_the_largest_was_set_to_tiled() {
    let mut fx = retiled_by_the_user(&[WAITING]);
    declare(&fx, &MINIMUMS);
    settle(&mut fx);

    assert_eq!(tiled_ids(&fx, "A"), [NEIGHBOUR, WAITING]);
    assert!(floats(&fx, 1), "the next most constrained window floats");
    assert_eq!(tiled_ids(&fx, "B"), [4, 5, 6, 7]);
    assert!(frames(&fx)[2].width() >= 700, "{:?}", frames(&fx));
    let notices = fx.take_feedback();
    assert_eq!(
        notices,
        ["Window W1 cannot fit its size limits and now floats"]
    );
}

#[test]
fn a_refused_frame_of_a_window_set_to_tiled_takes_another_one_out() {
    let mut fx = retiled_by_the_user(&[WAITING]);
    let clock = fx.manual_clock();
    fx.shared
        .min_widths
        .lock()
        .unwrap()
        .insert(WindowId::new(WAITING), 700);
    let others = MINIMUMS.into_iter().filter(|(id, _)| *id != WAITING);
    declare(&fx, &others.collect::<Vec<_>>());
    for _ in 0..6 {
        clock.advance(std::time::Duration::from_millis(500));
        settle(&mut fx);
    }

    assert_eq!(tiled_ids(&fx, "A"), [NEIGHBOUR, WAITING]);
    assert!(floats(&fx, 1));
}

#[test]
fn a_monitor_where_every_window_was_set_to_tiled_says_once_that_they_do_not_fit() {
    let mut fx = retiled_by_the_user(&[1, NEIGHBOUR, WAITING]);
    let before = frames(&fx);
    declare(&fx, &MINIMUMS);
    for _ in 0..3 {
        settle(&mut fx);
        let workspace = tessera_core::WorkspaceId::new(0);
        fx.push_event(BackendEvent::WorkspaceChanged(workspace));
    }

    assert_eq!(tiled_ids(&fx, "A"), [1, NEIGHBOUR, WAITING]);
    assert_eq!(frames(&fx), before, "every window keeps its frame");
    // Each workspace change also shows the layout.
    let notices = fx.take_feedback().into_iter();
    let notices: Vec<_> = notices.filter(|text| !text.starts_with("Layout")).collect();
    assert_eq!(notices, [NOTICE]);
}

#[test]
fn toggle_float_on_a_window_that_still_does_not_fit_leaves_it_floating_and_says_so() {
    let mut fx = crowded(DESK, desk());
    let focused = Some(WindowId::new(WAITING));
    edit(&fx, |inventory| inventory.active_window = focused);
    settle(&mut fx);
    fx.take_feedback();

    fx.push_event(BackendEvent::ShortcutTriggered(ShortcutAction::ToggleFloat));
    let tick = fx.handle(Input::Tick);
    assert!(tick.is_ok(), "no backend failure: {tick:?}");
    assert_eq!(fx.session.state().active_window(), focused);
    assert!(floats(&fx, WAITING));
    assert_eq!(fx.take_feedback(), [NOTICE]);

    close(&mut fx, NEIGHBOUR);
    settle(&mut fx);
    assert_eq!(tiled_ids(&fx, "A"), [1, WAITING], "it still returns");
}
