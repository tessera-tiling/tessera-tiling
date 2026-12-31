// SPDX-License-Identifier: GPL-3.0-or-later
//! A swap offer and its Undo while a second output has no windows yet.

use tessera_core::commands::{Command, apply_command};
use tessera_core::layout::{LayoutId, SwapChoice, SwapSearchPlan, WindowId};
use tessera_core::model::{ArrangementMode, OutputId, Session};
use tessera_core::observed::Observed;

use super::rects::rect;
use super::tall_stack::{OUTPUT, SEPARATE, refused_plan, tall};
use super::windows::window;

const EMPTY: OutputId = OutputId::new(1);

/// The refused swap on the first output while both outputs share one arrangement.
fn refused_beside_an_empty_output() -> (Session, SwapSearchPlan) {
    let mut state = tall(&SEPARATE);
    state.update_policy(|policy| policy.arrangement = ArrangementMode::Shared);
    state.set_work_area(EMPTY, rect(1800, 40, 1800, 1129));
    let plan = refused_plan(&mut state);
    assert_eq!(plan.witness.outputs(), [OUTPUT, EMPTY]);
    assert!(
        !state
            .areas
            .contains_key(&state.area_key(state.workspace, EMPTY))
    );
    (state, plan)
}

/// Opens a window that takes no tile on the second output.
fn open_without_a_tile(state: &mut Session, id: u64) {
    let mut own = window(id);
    own.observed.output = EMPTY;
    own.observed.own_process = Observed::Known(true);
    apply_command(state, Command::AddWindow(Box::new(own))).unwrap();
}

#[test]
fn an_offer_stays_current_when_a_window_without_a_tile_opens_on_an_empty_output() {
    let (mut state, plan) = refused_beside_an_empty_output();
    open_without_a_tile(&mut state, 5);
    assert!(plan.witness.is_current(&state));
}

#[test]
fn an_accepted_binary_split_stays_current_when_its_trees_are_reconciled() {
    let (mut state, _) = refused_beside_an_empty_output();
    // Windows that were observed under another layout have no stored tree.
    let key = state.area_key(state.workspace, OUTPUT);
    state.areas.get_mut(&key).unwrap().bsp = None;
    let plan = refused_plan(&mut state);
    let mut accepted = plan.candidate(&SwapChoice::Builtin(LayoutId::Bsp)).unwrap();
    let after = plan.witness.rebase(&accepted);
    accepted.sync_bsp_trees();
    assert!(after.is_current_after_motion(&accepted));
}

#[test]
fn undo_keeps_the_order_of_windows_that_opened_on_an_empty_output() {
    let (_, plan) = refused_beside_an_empty_output();
    let mut confirmed = plan.candidate(&SwapChoice::Builtin(LayoutId::Bsp)).unwrap();
    confirmed.sync_bsp_trees();
    let inverse = plan
        .witness
        .inverse(&confirmed, [WindowId::new(1), WindowId::new(4)]);
    // Opened in the reverse of the identifier order, which is the order without a rank.
    for id in [7, 5] {
        open_without_a_tile(&mut confirmed, id);
    }
    let restored = inverse.restore(&confirmed).unwrap();
    assert_eq!(
        restored.area_members(restored.workspace, EMPTY),
        [7, 5].map(WindowId::new)
    );
}
