// SPDX-License-Identifier: GPL-3.0-or-later
//! Intent half and `observed_seq` confirmation tests.

use tessera_core::LayoutMemory;
use tessera_core::commands::{Command, apply_command};
use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, LayoutOptions, WindowId};
use tessera_core::model::{OutputId, Session, WorkspaceId};
use tessera_core::observed::{
    MoveIntent, MoveOrigin, ObsSeq, ObservedChange, ObservedSnapshot, Window, WindowIntentKind,
    WindowMembership,
};

const OUTPUT: OutputId = OutputId::new(0);

fn snapshot_at(
    workspace: WorkspaceId,
    windows: Vec<Window>,
    active_window: Option<WindowId>,
) -> ObservedChange {
    ObservedChange::Rebuild(ObservedSnapshot {
        epoch: tessera_core::SessionEpoch::initial(),
        screen: Some(Rect::new(0, 0, 1920, 1080).unwrap()),
        screen_space: None,
        work_area_source: tessera_core::observed::WorkAreaSource::PlatformEnforcedReservation,
        class_field: tessera_core::IdentityField::WmClass,
        outputs: Vec::new(),
        workspaces: vec![
            tessera_core::observed::Workspace {
                id: WorkspaceId::new(0),
                name: "1".into(),
            },
            tessera_core::observed::Workspace {
                id: WorkspaceId::new(1),
                name: "2".into(),
            },
            tessera_core::observed::Workspace {
                id: WorkspaceId::new(2),
                name: "3".into(),
            },
        ],
        count_known: true,
        active_workspace: workspace,
        outputs_on_every_workspace: Vec::new(),
        windows,
        active_window,
    })
}

fn session_with_window() -> (Session, WindowId) {
    let mut state = Session::default();
    state.set_work_area(OUTPUT, Rect::new(0, 0, 1920, 1080).unwrap());
    let win = WindowId::new(1);
    state.observe(snapshot_at(
        WorkspaceId::new(0),
        vec![Window::new(win, OUTPUT, WorkspaceId::new(0))],
        Some(win),
    ));
    (state, win)
}

fn dropping_an_unanswered_move_keeps_focus(origin: MoveOrigin) {
    for workspace_move in [true, false] {
        let (mut state, win) = session_with_window();
        let kind = if workspace_move {
            state
                .move_window_to_workspace(win, WorkspaceId::new(1), origin)
                .unwrap();
            WindowIntentKind::Workspace
        } else {
            state.set_work_area(OutputId::new(1), Rect::new(1920, 0, 1920, 1080).unwrap());
            state
                .move_window_to_output(win, OutputId::new(1), origin)
                .unwrap();
            WindowIntentKind::Output
        };
        state
            .request_focus(if workspace_move { None } else { Some(win) })
            .unwrap();
        let focus = state.intent.active_window.clone();
        assert!(state.drop_intent(win, kind));
        assert_eq!(state.intent.active_window, focus);
    }
}

#[test]
fn dropping_an_automatic_move_keeps_an_independent_focus_request() {
    dropping_an_unanswered_move_keeps_focus(MoveOrigin::Automatic);
}

#[test]
fn dropping_an_unanswered_user_move_keeps_an_independent_focus_request() {
    dropping_an_unanswered_move_keeps_focus(MoveOrigin::User);
}

#[test]
fn a_refused_move_keeps_independent_focus_and_activation_effects() {
    let window = WindowId::new(1);
    let workspace = WorkspaceId::new(1);
    let independent = [
        tessera_core::Effect::FocusWindow { window },
        tessera_core::Effect::ActivateWorkspace { workspace },
    ];
    let left = tessera_core::Effect::after_refused_moves(
        independent.clone(),
        &[tessera_core::observed::WindowMove::Workspace {
            window,
            workspace,
            operation: tessera_core::observed::MoveOperation::new(MoveOrigin::User),
        }],
    );
    assert_eq!(left, independent);
}

fn user_move_with_focus(workspace_move: bool) -> (Session, WindowId, WindowIntentKind) {
    let (mut state, win) = session_with_window();
    state.set_work_area(OUTPUT, Rect::new(0, 0, 1920, 1080).unwrap());
    let (command, kind) = if workspace_move {
        (
            Command::MoveWindowToWorkspace {
                window: win,
                workspace: WorkspaceId::new(1),
            },
            WindowIntentKind::Workspace,
        )
    } else {
        state.set_work_area(OutputId::new(1), Rect::new(1920, 0, 1920, 1080).unwrap());
        state.update_policy(|policy| policy.follow_monitor_thrown_windows = true);
        (
            Command::MoveWindowToOutput {
                window: win,
                output: OutputId::new(1),
            },
            WindowIntentKind::Output,
        )
    };
    apply_command(&mut state, command).unwrap();
    assert!(state.intent.active_window.is_some());
    (state, win, kind)
}

#[test]
fn a_final_user_refusal_keeps_later_independent_focus_in_the_same_generation() {
    for workspace_move in [true, false] {
        let (mut state, _, _) = user_move_with_focus(workspace_move);
        let first = state.intent.active_window.clone().unwrap();
        let tessera_core::observed::FocusOrigin::Move(movement) = first.origin.clone() else {
            panic!("the move owns its focus");
        };
        // The later request deliberately has the same target and observation generation.
        state.request_focus(first.value).unwrap();
        let later = state.intent.active_window.clone();
        assert_eq!(later.as_ref().unwrap().issued_after, first.issued_after);
        assert!(state.withdraw_refused_intent(&movement));
        assert_eq!(state.intent.active_window, later);
    }
}

#[test]
fn a_final_user_refusal_takes_back_focus_derived_from_the_move() {
    for workspace_move in [true, false] {
        let (mut state, _, _) = user_move_with_focus(workspace_move);
        let tessera_core::observed::FocusOrigin::Move(movement) =
            state.intent.active_window.clone().unwrap().origin
        else {
            panic!("the move owns its focus");
        };
        assert!(state.withdraw_refused_intent(&movement));
        assert!(state.intent.active_window.is_none());
    }
}

#[test]
fn stale_snapshot_cannot_confirm_new_intent() {
    let (mut state, win) = session_with_window();
    // Advance observed_seq to 1; now set an intent whose issued_after == 2.
    // The next observe increments observed_seq to 2 (== issued_after), which
    // must NOT confirm the intent even when the observed value matches.
    state.window_mut(win).unwrap().intent.workspace = Some(MoveIntent::new(
        WorkspaceId::new(1),
        ObsSeq::new(2),
        MoveOrigin::User,
    ));

    let mut observed_win = Window::new(win, OUTPUT, WorkspaceId::new(1));
    observed_win.observed.membership = WindowMembership::One(WorkspaceId::new(1));
    state.observe(snapshot_at(
        WorkspaceId::new(0),
        vec![observed_win],
        Some(win),
    ));

    assert_eq!(state.observed_seq, ObsSeq::new(2));
    assert!(
        state.window(win).unwrap().intent.workspace.is_some(),
        "snapshot with observed_seq == issued_after must not confirm intent"
    );
}

#[test]
fn intent_confirmed_by_newer_matching_snapshot() {
    let (mut state, win) = session_with_window();
    apply_command(
        &mut state,
        Command::MoveWindowToWorkspace {
            window: win,
            workspace: WorkspaceId::new(1),
        },
    )
    .unwrap();
    assert!(state.window(win).unwrap().intent.workspace.is_some());

    let observed_win = Window::new(win, OUTPUT, WorkspaceId::new(1));
    state.observe(snapshot_at(
        WorkspaceId::new(0),
        vec![observed_win],
        Some(win),
    ));

    assert_eq!(state.window(win).unwrap().intent.workspace, None);
    assert_eq!(
        state.window(win).unwrap().observed.membership,
        WindowMembership::One(WorkspaceId::new(1))
    );
}

#[test]
fn command_does_not_write_active_workspace_before_confirmation() {
    let (mut state, _win) = session_with_window();
    assert_eq!(state.workspace, WorkspaceId::new(0));

    apply_command(&mut state, Command::SelectWorkspace(WorkspaceId::new(1))).unwrap();

    assert_eq!(
        state.workspace,
        WorkspaceId::new(0),
        "observed active workspace must not change before snapshot confirmation"
    );
    assert_eq!(
        state.intent.workspace.map(|i| i.value),
        Some(WorkspaceId::new(1))
    );
}

#[test]
fn intent_dropped_when_conciliator_gives_up() {
    let (mut state, win) = session_with_window();
    apply_command(
        &mut state,
        Command::MoveWindowToWorkspace {
            window: win,
            workspace: WorkspaceId::new(1),
        },
    )
    .unwrap();
    assert!(state.window(win).unwrap().intent.workspace.is_some());

    state.drop_intent(win, WindowIntentKind::Workspace);

    assert_eq!(state.window(win).unwrap().intent.workspace, None);
    assert_eq!(
        state.effective_membership(state.window(win).unwrap()),
        WindowMembership::One(WorkspaceId::new(0))
    );
}

#[test]
fn output_intent_dropped_when_conciliator_gives_up() {
    let (mut state, win) = session_with_window();
    state.set_work_area(OutputId::new(1), Rect::new(1920, 0, 1920, 1080).unwrap());

    state
        .move_window_to_output(
            win,
            OutputId::new(1),
            tessera_core::observed::MoveOrigin::User,
        )
        .unwrap();
    assert!(state.window(win).unwrap().intent.output.is_some());
    assert_eq!(state.window(win).unwrap().output(), OutputId::new(1));

    state.drop_intent(win, WindowIntentKind::Output);

    assert_eq!(state.window(win).unwrap().intent.output, None);
    assert_eq!(state.window(win).unwrap().output(), OUTPUT);
}

#[test]
fn workspace_change_confirmed_restores_layout_for_known_workspace() {
    let (mut state, win) = session_with_window();
    apply_command(
        &mut state,
        Command::SetLayoutMemory(LayoutMemory::PerWorkspace),
    )
    .unwrap();
    let slot0 = state.layout_slot(None);
    tessera_core::commands::apply_command(
        &mut state,
        tessera_core::commands::Command::RestoreSlot {
            workspace: slot0.workspace,
            output: slot0.output,
            entry: tessera_core::model::SlotLayout::new(
                LayoutId::Wide,
                None,
                LayoutOptions {
                    main_pane_ratio: 0.7,
                    ..LayoutOptions::default()
                },
            ),
        },
    )
    .unwrap();

    // Confirm switch to workspace 1 (inherits workspace 0's Wide layout, then changes to Column).
    state.observe(snapshot_at(
        WorkspaceId::new(1),
        vec![Window::new(win, OUTPUT, WorkspaceId::new(0))],
        None,
    ));
    let slot1 = state.layout_slot(None);
    tessera_core::commands::apply_command(
        &mut state,
        tessera_core::commands::Command::RestoreSlot {
            workspace: slot1.workspace,
            output: slot1.output,
            entry: tessera_core::model::SlotLayout::new(
                LayoutId::Column,
                None,
                LayoutOptions {
                    main_pane_ratio: 0.4,
                    ..LayoutOptions::default()
                },
            ),
        },
    )
    .unwrap();

    // Confirm switch back to workspace 0 (restores Wide + 0.7).
    let delta = state.observe(snapshot_at(
        WorkspaceId::new(0),
        vec![Window::new(win, OUTPUT, WorkspaceId::new(0))],
        Some(win),
    ));

    assert!(delta.active_workspace_changed);
    assert_eq!(state.workspace, WorkspaceId::new(0));
    assert_eq!(state.effective(None).layout(), LayoutId::Wide);
    assert!((state.effective(None).options.main_pane_ratio - 0.7).abs() < 1e-9);
}

#[test]
fn workspace_change_to_unknown_workspace_keeps_layout() {
    let (mut state, win) = session_with_window();
    apply_command(
        &mut state,
        Command::SetLayoutMemory(LayoutMemory::PerWorkspace),
    )
    .unwrap();
    let slot0 = state.layout_slot(None);
    tessera_core::commands::apply_command(
        &mut state,
        tessera_core::commands::Command::RestoreSlot {
            workspace: slot0.workspace,
            output: slot0.output,
            entry: tessera_core::model::SlotLayout::new(
                LayoutId::Wide,
                None,
                LayoutOptions {
                    main_pane_ratio: 0.65,
                    ..LayoutOptions::default()
                },
            ),
        },
    )
    .unwrap();

    // Switch to workspace 2 which has no saved layout entry yet.
    let delta = state.observe(snapshot_at(
        WorkspaceId::new(2),
        vec![Window::new(win, OUTPUT, WorkspaceId::new(0))],
        None,
    ));

    assert!(delta.active_workspace_changed);
    assert_eq!(state.workspace, WorkspaceId::new(2));
    assert_eq!(state.effective(None).layout(), LayoutId::Wide);
    assert!((state.effective(None).options.main_pane_ratio - 0.65).abs() < 1e-9);
}

#[test]
fn an_unrelated_workspace_observation_does_not_acknowledge_a_move() {
    let (mut state, id) = session_with_window();
    state.window_mut(id).unwrap().intent.workspace = Some(MoveIntent::new(
        WorkspaceId::new(2),
        ObsSeq::new(1),
        MoveOrigin::User,
    ));
    state.observe(snapshot_at(
        WorkspaceId::new(0),
        vec![Window::new(id, OUTPUT, WorkspaceId::new(1))],
        Some(id),
    ));
    assert!(state.window(id).unwrap().intent.workspace.is_some());
}

#[test]
fn a_known_parent_retains_its_identity() {
    let id = WindowId::new(9);
    assert_eq!(
        tessera_core::observed::ParentRelation::Parent(id).parent(),
        Some(id)
    );
}

fn repeat_move_in_one_observation_generation(
    workspace_move: bool,
) -> (
    Session,
    WindowId,
    WindowIntentKind,
    tessera_core::observed::WindowMove,
    tessera_core::Effect,
) {
    let (mut state, window, kind) = user_move_with_focus(workspace_move);
    let first = state.intent.active_window.clone().unwrap();
    let tessera_core::observed::FocusOrigin::Move(first_move) = first.origin else {
        panic!("the first move owns its focus");
    };
    let (back, again) = if workspace_move {
        (
            Command::MoveWindowToWorkspace {
                window,
                workspace: WorkspaceId::new(0),
            },
            Command::MoveWindowToWorkspace {
                window,
                workspace: WorkspaceId::new(1),
            },
        )
    } else {
        (
            Command::MoveWindowToOutput {
                window,
                output: OutputId::new(0),
            },
            Command::MoveWindowToOutput {
                window,
                output: OutputId::new(1),
            },
        )
    };
    // Both outward moves name the same window and destination. The return makes
    // the second outward request real rather than an already-requested no-op.
    apply_command(&mut state, back).unwrap();
    let effects = apply_command(&mut state, again).unwrap().effects;
    assert_eq!(
        state.intent.active_window.as_ref().unwrap().issued_after,
        first.issued_after
    );
    let follow = effects
        .into_iter()
        .find(|effect| matches!(effect, tessera_core::Effect::AfterMove { .. }))
        .expect("the second move has its own follow");
    (state, window, kind, first_move, follow)
}

fn earlier_move_keeps_later_follow(workspace_move: bool) {
    {
        let (_, window, _, first, follow) =
            repeat_move_in_one_observation_generation(workspace_move);
        let independent = tessera_core::Effect::FocusWindow { window };
        let remaining = tessera_core::Effect::after_refused_moves(
            [follow.clone(), independent.clone()],
            std::slice::from_ref(&first),
        );
        assert_eq!(remaining, [follow, independent]);
    }
}

fn earlier_move_keeps_later_intent(workspace_move: bool) {
    {
        let (mut state, window, _, first, _) =
            repeat_move_in_one_observation_generation(workspace_move);
        let pending = state.window(window).unwrap().intent.clone();
        let focus = state.intent.active_window.clone();
        assert!(!state.withdraw_refused_intent(&first));
        assert_eq!(state.window(window).unwrap().intent, pending);
        assert_eq!(state.intent.active_window, focus);
    }
}

#[test]
fn earlier_workspace_refusal_keeps_later_follow() {
    earlier_move_keeps_later_follow(true);
}
#[test]
fn earlier_monitor_refusal_keeps_later_follow() {
    earlier_move_keeps_later_follow(false);
}
#[test]
fn earlier_workspace_refusal_keeps_later_intent() {
    earlier_move_keeps_later_intent(true);
}
#[test]
fn earlier_monitor_refusal_keeps_later_intent() {
    earlier_move_keeps_later_intent(false);
}

#[path = "intent/move_operations.rs"]
mod move_operations;
