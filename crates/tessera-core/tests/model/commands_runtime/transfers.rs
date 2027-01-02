// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn throwing_without_follow_returns_to_source_after_the_upstream_delay() {
    let mut state = state();
    state.update_policy(|policy| policy.follow_space_thrown_windows = false);
    crate::model::commands_support::set_workspaces(&mut state, 2);
    let effects =
        apply_command(&mut state, Command::ThrowWorkspace(WorkspaceTarget::Right)).unwrap();
    // The window always reaches the destination.
    assert!(effects.contains(&Effect::SetWindowWorkspace {
        window: WindowId::new(2),
        workspace: WorkspaceId::new(1),
        operation: crate::model::commands_support::move_operation(&effects, WindowId::new(2)),
    }));
    // The active space follows the thrown window there, exactly as macOS does
    // when a focused window moves to another space.
    assert!(effects.contains(&Effect::AfterMove {
        movement: tessera_core::observed::WindowMove::Workspace {
            window: WindowId::new(2),
            workspace: WorkspaceId::new(1),
            operation: crate::model::commands_support::move_operation(&effects, WindowId::new(2)),
        },
        effect: Box::new(Effect::ActivateWorkspace {
            workspace: WorkspaceId::new(1)
        }),
    }));
    // The user is brought back to the source one second later.
    assert!(effects.contains(&Effect::AfterMove {
        movement: tessera_core::observed::WindowMove::Workspace {
            window: WindowId::new(2),
            workspace: WorkspaceId::new(1),
            operation: crate::model::commands_support::move_operation(&effects, WindowId::new(2)),
        },
        effect: Box::new(Effect::ActivateWorkspaceAfter {
            workspace: WorkspaceId::new(0),
            waiting_on: WorkspaceId::new(1),
            delay: THROWN_WINDOW_RETURN_DELAY,
        }),
    }));
}

#[test]
fn throwing_with_follow_requests_destination() {
    let mut state = state();
    state.update_policy(|policy| policy.follow_space_thrown_windows = true);
    crate::model::commands_support::set_workspaces(&mut state, 2);
    let effects =
        apply_command(&mut state, Command::ThrowWorkspace(WorkspaceTarget::Right)).unwrap();
    assert!(effects.contains(&Effect::SetWindowWorkspace {
        window: WindowId::new(2),
        workspace: WorkspaceId::new(1),
        operation: crate::model::commands_support::move_operation(&effects, WindowId::new(2)),
    }));
    assert!(effects.contains(&Effect::AfterMove {
        movement: tessera_core::observed::WindowMove::Workspace {
            window: WindowId::new(2),
            workspace: WorkspaceId::new(1),
            operation: crate::model::commands_support::move_operation(&effects, WindowId::new(2)),
        },
        effect: Box::new(Effect::ActivateWorkspace {
            workspace: WorkspaceId::new(1)
        }),
    }));
    // The user stays where the window went: nothing is scheduled.
    assert!(
        !effects
            .iter()
            .any(|effect| matches!(effect, Effect::AfterMove { effect, .. } if matches!(effect.as_ref(), Effect::ActivateWorkspaceAfter { .. })))
    );
}

#[test]
fn moving_to_a_monitor_follows_the_focus_only_when_the_flag_is_set() {
    // (follow flag, window left focused afterwards)
    for (follow, active) in [(false, 2), (true, 1)] {
        let mut state = state();
        state.update_policy(|policy| policy.follow_monitor_thrown_windows = follow);
        let command = Command::MoveWindowToOutput {
            window: WindowId::new(1),
            output: OutputId::new(1),
        };
        let effects = apply_command(&mut state, command).unwrap();
        let moved = effects
            .iter()
            .position(|effect| {
                *effect
                    == Effect::MoveWindowToOutput {
                        window: WindowId::new(1),
                        output: OutputId::new(1),
                        operation: crate::model::commands_support::move_operation(
                            &effects,
                            WindowId::new(1),
                        ),
                    }
            })
            .unwrap_or_else(|| panic!("follow={follow}: the window reaches the monitor"));
        let focus = Effect::AfterMove {
            movement: tessera_core::observed::WindowMove::Output {
                window: WindowId::new(1),
                output: OutputId::new(1),
                operation: crate::model::commands_support::move_operation(
                    &effects,
                    WindowId::new(1),
                ),
            },
            effect: Box::new(Effect::FocusWindow {
                window: WindowId::new(1),
            }),
        };
        let focused = effects.iter().position(|effect| *effect == focus);
        if follow {
            let focused = focused.expect("focus follows the window");
            assert!(moved < focused);
        } else {
            assert_eq!(
                focused, None,
                "follow=false must not focus the moved window"
            );
        }
        assert_eq!(
            state.active_window(),
            Some(WindowId::new(active)),
            "follow={follow}"
        );
    }
}

#[test]
fn the_delayed_return_never_precedes_the_immediate_activation() {
    let mut state = state();
    state.update_policy(|policy| policy.follow_space_thrown_windows = false);
    crate::model::commands_support::set_workspaces(&mut state, 2);
    let effects =
        apply_command(&mut state, Command::ThrowWorkspace(WorkspaceTarget::Right)).unwrap();
    let follow = effects
        .iter()
        .position(|effect| matches!(effect, Effect::AfterMove { effect, .. } if matches!(effect.as_ref(), Effect::ActivateWorkspace { .. })))
        .expect("the active space follows the thrown window");
    let back = effects
        .iter()
        .position(|effect| matches!(effect, Effect::AfterMove { effect, .. } if matches!(effect.as_ref(), Effect::ActivateWorkspaceAfter { .. })))
        .expect("the user is brought back to the source");
    assert!(follow < back, "the return must not cancel the follow");
}

#[test]
fn a_refused_move_takes_along_only_the_effects_that_follow_from_it() {
    let (window, other) = (WindowId::new(1), WindowId::new(2));
    let (source, workspace) = (WorkspaceId::new(0), WorkspaceId::new(1));
    let output = OutputId::new(0);
    let movement = |window| tessera_core::observed::WindowMove::Workspace {
        window,
        workspace,
        operation: tessera_core::observed::MoveOperation::new(
            tessera_core::observed::MoveOrigin::User,
        ),
    };
    let refused = movement(window);
    let other_move = movement(other);
    let follow = Effect::ActivateWorkspace { workspace };
    let back = Effect::ActivateWorkspaceAfter {
        workspace: source,
        waiting_on: workspace,
        delay: THROWN_WINDOW_RETURN_DELAY,
    };
    let independent = [
        Effect::Relaunch,
        Effect::FocusWindow { window: other },
        Effect::ActivateWorkspace { workspace: source },
        // Another window goes there, so the user follows that one.
        Effect::SetWindowWorkspace {
            window: other,
            workspace,
            operation: other_move.operation().clone(),
        },
        Effect::AfterMove {
            movement: other_move.clone(),
            effect: Box::new(follow.clone()),
        },
        Effect::AfterMove {
            movement: other_move.clone(),
            effect: Box::new(back.clone()),
        },
    ];
    let rest = [
        Effect::AfterMove {
            movement: refused.clone(),
            effect: Box::new(follow),
        },
        Effect::AfterMove {
            movement: refused.clone(),
            effect: Box::new(back),
        },
        Effect::AfterMove {
            movement: refused.clone(),
            effect: Box::new(Effect::FocusWindow { window }),
        },
        Effect::ApplyFrames {
            output,
            placements: Vec::new(),
        },
    ]
    .into_iter()
    .chain(independent.clone());

    let mut expected = vec![Effect::Retile { output }];
    expected.extend(independent);
    assert_eq!(
        Effect::after_refused_moves(rest, std::slice::from_ref(&refused)),
        expected
    );
}

#[test]
fn workspace_throw_is_global_bounded_and_does_not_switch_workspace() {
    let mut state = state();
    assert_atomic(
        &mut state,
        Command::ThrowWorkspace(WorkspaceTarget::Right),
        CoreError::WorkspaceTopologyUnavailable,
    );
    crate::model::commands_support::set_workspaces(&mut state, 2);
    assert_eq!(
        apply_command(&mut state, Command::ThrowWorkspace(WorkspaceTarget::Left)).unwrap(),
        Vec::<Effect>::new()
    );
    let effects =
        apply_command(&mut state, Command::ThrowWorkspace(WorkspaceTarget::Right)).unwrap();
    assert_eq!(
        effects[0],
        Effect::SetWindowWorkspace {
            window: WindowId::new(2),
            workspace: WorkspaceId::new(1),
            operation: crate::model::commands_support::move_operation(&effects, WindowId::new(2)),
        }
    );
    assert_eq!(state.workspace, WorkspaceId::new(0));
    assert_eq!(state.active_window(), None);
    assert_eq!(
        state.window(WindowId::new(2)).unwrap().observed.membership,
        tessera_core::observed::WindowMembership::One(WorkspaceId::new(1))
    );
    apply_command(&mut state, Command::SetActiveWindow(Some(WindowId::new(1)))).unwrap();
    assert_atomic(
        &mut state,
        Command::ThrowWorkspace(WorkspaceTarget::Index(2)),
        CoreError::InvalidWorkspace(2),
    );
}

#[test]
fn transfers_respect_source_and_destination_scope_without_mutation() {
    use tessera_core::model::TilingScope;
    let mut state = state();
    state.update_policy(|policy| policy.scope = TilingScope::Output(OutputId::new(0)));
    assert_no_write(
        &mut state,
        Command::ThrowScreen(ScreenTarget::Next),
        vec![Effect::LeaveUntouched {
            output: OutputId::new(1),
        }],
    );
    state.update_policy(|policy| policy.scope = TilingScope::Output(OutputId::new(1)));
    assert_no_write(
        &mut state,
        Command::ThrowWorkspace(WorkspaceTarget::Right),
        vec![Effect::LeaveUntouched {
            output: OutputId::new(0),
        }],
    );
}
