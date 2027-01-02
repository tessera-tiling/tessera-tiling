// SPDX-License-Identifier: GPL-3.0-or-later
//! Undo keeps the end of the rank where a window without a tile joined after Apply.

use tessera_core::commands::{Command, apply_command};
use tessera_core::layout::{LayoutId, SwapChoice, WindowId};
use tessera_core::model::OutputId;
use tessera_core::observed::Observed;

use super::rects::rect;
use super::tall_stack::{OUTPUT, SEPARATE, refused_plan, tall};
use super::windows::window;

#[test]
fn swap_offer_undo_keeps_the_place_of_a_window_that_appeared_without_a_tile() {
    use tessera_core::layout::SwapChoice;
    for (to_main, order) in [(false, [1, 2, 3, 4, 5]), (true, [5, 1, 2, 3, 4])] {
        let mut state = tall(&SEPARATE);
        state.update_policy(|policy| policy.new_windows_to_main = to_main);
        let plan = refused_plan(&mut state);
        let mut confirmed = plan
            .candidate(&SwapChoice::Builtin(LayoutId::Wide))
            .unwrap();
        let inverse = plan
            .witness
            .inverse(&confirmed, [WindowId::new(1), WindowId::new(4)]);
        let mut own = window(5);
        own.observed.own_process = tessera_core::observed::Observed::Known(true);
        apply_command(&mut confirmed, Command::AddWindow(Box::new(own))).unwrap();
        let restored = inverse.restore(&confirmed).unwrap();
        let key = restored.area_key(restored.workspace, OUTPUT);
        assert_eq!(
            restored.areas[&key].rank,
            order.map(WindowId::new),
            "new windows to the main pane: {to_main}"
        );
    }
}

#[test]
fn swap_offer_undo_keeps_an_arriving_floating_window_last_and_a_new_window_first() {
    let mut state = tall(&SEPARATE);
    let other = OutputId::new(1);
    state.set_work_area(other, rect(1800, 40, 1800, 1129));
    state.update_policy(|policy| policy.new_windows_to_main = true);
    let mut arriving = window(5);
    arriving.observed.output = other;
    apply_command(&mut state, Command::AddWindow(Box::new(arriving))).unwrap();
    apply_command(
        &mut state,
        Command::SetWindowFloating {
            window: WindowId::new(5),
            floating: true,
        },
    )
    .unwrap();
    let plan = refused_plan(&mut state);
    let mut confirmed = plan
        .candidate(&SwapChoice::Builtin(LayoutId::Wide))
        .unwrap();
    let inverse = plan
        .witness
        .inverse(&confirmed, [WindowId::new(1), WindowId::new(4)]);
    confirmed
        .move_window_to_output(
            WindowId::new(5),
            OUTPUT,
            tessera_core::observed::MoveOrigin::User,
        )
        .unwrap();
    let key = confirmed.area_key(confirmed.workspace, OUTPUT);
    assert_eq!(
        confirmed.areas[&key].rank,
        [4, 2, 3, 1, 5].map(WindowId::new)
    );
    let mut own = window(6);
    own.observed.own_process = Observed::Known(true);
    apply_command(&mut confirmed, Command::AddWindow(Box::new(own))).unwrap();
    assert_eq!(
        confirmed.areas[&key].rank,
        [6, 4, 2, 3, 1, 5].map(WindowId::new)
    );
    let restored = inverse.restore(&confirmed).unwrap();
    assert_eq!(
        restored.areas[&key].rank,
        [6, 1, 2, 3, 4, 5].map(WindowId::new)
    );
}
