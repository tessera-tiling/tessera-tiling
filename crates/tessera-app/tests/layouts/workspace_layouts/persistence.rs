// SPDX-License-Identifier: GPL-3.0-or-later
//! What the session writes to the configuration file for the workspace
//! layouts, and what a restart reads back.

use tessera_config::load_config;
use tessera_core::WorkspaceId as CoreWorkspaceId;
use tessera_core::commands::Command;
use tessera_core::layout::LayoutId;
use tessera_ui::PreferencesChange;

use crate::workspace_layouts::common::*;
use crate::workspace_layouts::fixture::{
    PER_WORKSPACE, SHARED_CYCLE, per_output_layouts, saved_ratio,
};

#[test]
fn a_layout_chosen_on_workspace_one_survives_a_restart() {
    let mut fx = fixture(PER_WORKSPACE);
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SelectWorkspace(CoreWorkspaceId::new(1)),
    );
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Wide,
    )))
    .map(drop)
    .unwrap();
    fx.write_scheduled_save();
    let (reloaded, diagnostics) = load_config(&fx.config).unwrap();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(reloaded.workspace_layouts().get(&1), Some(&LayoutId::Wide));
}

#[test]
fn switching_workspace_stashes_the_layout_through_the_reducer() {
    let mut fx = fixture(PER_WORKSPACE);
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Wide,
    )))
    .map(drop)
    .unwrap();
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SelectWorkspace(CoreWorkspaceId::new(1)),
    );
    assert_eq!(
        fx.session
            .state()
            .workspace_layout(CoreWorkspaceId::new(0))
            .unwrap()
            .shared
            .layout,
        LayoutId::Wide,
    );
    fx.write_scheduled_save();
    let (reloaded, _) = load_config(&fx.config).unwrap();
    assert_eq!(reloaded.workspace_layouts().get(&0), Some(&LayoutId::Wide));
}

#[test]
fn ratio_and_count_of_a_non_active_workspace_survive_a_restart() {
    let mut fx = fixture(PER_WORKSPACE);
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SelectWorkspace(CoreWorkspaceId::new(1)),
    );
    // A layout switch resets the ratio, so the options are set afterwards.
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
    assert_eq!(
        fx.session.state().effective(None).options.main_pane_ratio,
        0.7
    );
    fx.write_scheduled_save();
    let on_disk = std::fs::read_to_string(&fx.config).unwrap();
    assert!(on_disk.contains("main-pane-ratio"), "{on_disk}");
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SelectWorkspace(CoreWorkspaceId::new(0)),
    );
    fx.write_scheduled_save();

    let (saved, diagnostics) = load_config(&fx.config).unwrap();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let entry = &saved.workspace_layout_entries()[&1];
    assert_eq!(entry.layout, LayoutId::Wide);
    assert_eq!(entry.main_pane_ratio, Some(0.7));
    assert_eq!(entry.main_pane_count, Some(2));

    let mut restarted = reopen(&fx.config, &fx.shared);
    let remembered = restarted
        .state()
        .workspace_layout(CoreWorkspaceId::new(1))
        .expect("workspace 1 is remembered after the restart")
        .shared;
    assert_eq!(remembered.layout, LayoutId::Wide);
    assert_eq!(remembered.options.main_pane_ratio, 0.7);
    assert_eq!(remembered.options.main_pane_count, 2);

    execute_confirmed(
        &mut restarted,
        &fx.shared,
        Command::SelectWorkspace(CoreWorkspaceId::new(1)),
    );
    assert_eq!(restarted.state().effective(None).layout(), LayoutId::Wide);
    assert_eq!(
        restarted.state().effective(None).options.main_pane_ratio,
        0.7
    );
    assert_eq!(restarted.state().effective(None).options.main_pane_count, 2);
}

#[test]
fn per_output_layouts_of_a_workspace_survive_a_restart() {
    use tessera_backend::WindowId;
    use tessera_core::WorkspaceId;
    use tessera_core::model::ArrangementMode;

    // Window 1 (output A) and window 3 (output B) live on workspace 1.
    let mut inventory = snapshot();
    for info in &mut inventory.windows {
        if info.window != WindowId::new(2) {
            info.membership = WorkspaceId::new(1).into();
        }
    }
    let mut fx = fixture_with(
        "per-workspace-layouts: true\nlayouts:\n  - tall\n  - wide\n  - column\n",
        Some(inventory),
    );
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SelectArrangement(ArrangementMode::IndependentPerOutput),
    ))
    .map(drop)
    .unwrap();
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SelectWorkspace(CoreWorkspaceId::new(1)),
    );
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SetActiveWindow(Some(WindowId::new(1))),
    );
    // A layout switch resets the ratio, so the options are set afterwards.
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Column,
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
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SetActiveWindow(Some(WindowId::new(3))),
    );
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Wide,
    )))
    .map(drop)
    .unwrap();
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetMainPaneRatio(0.3),
    ))
    .map(drop)
    .unwrap();
    let a = output_id(&fx.session, "A");
    let b = output_id(&fx.session, "B");
    let before = per_output_layouts(fx.session.state());
    assert_eq!(before[&a].layout, LayoutId::Column);
    assert_eq!(before[&a].options.main_pane_ratio, 0.7);
    assert_eq!(before[&a].options.main_pane_count, 2);
    assert_eq!(before[&b].layout, LayoutId::Wide);
    assert_eq!(before[&b].options.main_pane_ratio, 0.3);
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SelectWorkspace(CoreWorkspaceId::new(0)),
    );
    fx.write_scheduled_save();

    let (saved, diagnostics) = load_config(&fx.config).unwrap();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    let stored = saved.workspace_output_layout_entries(1);
    assert_eq!(stored["port-a"].layout, LayoutId::Column);
    assert_eq!(stored["port-a"].main_pane_ratio, Some(0.7));
    assert_eq!(stored["port-a"].main_pane_count, Some(2));
    assert_eq!(stored["port-b"].layout, LayoutId::Wide);
    assert_eq!(stored["port-b"].main_pane_ratio, Some(0.3));

    let mut restarted = reopen(&fx.config, &fx.shared);
    let a = output_id(&restarted, "A");
    let b = output_id(&restarted, "B");
    let remembered = restarted
        .state()
        .workspace_layout(CoreWorkspaceId::new(1))
        .expect("workspace 1 is remembered after the restart")
        .per_output
        .clone();
    assert_eq!(remembered[&a], before[&a]);
    assert_eq!(remembered[&b], before[&b]);

    execute_confirmed(
        &mut restarted,
        &fx.shared,
        Command::SelectWorkspace(CoreWorkspaceId::new(1)),
    );
    let after = per_output_layouts(restarted.state());
    assert_eq!(after[&a], before[&a]);
    assert_eq!(after[&b], before[&b]);
}

#[test]
fn options_of_the_active_workspace_are_applied_on_start() {
    let mut fx = fixture(PER_WORKSPACE);
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetMainPaneRatio(0.65),
    ))
    .map(drop)
    .unwrap();
    fx.write_scheduled_save();
    let restarted = reopen(&fx.config, &fx.shared);
    assert_eq!(
        restarted.state().effective(None).options.main_pane_ratio,
        0.65
    );
}

/// A compositor script that connects after the daemon leaves the start without workspaces.
#[test]
fn options_of_the_active_workspace_are_applied_once_the_workspaces_are_known() {
    let mut fx = fixture(PER_WORKSPACE);
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetMainPaneRatio(0.65),
    ))
    .map(drop)
    .unwrap();
    fx.write_scheduled_save();
    let mut without_workspaces = snapshot();
    without_workspaces.workspaces.clear();
    *fx.shared.inventory.lock().unwrap() = Some(without_workspaces);
    let mut restarted = reopen(&fx.config, &fx.shared);
    assert_ne!(
        restarted.state().effective(None).options.main_pane_ratio,
        0.65
    );

    *fx.shared.inventory.lock().unwrap() = Some(snapshot());
    restarted
        .handle(tessera_app::wiring::Input::Tick)
        .result
        .unwrap();
    assert_eq!(
        restarted.state().effective(None).options.main_pane_ratio,
        0.65
    );
}

#[test]
fn a_workspace_set_back_to_the_default_ratio_keeps_it_after_a_restart() {
    let mut fx = fixture(PER_WORKSPACE);
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SelectWorkspace(CoreWorkspaceId::new(1)),
    );
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetMainPaneRatio(0.6),
    ))
    .map(drop)
    .unwrap();
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetMainPaneRatio(0.5),
    ))
    .map(drop)
    .unwrap();
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SelectWorkspace(CoreWorkspaceId::new(0)),
    );
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetMainPaneRatio(0.7),
    ))
    .map(drop)
    .unwrap();
    fx.write_scheduled_save();

    let mut restarted = reopen(&fx.config, &fx.shared);
    assert_eq!(
        restarted.state().effective(None).options.main_pane_ratio,
        0.7
    );
    execute_confirmed(
        &mut restarted,
        &fx.shared,
        Command::SelectWorkspace(CoreWorkspaceId::new(1)),
    );
    assert_eq!(
        restarted.state().effective(None).options.main_pane_ratio,
        0.5
    );
}

/// A stored entry without options means the defaults, whatever the active
/// workspace happens to use when the entries are read.
#[test]
fn an_entry_without_options_seeds_the_defaults_not_the_current_options() {
    let mut fx = fixture(
        "per-workspace-layouts: true\nlayouts:\n  - tall\n  - wide\ntessera-workspace-layouts:\n  \"1\": wide\n",
    );
    fx.handle(tessera_app::wiring::Input::Command(
        Command::SetMainPaneRatio(0.7),
    ))
    .map(drop)
    .unwrap();
    fx.session.seed_workspace_layouts().unwrap();
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SelectWorkspace(CoreWorkspaceId::new(1)),
    );
    assert_eq!(fx.session.state().effective(None).layout(), LayoutId::Wide);
    assert_eq!(
        fx.session.state().effective(None).options.main_pane_ratio,
        0.5
    );
}

#[test]
fn with_the_flag_off_workspace_layouts_are_not_written() {
    let mut fx = fixture(&format!("per-workspace-layouts: false\n{CONFIG}"));
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SelectWorkspace(CoreWorkspaceId::new(1)),
    );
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
    execute_confirmed(
        &mut fx.session,
        &fx.shared,
        Command::SelectWorkspace(CoreWorkspaceId::new(0)),
    );

    let on_disk = std::fs::read_to_string(&fx.config).unwrap();
    assert!(!on_disk.contains("tessera-workspace-layouts"), "{on_disk}");
    let (reloaded, _) = load_config(&fx.config).unwrap();
    assert!(reloaded.workspace_layout_entries().is_empty());
}

#[test]
fn with_the_preference_off_workspace_layouts_are_never_written_or_deleted() {
    // The key is already in the file, and so is an entry the session could
    // rewrite or drop: a switch, a layout change and an option change must
    // leave the file as it was, byte for byte.
    let mut fx = fixture(
        "per-workspace-layouts: false\nlayouts:\n  - tall\n  - wide\n  - column\ntessera-workspace-layouts:\n  \"1\": wide\n  \"2\":\n    layout: column\n    main-pane-ratio: 0.7\n",
    );
    let before = std::fs::read(&fx.config).unwrap();
    for command in [
        Command::SelectWorkspace(CoreWorkspaceId::new(1)),
        Command::SelectLayout(LayoutId::Column),
        Command::SetMainPaneRatio(0.6),
        Command::IncreaseMainPaneCount,
        Command::SelectWorkspace(CoreWorkspaceId::new(2)),
        Command::SetWorkspaceLayout {
            workspace: CoreWorkspaceId::new(2),
            layout: LayoutId::Tall,
        },
        Command::CycleLayout { forward: true },
        Command::SelectWorkspace(CoreWorkspaceId::new(0)),
    ] {
        fx.handle(tessera_app::wiring::Input::Command(command))
            .map(drop)
            .unwrap();
        assert_eq!(
            std::fs::read(&fx.config).unwrap(),
            before,
            "the configuration file changed while the preference is off"
        );
    }
}

#[test]
fn a_direct_workspace_layout_change_is_not_written_while_the_preference_is_off() {
    // The preferences window disables the per-workspace dropdowns while the
    // preference is off, but a change applied directly still reaches the
    // session. It must neither add an entry, rewrite one nor reserialize the
    // file.
    let mut fx = fixture(
        "per-workspace-layouts: false\nlayouts:\n  - tall\n  - wide\n  - column\ntessera-workspace-layouts:\n  \"1\": wide\n  \"2\":\n    layout: column\n    main-pane-ratio: 0.7\n",
    );
    let before = std::fs::read_to_string(&fx.config).unwrap();

    for (workspace, layout) in [
        (0, LayoutId::Column),
        (1, LayoutId::Tall),
        (2, LayoutId::Wide),
    ] {
        apply_change(
            &mut fx.session,
            PreferencesChange::SetWorkspaceLayout { workspace, layout },
        )
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(&fx.config).unwrap(),
            before,
            "workspace {workspace}: the configuration file changed while the preference is off"
        );
    }
}

/// Key repeat on ExpandMain (or a mouse drag) writes the file once, after
/// the changes stop for the save delay, not once per change; the session's
/// deadline wakes the loop for it.
#[cfg(unix)] // The inode identifies a second atomic replacement.
#[test]
fn rapid_layout_changes_are_written_once_after_the_save_delay() {
    use std::os::unix::fs::MetadataExt;
    let mut fx = fixture(PER_WORKSPACE);
    let clock = fx.manual_clock();
    let before = std::fs::read_to_string(&fx.config).unwrap();
    for _ in 0..10 {
        fx.handle(tessera_app::wiring::Input::Command(Command::ExpandMain))
            .map(drop)
            .unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(&fx.config).unwrap(),
        before,
        "a change was written at once"
    );
    let due = fx.session.next_deadline().expect("the save is a deadline");
    assert!(due <= std::time::Instant::now() + std::time::Duration::from_secs(1));

    clock.advance(std::time::Duration::from_millis(500));
    fx.tick();
    let ratio = fx.session.state().effective(None).options.main_pane_ratio;
    assert_eq!(saved_ratio(&fx.config), Some(ratio));
    let written = std::fs::metadata(&fx.config).unwrap().ino();

    clock.advance(std::time::Duration::from_secs(1));
    fx.tick();
    assert_eq!(
        std::fs::metadata(&fx.config).unwrap().ino(),
        written,
        "the file was written again with nothing pending"
    );
}

/// A change still waiting for the save delay is written on shutdown.
#[test]
fn shutdown_writes_a_pending_change() {
    let mut fx = fixture(PER_WORKSPACE);
    let _clock = fx.manual_clock();
    fx.handle(tessera_app::wiring::Input::Command(Command::ExpandMain))
        .map(drop)
        .unwrap();
    let ratio = fx.session.state().effective(None).options.main_pane_ratio;

    fx.handle(Input::Shutdown).unwrap();
    assert_eq!(saved_ratio(&fx.config), Some(ratio));
}

/// A change still waiting for the save delay is written before a reload
/// reads the file, so the reload does not bring back the older entry.
#[test]
fn a_reload_writes_a_pending_change_first() {
    let mut fx = fixture(PER_WORKSPACE);
    let _clock = fx.manual_clock();
    fx.handle(tessera_app::wiring::Input::Command(Command::ExpandMain))
        .map(drop)
        .unwrap();
    let ratio = fx.session.state().effective(None).options.main_pane_ratio;

    fx.handle(Input::Reload).unwrap();
    assert_eq!(saved_ratio(&fx.config), Some(ratio));
    assert_eq!(
        fx.session.state().effective(None).options.main_pane_ratio,
        ratio
    );
}

/// A mistake in the file refuses the save of a new size. The user corrects the file, and
/// "Refresh diagnostics" takes the correction without the loss of the size.
#[test]
fn a_reload_of_a_corrected_file_keeps_a_size_whose_save_failed() {
    let mut fx = fixture(PER_WORKSPACE);
    let clock = fx.manual_clock();
    let text = std::fs::read_to_string(&fx.config).unwrap();
    std::fs::write(&fx.config, "layouts: [tall\n").unwrap();
    fx.handle(Input::Command(Command::ExpandMain))
        .map(drop)
        .unwrap();
    let ratio = fx.session.state().effective(None).options.main_pane_ratio;
    clock.advance(std::time::Duration::from_millis(500));
    fx.tick();
    let failure = |fx: &Fixture| {
        tessera_app::wiring::preferences_model(&fx.session)
            .debug
            .last_write_failure
    };
    assert!(failure(&fx).is_some(), "the save is refused");

    std::fs::write(&fx.config, format!("{text}window-margin-size: 17\n")).unwrap();
    apply_change(&mut fx.session, PreferencesChange::ReloadConfiguration).unwrap();

    assert_eq!(
        fx.session.state().effective(None).options.main_pane_ratio,
        ratio,
        "the size on the screen"
    );
    assert_eq!(saved_ratio(&fx.config), Some(ratio), "the size in the file");
    assert_eq!(fx.session.config().window_margin_size, 17);
    assert_eq!(failure(&fx), None);
}

/// The relaunch leaves the loop without the shutdown, so it writes a change
/// still waiting for the save delay itself.
#[cfg(not(target_os = "macos"))]
#[test]
fn a_relaunch_writes_a_pending_change() {
    let mut fx = fixture(PER_WORKSPACE);
    let _clock = fx.manual_clock();
    fx.handle(tessera_app::wiring::Input::Command(Command::ExpandMain))
        .map(drop)
        .unwrap();
    let ratio = fx.session.state().effective(None).options.main_pane_ratio;

    fx.handle(tessera_app::wiring::Input::Command(Command::Relaunch))
        .map(drop)
        .unwrap();
    assert!(fx.session.relaunch_requested());
    assert_eq!(saved_ratio(&fx.config), Some(ratio));
}

#[test]
fn using_a_layout_keeps_the_cycle_order() {
    let mut fx = fixture(SHARED_CYCLE);
    apply_change(
        &mut fx.session,
        PreferencesChange::SelectLayout(LayoutId::Wide),
    )
    .unwrap();

    let (saved, diagnostics) = load_config(&fx.config).unwrap();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(
        saved.layouts,
        [LayoutId::Tall, LayoutId::Wide, LayoutId::Grid],
        "selecting a layout must not reorder the cycle"
    );
    assert_eq!(saved.active_layout(), Some(LayoutId::Wide));
}

#[test]
fn the_layout_in_use_is_restored_on_launch() {
    let mut fx = fixture(SHARED_CYCLE);
    apply_change(
        &mut fx.session,
        PreferencesChange::SelectLayout(LayoutId::Wide),
    )
    .unwrap();

    let restarted = reopen(&fx.config, &fx.shared);
    assert_eq!(restarted.state().effective(None).layout(), LayoutId::Wide);
    assert_eq!(
        restarted.config().layouts,
        [LayoutId::Tall, LayoutId::Wide, LayoutId::Grid]
    );
}

#[test]
fn a_layout_in_use_outside_the_cycle_is_restored_and_leaves_the_cycle_alone() {
    // Per-workspace memory would restore the layout through its own record;
    // with it off, `active-layout` is the only thing that carries it.
    let mut fx = fixture(&format!("{SHARED_CYCLE}per-workspace-layouts: false\n"));
    apply_change(
        &mut fx.session,
        PreferencesChange::SelectLayout(LayoutId::Maximized),
    )
    .unwrap();

    let restarted = reopen(&fx.config, &fx.shared);
    assert_eq!(
        restarted.state().effective(None).layout(),
        LayoutId::Maximized
    );
    assert_eq!(
        restarted.config().layouts,
        [LayoutId::Tall, LayoutId::Wide, LayoutId::Grid],
        "using a layout outside the cycle must not add it to the cycle"
    );
}

#[test]
fn an_unknown_layout_key_starts_on_the_first_of_the_cycle() {
    let fx = fixture(&format!("{SHARED_CYCLE}active-layout: from-the-future\n"));
    let restarted = reopen(&fx.config, &fx.shared);
    assert_eq!(restarted.state().effective(None).layout(), LayoutId::Tall);
}

#[test]
fn the_initial_layout_is_set_separately() {
    let mut fx = fixture(SHARED_CYCLE);
    apply_change(
        &mut fx.session,
        PreferencesChange::SelectLayout(LayoutId::Wide),
    )
    .unwrap();
    apply_change(
        &mut fx.session,
        PreferencesChange::SetLayoutCycle(vec![LayoutId::Grid, LayoutId::Tall, LayoutId::Wide]),
    )
    .unwrap();

    let (saved, _) = load_config(&fx.config).unwrap();
    assert_eq!(
        saved.layouts,
        [LayoutId::Grid, LayoutId::Tall, LayoutId::Wide],
        "SetLayoutCycle is the only change that reorders the cycle"
    );
    assert_eq!(saved.active_layout(), Some(LayoutId::Wide));
}

#[test]
fn a_layout_set_for_another_area_and_monitor_survives_a_save() {
    let mut fx = fixture(PER_WORKSPACE);
    // The area is not the active one (0) and the monitor is one of the test session.
    apply_change(
        &mut fx.session,
        PreferencesChange::SetWorkspaceOutputLayout {
            workspace: 1,
            output: "B".to_owned(),
            layout: LayoutId::Column,
        },
    )
    .unwrap();
    // A layout change on the active area forces the memory to be written.
    fx.handle(tessera_app::wiring::Input::Command(Command::SelectLayout(
        LayoutId::Wide,
    )))
    .map(drop)
    .unwrap();
    fx.write_scheduled_save();
    let (reloaded, diagnostics) = load_config(&fx.config).unwrap();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert_eq!(
        reloaded.workspace_output_layout_entries(1)["port-b"].layout,
        LayoutId::Column
    );
}

#[test]
fn a_monitor_pick_equal_to_the_layout_in_use_is_saved_over_the_old_one() {
    let mut fx = fixture(&format!(
        "{PER_WORKSPACE}active-layout: wide\ntessera-workspace-layouts:\n  \"0\":\n    layout: tall\n    outputs:\n      A: grid\n      B: tall\ntessera-output-layouts:\n  A: grid\n  B: tall\n"
    ));
    apply_change(
        &mut fx.session,
        PreferencesChange::SetWorkspaceOutputLayout {
            workspace: 0,
            output: "B".to_owned(),
            layout: LayoutId::Wide,
        },
    )
    .unwrap();
    fx.write_scheduled_save();
    let (reloaded, _) = load_config(&fx.config).unwrap();
    let saved = reloaded.workspace_output_layout_entries(0);
    assert_eq!(saved["port-b"].layout, LayoutId::Wide, "{saved:?}");
    assert_eq!(saved["port-a"].layout, LayoutId::Grid, "{saved:?}");
}
