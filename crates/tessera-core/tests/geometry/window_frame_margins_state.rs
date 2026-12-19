// SPDX-License-Identifier: GPL-3.0-or-later
use crate::geometry::commands_support::assert_atomic;
use tessera_core::observed::Observed;

use crate::geometry::windows::window_on;

use crate::geometry::seams::*;

use tessera_core::commands::{Command, CoreError};
use tessera_core::geometry::{Insets, Rect};
use tessera_core::layout::{LayoutError, LayoutId, WindowFrameMargins, WindowId};
use tessera_core::model::{ArrangementMode, OutputId, Session, TilingScope, WorkspaceId};
use tessera_core::observed::{Window, WindowMembership};

const A: OutputId = OutputId::new(0);
const B: OutputId = OutputId::new(1);

use crate::geometry::rects::rect;

fn margin_window(id: u64, output: OutputId, workspace: u32) -> Window {
    let mut w = window_on(id, output, WorkspaceId::new(workspace));
    w.observed.frame = Some(rect(0, 0, 100, 100));
    w.observed.identity.instance = "test".into();
    w.observed.identity.class = "Test".into();
    w
}

fn state() -> Session {
    let mut state = Session::default();
    state.set_work_area(A, rect(0, 0, 1000, 800));
    state.set_work_area(B, rect(1000, 0, 1000, 800));
    state.windows = [margin_window(1, A, 0), margin_window(2, B, 0)]
        .into_iter()
        .map(|w| (w.id(), w))
        .collect();
    state.update_policy(|policy| {
        policy.window_frame_margins = WindowFrameMargins {
            enabled: true,
            smart: true,
            size: 40,
        }
    });
    state
}

fn first_frame(state: &Session, output: OutputId) -> Rect {
    state.placements_for_output(output).unwrap()[0].frame
}

#[test]
fn one_tiled_window_with_floating_ones_keeps_only_padding() {
    const PADDING: u32 = 20;
    let mut state = state();
    let slot = state.layout_slot(None);
    {
        let mut options = state
            .layouts()
            .get(&slot)
            .cloned()
            .unwrap_or_default()
            .options;
        options.margins = Insets {
            top: PADDING,
            right: PADDING,
            bottom: PADDING,
            left: PADDING,
        };
        tessera_core::commands::apply_command(
            &mut state,
            tessera_core::commands::Command::RestoreSlotOptions { slot, options },
        )
        .unwrap();
    }
    let mut w2 = margin_window(2, A, 0);
    w2.model.floating_by_rule = true;
    let mut w3 = margin_window(3, A, 0);
    w3.model.floating_by_rule = true;
    state.windows = [margin_window(1, A, 0), w2, w3]
        .into_iter()
        .map(|w| (w.id(), w))
        .collect();

    let left_edges: Vec<i32> = state
        .placements_for_output(A)
        .unwrap()
        .iter()
        .map(|placement| placement.frame.x())
        .collect();
    assert_eq!(left_edges, vec![PADDING as i32]);
}

#[test]
fn smart_margin_global_count_ignores_floating_windows_but_counts_other_outputs() {
    let mut state = state();
    state.windows.remove(&WindowId::new(2));
    let one = first_frame(&state, A);
    assert_eq!(one, rect(0, 0, 1000, 800));

    let mut w2 = margin_window(2, B, 0);
    w2.model.floating_by_rule = true;
    state.windows.insert(w2.id(), w2);
    assert_eq!(first_frame(&state, A), one);

    state
        .window_mut(WindowId::new(2))
        .unwrap()
        .model
        .floating_by_rule = false;
    let two = first_frame(&state, A);
    assert_eq!(two, Rect::new(40, 40, 920, 720).unwrap());
}

#[test]
fn smart_margin_count_excludes_sticky_minimized_and_other_workspace_windows() {
    let mut state = state();
    state.windows.remove(&WindowId::new(2));
    let baseline = first_frame(&state, A);

    let mut w3 = margin_window(3, B, 9);
    w3.observed.membership = WindowMembership::All;
    state.windows.insert(w3.id(), w3);
    // A sticky window floats, so it does not count toward the smart margin.
    assert_eq!(first_frame(&state, A), baseline);

    // Control: the same window tiled on the active workspace does count.
    state
        .window_mut(WindowId::new(3))
        .unwrap()
        .observed
        .membership = WindowMembership::One(WorkspaceId::new(0));
    assert_ne!(first_frame(&state, A), baseline);

    state
        .window_mut(WindowId::new(3))
        .unwrap()
        .observed
        .minimized = Observed::Known(true);
    assert_eq!(first_frame(&state, A), baseline);
    let w3 = state.window_mut(WindowId::new(3)).unwrap();
    w3.observed.minimized = Observed::Known(false);
    w3.observed.membership = WindowMembership::One(WorkspaceId::new(9));
    assert_eq!(first_frame(&state, A), baseline);
}

#[test]
fn margins_obey_scope_and_shared_or_independent_arrangement() {
    for arrangement in [
        ArrangementMode::Shared,
        ArrangementMode::IndependentPerOutput,
    ] {
        let mut state = state();
        state.update_policy(|policy| policy.arrangement = arrangement);
        state.update_policy(|policy| policy.scope = TilingScope::Output(A));
        assert_eq!(state.try_tile_outputs().unwrap().len(), 1);
        assert_eq!(first_frame(&state, A), Rect::new(40, 40, 920, 720).unwrap());
        state.update_policy(|policy| policy.scope = TilingScope::AllOutputs);
        assert_eq!(state.try_tile_outputs().unwrap().len(), 2);
        assert_eq!(
            first_frame(&state, B),
            Rect::new(1040, 40, 920, 720).unwrap()
        );
    }
}

#[test]
fn minimum_size_is_applied_to_tiled_frames_but_not_floating_frames() {
    let mut state = state();
    state.windows.remove(&WindowId::new(2));
    state.set_output_layout(A, LayoutId::Maximized);
    state.update_policy(|policy| {
        policy.window_minimum_size = tessera_core::layout::WindowMinimumSize {
            width: 1200,
            height: 900,
        }
    });
    assert!(matches!(
        state.placements_for_output(A),
        Err(CoreError::Layout(_))
    ));

    // Floating leaves windows where the user put them: no placements at all,
    // regardless of minimum size or margins.
    state.set_output_layout(A, LayoutId::Floating);
    state.window_mut(WindowId::new(1)).unwrap().observed.frame = Some(rect(20, 0, 300, 200));
    state.update_policy(|policy| policy.window_frame_margins.size = u32::MAX);
    assert!(state.placements_for_output(A).unwrap().is_empty());
}

#[test]
fn try_tile_outputs_returns_no_partial_result_and_command_failure_rolls_back() {
    let mut state = state();
    state.update_policy(|policy| policy.window_frame_margins.size = 800);
    state.set_work_area(B, rect(1000, 0, 100, 100));
    let error = state.try_tile_outputs().unwrap_err();
    assert!(matches!(error, CoreError::Layout(_)));

    assert_atomic(
        &mut state,
        Command::SelectLayout(LayoutId::Wide),
        CoreError::Layout(LayoutError::EmptyArea),
    );
}
