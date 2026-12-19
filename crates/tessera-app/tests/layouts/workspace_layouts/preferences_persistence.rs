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

#[test]
fn a_workspace_layout_edit_preserves_its_output_overrides_and_options() {
    use tessera_core::{ArrangementMode, WorkspaceId, commands::Command};
    let mut fx = fixture("");
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    ))
    .map(drop)
    .unwrap();
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Wide,
    )))
    .map(drop)
    .unwrap();
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetMainPaneRatio(0.7),
    ))
    .map(drop)
    .unwrap();
    let overrides = per_output_layouts(fx.session.state());
    // Editing the active workspace means its shared layout, irrespective of focus.
    apply_change(
        &mut fx.session,
        PreferencesChange::SetWorkspaceLayout {
            workspace: 0,
            layout: LayoutId::Maximized,
        },
    )
    .unwrap();
    assert_eq!(
        fx.session.state().shared_layout().layout,
        LayoutId::Maximized
    );
    assert_eq!(per_output_layouts(fx.session.state()), overrides);
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SelectWorkspace(WorkspaceId::new(1)),
    );
    apply_change(
        &mut fx.session,
        PreferencesChange::SetWorkspaceLayout {
            workspace: 0,
            layout: LayoutId::Tall,
        },
    )
    .unwrap();
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SelectWorkspace(WorkspaceId::new(0)),
    );
    assert_eq!(fx.session.state().shared_layout().layout, LayoutId::Tall);
    assert_eq!(per_output_layouts(fx.session.state()), overrides);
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
