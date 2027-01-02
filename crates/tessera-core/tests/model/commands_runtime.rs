// SPDX-License-Identifier: GPL-3.0-or-later
use crate::model::commands_support::apply_and_confirm as apply_command;
use tessera_core::actions::CustomCommand;
use tessera_core::commands::THROWN_WINDOW_RETURN_DELAY;
use tessera_core::commands::{Command, Direction, Effect};
use tessera_core::commands::{CoreError, ScreenTarget, WorkspaceTarget};
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::layout::{LayoutError, LayoutId};
use tessera_core::model::{LayoutChoice, OutputId, Session, WorkspaceId};

use crate::model::commands_support::{assert_atomic, assert_no_write};
use crate::model::windows::window_on;

fn state() -> Session {
    let mut state = Session::default();
    for output in 0..2 {
        state.set_work_area(
            OutputId::new(output),
            Rect::new(output as i32 * 1000, 0, 1000, 800).unwrap(),
        );
    }
    state.windows = (1..=4)
        .map(|id| {
            let w = window_on(id, OutputId::new(u32::from(id > 2)), WorkspaceId::new(0));
            (w.id(), w)
        })
        .collect();
    state
        .record_focus(Some(WindowId::new(2)))
        .expect("focus a known window");
    state
}

/// A desk whose second output is too small for any window.
fn state_with_an_output_that_refuses() -> (Session, OutputId) {
    let mut state = state();
    let refuses = OutputId::new(1);
    state.set_work_area(refuses, Rect::new(1000, 0, 1, 1).unwrap());
    (state, refuses)
}

fn size_commands() -> Vec<Command> {
    vec![
        Command::ExpandMain,
        Command::SetMainPaneRatio(0.7),
        Command::IncreaseMainPaneCount,
        Command::SetMainPaneCount(2),
    ]
}

fn layout_commands() -> Vec<Command> {
    vec![
        Command::SelectLayout(LayoutId::Column),
        Command::ToggleLayout(LayoutId::Column),
    ]
}

/// The focused output shows `wide` and has room for its two windows only one above the other.
fn state_with_room_for_rows_only(configured: &[LayoutId]) -> Session {
    let mut state = state();
    let minimum = tessera_core::overflow::LearnedMinimum {
        width: 600,
        height: 100,
    };
    for id in [1, 2] {
        state.record_learned_minimum(WindowId::new(id), minimum);
    }
    apply_command(&mut state, Command::SelectLayout(LayoutId::Wide)).unwrap();
    state.set_configured_layouts(configured.to_vec()).unwrap();
    state
}

#[path = "commands_runtime/focus_and_outputs.rs"]
mod focus_and_outputs;
#[path = "commands_runtime/layout_policy.rs"]
mod layout_policy;
#[path = "commands_runtime/transfers.rs"]
mod transfers;
