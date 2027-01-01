// SPDX-License-Identifier: GPL-3.0-or-later
//! Undo and rollback of a swap on an output where a profile covers the shared layout.

use tessera_core::layout::{LayoutId, SwapChoice, WindowId};
use tessera_core::model::{ArrangementMode, OutputId, Session};

use super::rects::rect;
use super::tall_stack::{OUTPUT, SEPARATE, refused_plan, tall};

const PAIR: [WindowId; 2] = [WindowId::new(1), WindowId::new(4)];

/// Both outputs share Grid, and a profile shows Tall on the first one.
fn covered() -> Session {
    let mut state = tall(&SEPARATE);
    state.update_policy(|policy| policy.arrangement = ArrangementMode::Shared);
    state.set_work_area(OutputId::new(1), rect(1800, 40, 1800, 1129));
    state.set_output_layout(OUTPUT, LayoutId::Grid);
    assert!(state.cover_with_profile_layout(OUTPUT, LayoutId::Tall));
    state
}

#[test]
fn undo_and_rollback_give_the_layout_of_the_profile_back() {
    let mut state = covered();
    let plan = refused_plan(&mut state);
    let applied = plan
        .candidate(&SwapChoice::Builtin(LayoutId::Wide))
        .unwrap();
    assert_eq!(applied.effective(Some(OUTPUT)).layout(), LayoutId::Wide);
    let undone = plan.witness.inverse(&applied, PAIR).restore(&applied);
    let after = plan.witness.rebase(&applied);
    let (rolled_back, complete) = plan.witness.rollback_unconfirmed(&after, &applied, PAIR);
    assert!(complete);
    for restored in [undone.unwrap(), rolled_back] {
        assert_eq!(restored.profile_covers(), state.profile_covers());
        assert_eq!(restored.effective(Some(OUTPUT)).layout(), LayoutId::Tall);
    }
}

#[test]
fn undo_and_rollback_leave_a_profile_that_ended_meanwhile_alone() {
    let mut state = covered();
    let plan = refused_plan(&mut state);
    let applied = plan
        .candidate(&SwapChoice::Builtin(LayoutId::Wide))
        .unwrap();
    let mut ended = applied.clone();
    ended.restore_profile_cover(OUTPUT, None);
    let undone = plan.witness.inverse(&applied, PAIR).restore(&ended);
    let after = plan.witness.rebase(&applied);
    let (rolled_back, _) = plan.witness.rollback_unconfirmed(&after, &ended, PAIR);
    for restored in [undone.unwrap(), rolled_back] {
        assert!(restored.profile_covers().is_empty());
        assert_eq!(restored.effective(Some(OUTPUT)).layout(), LayoutId::Grid);
    }
}

#[test]
fn rollback_keeps_a_layout_chosen_over_the_profile_meanwhile() {
    let mut state = covered();
    let plan = refused_plan(&mut state);
    let applied = plan
        .candidate(&SwapChoice::Builtin(LayoutId::Wide))
        .unwrap();
    let mut chosen = applied.clone();
    chosen.set_output_layout(OUTPUT, LayoutId::Row);
    let after = plan.witness.rebase(&applied);
    let (rolled_back, _) = plan.witness.rollback_unconfirmed(&after, &chosen, PAIR);
    assert_eq!(rolled_back.effective(Some(OUTPUT)).layout(), LayoutId::Row);
}
