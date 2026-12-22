// SPDX-License-Identifier: GPL-3.0-or-later
//! The per-workspace-layouts preference: its default, runtime toggling, reload
//! and what a workspace switch restores.

use tessera_app::wiring::preferences_model;
use tessera_core::LayoutMemory;
use tessera_core::WorkspaceId;
use tessera_core::commands::Command;
use tessera_core::layout::LayoutId;
use tessera_ui::PreferencesChange;

use crate::workspace_layouts::common::*;
use crate::workspace_layouts::fixture::stored_layouts;

#[test]
fn the_preference_defaults_to_per_workspace_layouts() {
    // The key is absent: the memory is on, the runtime policy follows it, and
    // the layouts saved in the file are the ones a workspace switch restores.
    let mut fx =
        fixture("layouts:\n  - tall\n  - wide\ntessera-workspace-layouts:\n  \"1\": wide\n");
    assert!(
        fx.session
            .config()
            .preferences()
            .unwrap()
            .per_workspace_layouts
    );
    assert!(preferences_model(&fx.session).per_workspace_layouts);
    assert_eq!(
        fx.session.state().policy.layout_memory,
        LayoutMemory::PerWorkspace
    );
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SelectWorkspace(WorkspaceId::new(1)),
    );
    assert_eq!(fx.session.state().effective(None).layout(), LayoutId::Wide);
}

#[test]
fn turning_the_preference_off_keeps_one_layout_across_switches() {
    let mut fx = fixture(
        "per-workspace-layouts: false\nlayouts:\n  - tall\n  - wide\ntessera-workspace-layouts:\n  \"1\": wide\n",
    );
    assert_eq!(
        fx.session.state().policy.layout_memory,
        LayoutMemory::Global
    );
    // The entry saved in the file is not seeded, and not applied either.
    assert!(
        fx.session
            .state()
            .layouts()
            .keys()
            .all(|slot| slot.workspace.is_none())
    );
    assert_eq!(fx.session.state().effective(None).layout(), LayoutId::Tall);

    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SelectWorkspace(WorkspaceId::new(1)),
    );
    assert_eq!(fx.session.state().effective(None).layout(), LayoutId::Tall);
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Wide,
    )))
    .map(drop)
    .unwrap();
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SelectWorkspace(WorkspaceId::new(0)),
    );
    // One layout for every workspace: the choice made on workspace 1 stays.
    assert_eq!(fx.session.state().effective(None).layout(), LayoutId::Wide);
}

#[test]
fn toggling_the_preference_at_runtime_follows_the_core_policy() {
    let mut fx = fixture(
        "layouts:\n  - tall\n  - wide\n  - column\ntessera-workspace-layouts:\n  \"1\": wide\n  \"2\": maximized\n",
    );
    assert_eq!(
        fx.session.state().policy.layout_memory,
        LayoutMemory::PerWorkspace
    );
    let saved = stored_layouts(&fx);
    assert_eq!(saved.get(&1), Some(&LayoutId::Wide));

    // On -> off: the policy follows and the current layout becomes the global one.
    apply_change(
        &mut fx.session,
        PreferencesChange::SetPerWorkspaceLayouts(false),
    )
    .unwrap();
    assert_eq!(
        fx.session.state().policy.layout_memory,
        LayoutMemory::Global
    );
    assert_eq!(fx.session.state().effective(None).layout(), LayoutId::Tall);
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SelectWorkspace(WorkspaceId::new(1)),
    );
    assert_eq!(
        fx.session.state().effective(None).layout(),
        LayoutId::Tall,
        "the entry saved for workspace 1 is not restored while the memory is off"
    );
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Column,
    )))
    .map(drop)
    .unwrap();
    assert_eq!(
        stored_layouts(&fx),
        saved,
        "nothing is written to the file, nor deleted from it, while the memory is off"
    );

    // Off -> on, on workspace 1 whose saved entry is `wide`: the workspace keeps
    // the layout it shows instead of jumping to the saved entry.
    let options = fx.session.state().effective(None).options;
    apply_change(
        &mut fx.session,
        PreferencesChange::SetPerWorkspaceLayouts(true),
    )
    .unwrap();
    assert_eq!(
        fx.session.state().policy.layout_memory,
        LayoutMemory::PerWorkspace
    );
    assert_eq!(fx.session.state().workspace, WorkspaceId::new(1));
    assert_eq!(
        fx.session.state().effective(None).layout(),
        LayoutId::Column,
        "no jump"
    );
    assert_eq!(
        fx.session.state().effective(None).options,
        options,
        "no jump"
    );

    // The other workspaces were seeded from the file, and the policy is live:
    // leaving workspace 1 stashes `column`, and the target is restored.
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SelectWorkspace(WorkspaceId::new(2)),
    );
    assert_eq!(
        fx.session.state().effective(None).layout(),
        LayoutId::Maximized
    );
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SelectWorkspace(WorkspaceId::new(1)),
    );
    assert_eq!(
        fx.session.state().effective(None).layout(),
        LayoutId::Column
    );
    assert_eq!(
        stored_layouts(&fx).get(&1),
        Some(&LayoutId::Column),
        "writing resumes once the memory is on again"
    );
}

#[test]
fn reloading_the_configuration_follows_the_preference() {
    let mut fx = fixture("layouts:\n  - tall\n  - wide\n");
    assert_eq!(
        fx.session.state().policy.layout_memory,
        LayoutMemory::PerWorkspace
    );
    std::fs::write(
        &fx.config,
        "per-workspace-layouts: false\nlayouts:\n  - tall\n  - wide\n",
    )
    .unwrap();
    fx.session.handle(Input::Reload).result.unwrap();
    assert_eq!(
        fx.session.state().policy.layout_memory,
        LayoutMemory::Global
    );
    std::fs::write(&fx.config, "layouts:\n  - tall\n  - wide\n").unwrap();
    fx.session.handle(Input::Reload).result.unwrap();
    assert_eq!(
        fx.session.state().policy.layout_memory,
        LayoutMemory::PerWorkspace
    );
}

/// A reload re-reads the file, whose `layouts[0]` the projection selects; with
/// the memory on, the active workspace keeps the layout and the options it
/// shows ("keep the current layout"), as it does when the app starts.
#[test]
fn reloading_the_configuration_keeps_the_active_workspace_layout() {
    let mut fx = fixture("layouts:\n  - tall\n  - wide\n");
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
    fx.handle(tessera_app::wiring::Input::Command(
        Command::IncreaseMainPaneCount,
    ))
    .map(drop)
    .unwrap();
    let options = fx.session.state().effective(None).options;
    assert!((options.main_pane_ratio - 0.7).abs() < 1e-9);

    fx.session.handle(Input::Reload).result.unwrap();

    assert_eq!(fx.session.state().effective(None).layout(), LayoutId::Wide);
    assert_eq!(fx.session.state().effective(None).options, options);
}

/// Turning the preference on through a reload is the same transition as
/// turning it on in the window: no jump, whatever older entry the file has.
#[test]
fn an_off_to_on_reload_keeps_the_layout_on_screen() {
    let mut fx = fixture("per-workspace-layouts: false\nlayouts:\n  - tall\n  - wide\n");
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Wide,
    )))
    .map(drop)
    .unwrap();
    std::fs::write(
        &fx.config,
        "layouts:\n  - tall\n  - wide\ntessera-workspace-layouts:\n  \"0\": tall\n",
    )
    .unwrap();

    fx.session.handle(Input::Reload).result.unwrap();

    assert_eq!(
        fx.session.state().policy.layout_memory,
        LayoutMemory::PerWorkspace
    );
    assert_eq!(
        fx.session.state().effective(None).layout(),
        LayoutId::Wide,
        "no jump"
    );
    assert_eq!(
        stored_layouts(&fx).get(&0),
        Some(&LayoutId::Wide),
        "the file records the layout on screen, not the older entry"
    );
    let restarted = reopen(&fx.config, &fx.shared);
    assert_eq!(restarted.state().effective(None).layout(), LayoutId::Wide);
}

/// Turning the preference on keeps the layout on screen, so that layout is also
/// what the file holds from then on: a restart right after restores it.
#[test]
fn turning_the_preference_on_persists_the_layout_on_screen() {
    let mut fx = fixture(
        "per-workspace-layouts: false\nlayouts:\n  - tall\n  - wide\ntessera-workspace-layouts:\n  \"0\": tall\n",
    );
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Wide,
    )))
    .map(drop)
    .unwrap();
    assert_eq!(stored_layouts(&fx).get(&0), Some(&LayoutId::Tall));

    apply_change(
        &mut fx.session,
        PreferencesChange::SetPerWorkspaceLayouts(true),
    )
    .unwrap();

    assert_eq!(
        fx.session.state().effective(None).layout(),
        LayoutId::Wide,
        "no jump"
    );
    assert_eq!(stored_layouts(&fx).get(&0), Some(&LayoutId::Wide));
    let restarted = reopen(&fx.config, &fx.shared);
    assert_eq!(restarted.state().effective(None).layout(), LayoutId::Wide);
}

#[test]
fn an_out_of_range_workspace_is_ignored_and_reported() {
    let fx = fixture("per-workspace-layouts: true\ntessera-workspace-layouts:\n  \"99\": wide\n");
    // Per-workspace memory keeps a slot for the active workspace only: the
    // entry for workspace 99 is not seeded.
    assert!(
        fx.session
            .state()
            .layouts()
            .keys()
            .all(|slot| slot.workspace == Some(fx.session.state().workspace))
    );
    let report = preferences_model(&fx.session)
        .debug
        .diagnostic_summary
        .unwrap();
    assert!(
        report
            .workspace_layout_warnings
            .iter()
            .any(|warning| warning.message_id
                == tessera_i18n::ids::UI_DEBUG_WORKSPACE_INDEX_OUT_OF_RANGE
                && warning.args == [("index", "99".to_owned())])
    );
}

#[test]
fn startup_on_another_workspace_does_not_overwrite_its_saved_layout() {
    let mut inventory = snapshot();
    inventory.workspace = tessera_core::WorkspaceId::new(1);
    let fx = fixture_with(
        "per-workspace-layouts: true\ntessera-workspace-layouts:\n  \"1\": wide\n",
        Some(inventory),
    );
    assert_eq!(fx.session.state().effective(None).layout(), LayoutId::Wide);
    assert_eq!(
        fx.session.config().workspace_layouts().get(&1),
        Some(&LayoutId::Wide)
    );
}
