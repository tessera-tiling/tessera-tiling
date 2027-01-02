// SPDX-License-Identifier: GPL-3.0-or-later
use proptest::prelude::*;
use proptest::test_runner::{Config as ProptestConfig, RngSeed};
use tessera_core::CoreError;
use tessera_core::commands::{Command, apply_command};
use tessera_core::conciliation::{SettleOutcome, SettleStatus};
use tessera_core::layout::{LayoutId, WindowFrameMargins, WindowId};
use tessera_core::model::{OutputId, Session};
use tessera_core::overflow::{LearnedMinimum, window_to_take_out};

use super::rects::rect;
use super::windows::window;

pub(super) const OUTPUT: OutputId = OutputId::new(0);
pub(super) const SEPARATE: [u64; 4] = [1, 2, 3, 4];
const STACKED: [u64; 4] = [4, 2, 3, 1];
const FLOOR: LearnedMinimum = LearnedMinimum {
    width: 800,
    height: 600,
};

pub(super) fn tall(order: &[u64]) -> Session {
    let mut state = Session::default();
    state.set_work_area(OUTPUT, rect(0, 40, 1800, 1129));
    state.set_output_layout(OUTPUT, LayoutId::Tall);
    state.update_policy(|policy| {
        policy.new_windows_to_main = false;
        policy.window_frame_margins = WindowFrameMargins {
            enabled: true,
            smart: false,
            size: 5,
        };
    });
    for &id in order {
        apply_command(&mut state, Command::AddWindow(Box::new(window(id)))).unwrap();
    }
    apply_command(&mut state, Command::SetMainPaneRatio(0.751)).unwrap();
    state
}

fn swap(left: u64, right: u64) -> Command {
    Command::SwapWindows {
        left: WindowId::new(left),
        right: WindowId::new(right),
    }
}

/// The refusal of swap 1 and 4 and the isolated search plan for it.
pub(super) fn refused_plan(state: &mut Session) -> tessera_core::layout::SwapSearchPlan {
    for id in [1, 3] {
        state.set_declared_minimum(WindowId::new(id), FLOOR);
    }
    let CoreError::ExchangeRefused(facts) = apply_command(state, swap(1, 4)).unwrap_err() else {
        panic!("expected an exchange refusal");
    };
    tessera_core::layout::SwapSearchPlan::new(state, &facts, Vec::new()).unwrap()
}

#[path = "tall_stack/overflow_and_drag.rs"]
mod overflow_and_drag;
#[path = "tall_stack/swap_offers.rs"]
mod swap_offers;
