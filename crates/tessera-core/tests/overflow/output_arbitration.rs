// SPDX-License-Identifier: GPL-3.0-or-later
//! Truth tables of the per-output custom-layout arbitration.

use tessera_core::actions::CustomCommand;
use tessera_core::commands::{
    CommandRoute, CompletionNow, CompletionPrev, Effect, Next, OutputAction, OutputState,
    arbitrate_output, command_route, completion, keep_deferred,
};
use tessera_core::model::{OutputId, WorkspaceId};

fn state() -> OutputState {
    OutputState {
        layout_active: true,
        tiling: true,
        job_in_flight: false,
        stateful_job_in_flight: false,
        has_windows: true,
        has_changes: true,
    }
}

#[test]
fn without_a_custom_layout_the_native_path_runs_whatever_else_is_true() {
    let s = OutputState {
        layout_active: false,
        tiling: false,
        job_in_flight: true,
        stateful_job_in_flight: true,
        ..state()
    };
    assert_eq!(arbitrate_output(s), OutputAction::Native);
}

#[test]
fn tiling_off_is_empty_even_with_a_job_in_flight() {
    let s = OutputState {
        tiling: false,
        job_in_flight: true,
        ..state()
    };
    assert_eq!(arbitrate_output(s), OutputAction::Empty);
}

#[test]
fn a_job_on_the_output_asks_for_a_retile_before_anything_else() {
    let s = OutputState {
        job_in_flight: true,
        stateful_job_in_flight: true,
        ..state()
    };
    assert_eq!(arbitrate_output(s), OutputAction::Retile);
}

#[test]
fn windows_wait_for_the_stateful_job_of_another_output() {
    for has_changes in [false, true] {
        let s = OutputState {
            stateful_job_in_flight: true,
            has_changes,
            ..state()
        };
        assert_eq!(
            arbitrate_output(s),
            OutputAction::Defer,
            "changes={has_changes}"
        );
    }
}

#[test]
fn an_output_without_windows_never_defers_and_never_delivers() {
    for has_changes in [false, true] {
        for stateful in [false, true] {
            let s = OutputState {
                has_windows: false,
                has_changes,
                stateful_job_in_flight: stateful,
                ..state()
            };
            assert_eq!(
                arbitrate_output(s),
                OutputAction::Start { deliver: false },
                "changes={has_changes} stateful={stateful}"
            );
        }
    }
}

#[test]
fn windows_without_changes_start_and_deliver_nothing() {
    let s = OutputState {
        has_changes: false,
        ..state()
    };
    assert_eq!(arbitrate_output(s), OutputAction::Start { deliver: false });
}

#[test]
fn windows_and_changes_without_a_stateful_job_start_and_deliver() {
    assert_eq!(
        arbitrate_output(state()),
        OutputAction::Start { deliver: true }
    );
}

#[test]
fn a_command_routes_job_then_stateful_then_start() {
    assert_eq!(command_route(false, true, true), CommandRoute::Ignore);
    assert_eq!(command_route(true, true, false), CommandRoute::Defer);
    assert_eq!(command_route(true, true, true), CommandRoute::Defer);
    assert_eq!(command_route(true, false, true), CommandRoute::Defer);
    assert_eq!(command_route(true, false, false), CommandRoute::Start);
}

#[test]
fn a_deferred_effect_for_a_vanished_output_is_dropped() {
    let gone = OutputId::new(1);
    let other = OutputId::new(2);
    let workspace = WorkspaceId::new(1);
    let retile = |output| Effect::Retile { output };
    let forward = |output| Effect::ForwardToCustomLayout {
        command: CustomCommand::Command1.into(),
        output,
        workspace,
    };

    for present in [true, false] {
        assert_eq!(keep_deferred(&retile(gone), gone, present), present);
        assert_eq!(keep_deferred(&forward(gone), gone, present), present);
        assert!(keep_deferred(&retile(other), gone, present));
        assert!(keep_deferred(&forward(other), gone, present));
        assert!(keep_deferred(&Effect::ShowLayoutHud, gone, present));
    }
}

fn prev(carries_state: bool, retile_again: bool) -> CompletionPrev {
    CompletionPrev {
        carries_state,
        retile_again,
        last_try: true,
    }
}

fn now(ok: bool, output_present: bool, windows_unchanged: bool) -> CompletionNow {
    CompletionNow {
        ok,
        output_present,
        windows_unchanged,
    }
}

#[test]
fn a_failure_writes_nothing_and_only_retiles_again_when_asked() {
    assert_eq!(completion(prev(true, false), now(false, true, true)), []);
    assert_eq!(
        completion(prev(true, true), now(false, true, true)),
        [Next::PushRetile]
    );
    assert_eq!(completion(prev(true, true), now(false, false, true)), []);
}

#[test]
fn a_first_failure_is_tried_once_more_on_an_output_that_is_there() {
    let first = CompletionPrev {
        last_try: false,
        ..prev(true, false)
    };
    let asked_again = CompletionPrev {
        retile_again: true,
        ..first
    };
    assert_eq!(
        completion(first, now(false, true, true)),
        [Next::PushRetile]
    );
    assert_eq!(
        completion(asked_again, now(false, true, true)),
        [Next::PushRetile]
    );
    assert_eq!(completion(first, now(false, false, true)), []);
    assert_eq!(
        completion(first, now(true, true, true)),
        [Next::StoreState, Next::Plan]
    );
}

#[test]
fn success_stores_state_only_for_a_stateful_job_even_if_the_output_is_gone() {
    assert_eq!(
        completion(prev(true, false), now(true, false, true)),
        [Next::StoreState]
    );
    assert_eq!(completion(prev(false, false), now(true, false, true)), []);
}

#[test]
fn success_plans_when_the_window_set_is_unchanged_else_retiles() {
    assert_eq!(
        completion(prev(false, false), now(true, true, true)),
        [Next::Plan]
    );
    assert_eq!(
        completion(prev(false, false), now(true, true, false)),
        [Next::PushRetile]
    );
}

#[test]
fn the_order_is_state_then_plan_or_retile_then_the_retile_again() {
    assert_eq!(
        completion(prev(true, true), now(true, true, true)),
        [Next::StoreState, Next::Plan, Next::PushRetile]
    );
    assert_eq!(
        completion(prev(true, true), now(true, true, false)),
        [Next::StoreState, Next::PushRetile, Next::PushRetile]
    );
}
