// SPDX-License-Identifier: GPL-3.0-or-later
//! With tiling off a drop is only a move by hand: no window follows it and none returns.

use super::*;

/// The desk with tiling off; window 2 is dropped at `target` of B.
fn dropped_while_off(target: DropTarget, observed: bool) -> Fixture {
    let mut fx = desk();
    fx.handle(Input::Command(Command::DisableTiling)).unwrap();
    fx.tick();
    drag_to_b(&mut fx, target, observed);
    fx
}

#[test]
fn a_drop_with_tiling_off_moves_no_window() {
    for target in [OVER_6, FREE_ON_B, DropTarget::OverWindow(WindowId::new(6))] {
        for observed in [false, true] {
            let before: Vec<Rect> = (1..=7).map(|id| frame_of(&desk(), id)).collect();
            let fx = dropped_while_off(target, observed);
            let case = format!("{target:?}, observed: {observed}");
            for id in (1..=7).filter(|id| *id != DRAGGED) {
                assert_eq!(frame_of(&fx, id), before[id as usize - 1], "{id} {case}");
            }
            assert_eq!(frame_of(&fx, DRAGGED), rect(1300, 10, 333, 700), "{case}");
        }
    }
}

#[test]
fn a_drop_with_tiling_off_is_no_choice_to_float() {
    let mut fx = dropped_while_off(DropTarget::Position { x: 5000, y: 20 }, true);
    assert_eq!(user_float(&fx), None);
    fx.handle(Input::Command(Command::EnableTiling)).unwrap();
    fx.tick();
    assert_eq!(tiled(&fx, "A"), [1, 3]);
    assert_eq!(
        tiled(&fx, "B"),
        [4, 5, 6, 7, 2],
        "it joins the monitor it lies on"
    );
}
