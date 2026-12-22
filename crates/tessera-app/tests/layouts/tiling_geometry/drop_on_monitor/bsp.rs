// SPDX-License-Identifier: GPL-3.0-or-later
//! Drops between monitors when the monitor the window comes from uses BSP: its tree gives each
//! window one tile, the same one whatever the last inventory said.

use super::*;
use tessera_core::layout::LayoutId;

fn show_on_a(fx: &mut Fixture, layout: LayoutId) {
    let output = output_id(&fx.session, "A");
    fx.handle(Input::Command(Command::OnOutput {
        output,
        command: Box::new(Command::SelectLayout(layout)),
    }))
    .unwrap();
    fx.tick();
}

fn swap(fx: &mut Fixture, left: u64, right: u64) {
    let [left, right] = [left, right].map(WindowId::new);
    fx.handle(Input::Command(Command::SwapWindows { left, right }))
        .unwrap();
    fx.tick();
}

#[test]
fn a_window_that_left_and_returned_has_one_tile_when_bsp_is_back() {
    let mut fx = desk();
    show_on_a(&mut fx, LayoutId::Bsp);
    swap(&mut fx, 1, 3);
    show_on_a(&mut fx, LayoutId::Column);
    drag_to_b(&mut fx, FREE_ON_B, true);
    assert_eq!(tiled(&fx, "A"), [3, 1], "the setup");
    swap(&mut fx, 3, 2);
    show_on_a(&mut fx, LayoutId::Bsp);

    let a = output_id(&fx.session, "A");
    let placed = fx.session.state().placements_for_output(a).unwrap();
    let mut windows: Vec<u64> = placed.iter().map(|p| p.window.raw()).collect();
    windows.sort_unstable();
    assert_eq!(windows, [1, 2], "one tile per window: {placed:?}");
}

#[test]
fn a_swap_across_monitors_takes_the_exact_tile_with_and_without_an_observation() {
    for target in [OVER_6, DropTarget::OverWindow(WindowId::new(6))] {
        for observed in [false, true] {
            let mut fx = desk();
            show_on_a(&mut fx, LayoutId::Bsp);
            swap(&mut fx, 1, 3);
            let (slot_2, slot_3) = (frame_of(&fx, 2), frame_of(&fx, 3));
            let slot_6 = frame_of(&fx, 6);
            drag_to_b(&mut fx, target, observed);
            let case = format!("{target:?}, observed: {observed}");
            assert_eq!(frame_of(&fx, 6), slot_2, "{case}");
            assert_eq!(frame_of(&fx, DRAGGED), slot_6, "{case}");
            assert_eq!(frame_of(&fx, 3), slot_3, "no part of the swap, {case}");
        }
    }
}
