// SPDX-License-Identifier: GPL-3.0-or-later
//! The workspace choices of the Layouts tab applied on a switch, kept after a
//! restart, and restored when a save fails.

use tessera_core::layout::LayoutId;
use tessera_ui::preferences::PreferencesChange;

use crate::workspace_layouts::common::*;
use crate::workspace_layouts::fixture::per_output_layouts;

#[test]
fn workspace_choices_apply_on_switch_and_survive_restart() {
    use tessera_core::{WorkspaceId, commands::Command};
    let mut fx = fixture("");
    for change in [
        PreferencesChange::SetPerWorkspaceLayouts(true),
        PreferencesChange::SetWorkspaceLayout {
            workspace: 0,
            layout: LayoutId::Wide,
        },
        PreferencesChange::SetWorkspaceLayout {
            workspace: 1,
            layout: LayoutId::Maximized,
        },
    ] {
        apply_change(&mut fx.session, change).unwrap();
    }
    assert_eq!(fx.session.state().shared_layout().layout, LayoutId::Wide);
    assert_eq!(
        tessera_app::wiring::preferences_model(&fx.session).workspace_layout_rows[0].layout,
        LayoutId::Wide
    );
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SelectWorkspace(WorkspaceId::new(1)),
    );
    assert_eq!(
        fx.session.state().shared_layout().layout,
        LayoutId::Maximized
    );
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SelectWorkspace(WorkspaceId::new(0)),
    );
    assert_eq!(fx.session.state().shared_layout().layout, LayoutId::Wide);
    let restarted = reopen(&fx.config, &fx.shared);
    assert_eq!(restarted.state().shared_layout().layout, LayoutId::Wide);
    assert_eq!(
        tessera_app::wiring::preferences_model(&restarted).workspace_layout_rows[1].layout,
        LayoutId::Maximized
    );
}

#[test]
fn workspace_preference_save_failure_restores_confirmed_config_and_state() {
    let mut fx = fixture("");
    let before = fx.session.state().shared_layout().layout;
    std::fs::remove_file(&fx.config).unwrap();
    std::fs::create_dir(&fx.config).unwrap();
    let result = apply_change(
        &mut fx.session,
        PreferencesChange::SetWorkspaceLayout {
            workspace: 0,
            layout: LayoutId::Wide,
        },
    );
    assert!(result.is_err());
    assert_eq!(fx.session.state().shared_layout().layout, before);
    assert!(!fx.session.config().workspace_layouts().contains_key(&0));
}

/// With a layout for each monitor, the layout of a workspace is the one of all its monitors.
/// The main pane of each stays, and so do the layouts of the other workspaces.
#[test]
fn a_workspace_layout_edit_reaches_its_monitors_and_no_other_workspace() {
    use tessera_core::{ArrangementMode, WorkspaceId, commands::Command};
    let mut fx = fixture("");
    for command in [
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
        Command::SelectLayout(LayoutId::Wide),
        Command::SetMainPaneRatio(0.7),
    ] {
        fx.handle(Input::Command(command)).map(drop).unwrap();
    }
    let on = |fx: &Fixture, workspace| {
        fx.session
            .state()
            .workspace_layout(WorkspaceId::new(workspace))
            .map(|saved| saved.per_output)
            .unwrap_or_default()
    };
    let before = on(&fx, 0);
    let pick = |fx: &mut Fixture, workspace, layout| {
        apply_change(
            &mut fx.session,
            PreferencesChange::SetWorkspaceLayout { workspace, layout },
        )
        .unwrap();
    };
    let with = |layout| {
        let mut expected = before.clone();
        expected.values_mut().for_each(|one| one.layout = layout);
        expected
    };

    pick(&mut fx, 0, LayoutId::Grid);
    assert_eq!(per_output_layouts(fx.session.state()), with(LayoutId::Grid));

    // A workspace that was never shown takes the choice on every monitor.
    pick(&mut fx, 1, LayoutId::Column);
    assert_eq!(
        on(&fx, 0),
        with(LayoutId::Grid),
        "workspace 0 is not touched"
    );
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SelectWorkspace(WorkspaceId::new(1)),
    );
    let shown = per_output_layouts(fx.session.state());
    assert_eq!(shown.len(), 2);
    assert!(shown.values().all(|one| one.layout == LayoutId::Column));

    let restarted = reopen(&fx.config, &fx.shared);
    let kept = restarted
        .state()
        .workspace_layout(WorkspaceId::new(0))
        .expect("workspace 0 is remembered");
    assert!(
        kept.per_output
            .values()
            .all(|one| one.layout == LayoutId::Grid)
    );
}

/// While one layout covers every monitor, the hidden layouts of the monitors stay.
#[test]
fn a_workspace_layout_edit_in_the_shared_arrangement_keeps_the_monitor_layouts() {
    use tessera_core::{ArrangementMode, commands::Command};
    let mut fx = fixture("");
    for command in [
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
        Command::SelectLayout(LayoutId::Wide),
    ] {
        fx.handle(Input::Command(command)).map(drop).unwrap();
    }
    let before = per_output_layouts(fx.session.state());
    fx.handle(Input::Command(Command::SelectArrangement(
        ArrangementMode::Shared,
    )))
    .map(drop)
    .unwrap();
    apply_change(
        &mut fx.session,
        PreferencesChange::SetWorkspaceLayout {
            workspace: 0,
            layout: LayoutId::Grid,
        },
    )
    .unwrap();
    assert_eq!(fx.session.state().shared_layout().layout, LayoutId::Grid);
    fx.handle(Input::Command(Command::SelectArrangement(
        ArrangementMode::IndependentPerOutput,
    )))
    .map(drop)
    .unwrap();
    assert_eq!(per_output_layouts(fx.session.state()), before);
}

/// A monitor's layout on a workspace that is not shown is there when the workspace is, and the
/// other monitor keeps the layout of that workspace.
#[test]
fn a_monitor_layout_for_another_workspace_shows_once_the_workspace_does() {
    use tessera_core::{WorkspaceId, commands::Command};
    let mut fx = fixture("tessera-workspace-layouts:\n  \"1\": grid\n");
    apply_change(
        &mut fx.session,
        PreferencesChange::SetWorkspaceOutputLayout {
            workspace: 1,
            output: "B".to_owned(),
            layout: LayoutId::Column,
        },
    )
    .unwrap();
    let layouts = |session: &App| {
        ["A", "B"].map(|name| {
            let output = output_id(session, name);
            session.state().output_layout(output).unwrap().layout
        })
    };
    let first = layouts(&fx.session);
    assert_eq!(
        first[0], first[1],
        "the workspace on screen keeps its layout"
    );
    let mut restarted = reopen(&fx.config, &fx.shared);
    for session in [&mut fx.session, &mut restarted] {
        execute_confirmed(
            session,
            &fx.shared,
            Command::SelectWorkspace(WorkspaceId::new(1)),
        );
        assert_eq!(layouts(session), [LayoutId::Grid, LayoutId::Column]);
        execute_confirmed(
            session,
            &fx.shared,
            Command::SelectWorkspace(WorkspaceId::new(0)),
        );
    }
}

#[test]
fn assignment_preferences_apply_to_new_windows_and_stop_after_removal() {
    use tessera_backend::{BackendEvent, WindowId};
    let mut fx = fixture("");
    apply_change(
        &mut fx.session,
        PreferencesChange::SetWorkspaceAssignments(vec![assignment_row(
            "Firefox",
            &["Invoice *"],
            2,
        )]),
    )
    .unwrap();
    let mut inventory = snapshot();
    for id in [4, 5] {
        inventory
            .windows
            .push(window(id, SCREEN_A, rect(0, 0, 500, 800)));
        fx.shared.metadata.lock().unwrap().insert(
            WindowId::new(id),
            app_metadata("firefox", "Firefox", "Invoice April"),
        );
        *fx.shared.inventory.lock().unwrap() = Some(inventory.clone());
        fx.shared
            .events
            .lock()
            .unwrap()
            .push(BackendEvent::WindowAppeared(WindowId::new(id)));
        fx.session.handle(Input::Tick).result.unwrap();
        let destination = effective_workspace(fx.session.state(), WindowId::new(id));
        assert_eq!(destination, if id == 4 { 2 } else { 0 });
        if id == 4 {
            assert!(fx.shared.take().iter().any(|line| line == "workspace:4:2"));
            apply_change(
                &mut fx.session,
                PreferencesChange::SetWorkspaceAssignments(vec![]),
            )
            .unwrap();
        }
    }
    assert!(
        tessera_config::load_config(&fx.config)
            .unwrap()
            .0
            .window_workspaces()
            .is_empty()
    );
}
