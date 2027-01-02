// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::commands::CoreError;

use tessera_core::layout::{LayoutId, WindowId};
use tessera_core::model::{ArrangementMode, OutputId, Session, WorkspaceId};
use tessera_core::observed::Window;

const OUTPUT_A: OutputId = OutputId::new(10);
const OUTPUT_B: OutputId = OutputId::new(20);
const MISSING_OUTPUT: OutputId = OutputId::new(99);

use crate::native_commands::rects::rect;
use crate::native_commands::windows::window_on;

fn app_window(id: u64, output: OutputId) -> Window {
    let mut w = window_on(id, output, WorkspaceId::new(0));
    w.observed.frame = Some(rect((id as i32) * 10, 0, 400, 600));
    w.observed.identity.instance = "test-app".into();
    w.observed.identity.class = "TestApp".into();
    w.observed.client = tessera_core::geometry::Rect::new(0, 0, 400, 300);
    w
}

fn two_output_state() -> Session {
    let mut state = Session::default();
    state.set_work_area(OUTPUT_A, rect(0, 0, 1000, 600));
    state.set_work_area(OUTPUT_B, rect(1000, 0, 1200, 600));
    state.windows = [app_window(1, OUTPUT_A), app_window(2, OUTPUT_B)]
        .into_iter()
        .map(|w| (w.id(), w))
        .collect();
    state
}

#[test]
fn placements_for_unmapped_output_return_unknown_output_without_panicking() {
    let state = two_output_state();

    assert_eq!(
        state.placements_for_output(MISSING_OUTPUT),
        Err(CoreError::UnknownOutput(MISSING_OUTPUT))
    );
}

#[test]
fn querying_unmapped_output_layout_returns_none() {
    let mut state = two_output_state();
    state.update_policy(|policy| policy.arrangement = ArrangementMode::IndependentPerOutput);
    state.set_output_layout(OUTPUT_A, LayoutId::Wide);
    state.set_output_layout(OUTPUT_B, LayoutId::Maximized);

    assert_eq!(state.effective(Some(MISSING_OUTPUT)), state.effective(None));
    assert_eq!(state.layout_choice(Some(MISSING_OUTPUT)), None);
}

#[test]
fn unmapped_output_lookups_do_not_leak_between_outputs() {
    let mut state = two_output_state();
    state.update_policy(|policy| policy.arrangement = ArrangementMode::IndependentPerOutput);
    state.set_output_layout(OUTPUT_A, LayoutId::Wide);
    state.set_output_layout(OUTPUT_B, LayoutId::Maximized);

    let placements_a = state.placements_for_output(OUTPUT_A).unwrap();
    let placements_b = state.placements_for_output(OUTPUT_B).unwrap();

    assert_eq!(placements_a.len(), 1);
    assert_eq!(placements_a[0].window, WindowId::new(1));
    assert_eq!(placements_b.len(), 1);
    assert_eq!(placements_b[0].window, WindowId::new(2));
    assert_eq!(
        state.placements_for_output(MISSING_OUTPUT),
        Err(CoreError::UnknownOutput(MISSING_OUTPUT))
    );
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(OUTPUT_A))].layout(),
        LayoutId::Wide
    );
    assert_eq!(
        state.layouts()[&state.layout_slot(Some(OUTPUT_B))].layout(),
        LayoutId::Maximized
    );
    assert!(
        !state
            .layouts()
            .contains_key(&state.layout_slot(Some(MISSING_OUTPUT)))
    );
}

#[test]
fn setting_layout_for_unmapped_output_does_not_create_work_area() {
    let mut state = two_output_state();
    state.update_policy(|policy| policy.arrangement = ArrangementMode::IndependentPerOutput);
    let before = state.work_areas().clone();

    state.set_output_layout(MISSING_OUTPUT, LayoutId::Column);

    assert_eq!(state.work_areas(), before);
    assert!(
        state
            .layouts()
            .contains_key(&state.layout_slot(Some(MISSING_OUTPUT)))
    );
    assert_eq!(
        state.placements_for_output(MISSING_OUTPUT),
        Err(CoreError::UnknownOutput(MISSING_OUTPUT))
    );
}
