// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::preferences::edit::ControlId;

#[test]
fn test_shortcuts_are_editable_in_this_release() {
    let rows = describe_shortcuts(&english());

    assert!(!rows.is_empty(), "no shortcut rows described");
    for row in &rows {
        assert_eq!(
            row.destination,
            AdjustmentDestination::SavedInConfiguration,
            "{} must be saved in configuration",
            row.label
        );
        assert!(!row.label.trim().is_empty());
        assert!(!row.accelerator.trim().is_empty());
        assert!(
            row.unavailable_reason.is_empty(),
            "{} must not have an unavailable reason",
            row.label
        );
    }
}

/// The second group holds both drag switches.
#[test]
fn test_the_second_mouse_group_holds_both_drag_switches() {
    let groups = describe_mouse_controls_for(&english(), true);

    let keys: Vec<_> = groups[1]
        .controls
        .iter()
        .map(|control| control.key)
        .collect();
    assert_eq!(
        keys,
        [ControlId::MouseSwapsWindows, ControlId::MouseResizesWindows]
    );
}

#[test]
fn test_mouse_controls_keep_their_keys_in_both_locales() {
    let en = describe_mouse_controls_for(&english(), true);
    let pt = describe_mouse_controls_for(&portuguese(), true);

    assert_eq!(en.len(), pt.len());
    for (group, localized) in en.iter().zip(pt.iter()) {
        assert_eq!(group.group_id, localized.group_id);
        for (control, translated) in group.controls.iter().zip(localized.controls.iter()) {
            assert_eq!(control.key, translated.key);
        }
    }
}

#[test]
fn test_section_summary_renders_a_destination_badge() {
    let localizer = english();
    let summary = SectionSummary::new(
        "general.margins",
        localizer.text("ui-label-window-margins"),
        AdjustmentDestination::SavedInConfiguration,
        localizer.text("ui-destination-saved-hint"),
    );

    assert_eq!(
        summary.destination,
        AdjustmentDestination::SavedInConfiguration
    );
    assert!(!summary.badge(&localizer).trim().is_empty());
    assert!(!summary.badge(&localizer).contains("ui-"));
    assert!(!summary.hint(&localizer).contains("ui-"));
}

#[test]
fn a_session_only_group_says_so_in_its_heading() {
    let localizer = english();
    let title =
        destination_group_title("Main pane", AdjustmentDestination::SessionOnly, &localizer);

    assert!(title.contains("Main pane"), "{title}");
    assert!(
        title.contains(&AdjustmentDestination::SessionOnly.badge(&localizer)),
        "{title}"
    );
}

#[test]
fn the_group_heading_carries_the_badge_in_every_locale() {
    for locale in tessera_i18n::shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let title = destination_group_title("X", AdjustmentDestination::SessionOnly, &localizer);
        assert!(
            title.contains(&AdjustmentDestination::SessionOnly.badge(&localizer)),
            "{locale}: {title}"
        );
    }
}

#[test]
fn a_refusal_is_shown_under_the_control_and_a_write_failure_is_not() {
    let rejected = ChangeFailure::Rejected("too small".to_owned());
    let not_saved = ChangeFailure::NotSaved {
        message: "could not save".to_owned(),
        detail: "/home/u/.config/tessera/config.yaml: Permission denied".to_owned(),
    };

    assert_eq!(rejected.rejection(), Some("too small"));
    assert!(!rejected.is_not_saved());
    assert_eq!(not_saved.rejection(), None);
    assert!(not_saved.is_not_saved());
    assert_eq!(not_saved.message(), "could not save");
}

#[test]
fn a_collision_is_carried_by_the_row_of_its_action() {
    let rows = with_collision(ShortcutAction::CycleLayoutForward);
    for row in &rows {
        let expected =
            (row.action == ShortcutAction::CycleLayoutForward).then(|| "GNOME Shell".to_owned());
        assert_eq!(row.conflict, expected, "{}", row.label);
    }
}

#[test]
fn the_conflicts_filter_lists_only_colliding_rows() {
    let rows = with_collision(ShortcutAction::CycleLayoutForward);
    let hits = filter_shortcuts(&rows, ShortcutFilter::Conflicts, "");
    assert_eq!(hits.len(), 1);
    assert_eq!(rows[hits[0]].action, ShortcutAction::CycleLayoutForward);

    let all = filter_shortcuts(&rows, ShortcutFilter::All, "");
    assert_eq!(all, (0..rows.len()).collect::<Vec<_>>());

    let layouts = filter_shortcuts(&rows, ShortcutFilter::Subject(ShortcutSubject::Layouts), "");
    assert!(
        layouts
            .iter()
            .all(|&i| ShortcutSubject::of(rows[i].action) == ShortcutSubject::Layouts)
    );
    assert!(!layouts.is_empty());
}

#[test]
fn the_query_ignores_accents() {
    let mut rows = describe_shortcuts(&portuguese());
    rows.truncate(1);
    rows[0].label = "Alternar disposição".into();
    assert_eq!(
        filter_shortcuts(&rows, ShortcutFilter::All, "DISPOSICAO"),
        vec![0]
    );
    assert!(filter_shortcuts(&rows, ShortcutFilter::All, "zzz").is_empty());
}

/// The commands the page does not list keep working from the configuration
/// file without a row, and the rows sit in their groups in the page order.
#[test]
fn hidden_commands_have_no_row_and_the_groups_come_in_the_page_order() {
    let rows = describe_command_shortcuts(&english(), &PreferencesModel::new(&english()));
    let commands: Vec<&str> = rows.iter().map(|row| row.command.as_str()).collect();
    for hidden in [
        "toggle-sticky",
        "toggle-new-windows-to-main",
        "increase-window-max-count",
        "decrease-window-max-count",
        "command1",
        "command4",
    ] {
        assert!(!commands.contains(&hidden), "{hidden} has a row");
    }
    let subjects: Vec<ShortcutSubject> = rows.iter().map(|row| row.subject).collect();
    let mut grouped = subjects.clone();
    grouped.sort_by_key(|subject| ShortcutSubject::ORDER.iter().position(|s| s == subject));
    assert_eq!(subjects, grouped);
}

#[test]
fn the_main_pane_and_session_commands_sit_in_their_groups() {
    for id in [
        "shrink-main",
        "expand-main",
        "increase-main",
        "decrease-main",
        "select-maximized-layout",
    ] {
        assert_eq!(
            ShortcutSubject::of_command(id),
            Some(ShortcutSubject::Layouts),
            "{id}"
        );
    }
    for id in [
        "toggle-tiling",
        "enable-tiling",
        "disable-tiling",
        "reevaluate-windows",
        "restore-window-positions",
        "toggle-focus-follows-mouse",
        "relaunch-controller",
    ] {
        assert_eq!(
            ShortcutSubject::of_command(id),
            Some(ShortcutSubject::Session),
            "{id}"
        );
    }
    assert_eq!(
        ShortcutSubject::of_command("focus-cw"),
        Some(ShortcutSubject::Windows)
    );
}

#[test]
fn the_main_rows_come_in_order() {
    let rows = describe_command_shortcuts(&english(), &PreferencesModel::new(&english()));
    let main: Vec<&str> = filter_command_shortcuts(&rows, ShortcutFilter::Primary, "")
        .into_iter()
        .map(|index| rows[index].command.as_str())
        .collect();
    assert_eq!(
        main,
        [
            "cycle-layout",
            "cycle-layout-backward",
            "toggle-float",
            "focus-main",
            "swap-cw",
            "toggle-tiling",
        ]
    );
}

/// The four "use <layout>" commands sit
/// in the Layouts group between the layout cycle and "show the current
/// layout", each under its own catalog name.
#[test]
fn the_layout_selection_commands_follow_the_layout_cycle() {
    let localizer = english();
    let rows = describe_command_shortcuts(&localizer, &PreferencesModel::new(&localizer));
    let layouts: Vec<(&str, &str)> = rows
        .iter()
        .filter(|row| row.subject == ShortcutSubject::Layouts)
        .map(|row| (row.command.as_str(), row.label.as_str()))
        .take(7)
        .collect();
    let commands: Vec<&str> = layouts.iter().map(|(command, _)| *command).collect();
    assert_eq!(
        commands,
        [
            "cycle-layout",
            "cycle-layout-backward",
            "select-tall-layout",
            "select-wide-layout",
            "select-maximized-layout",
            "select-column-layout",
            "display-current-layout",
        ]
    );
    for (command, label) in &layouts[2..6] {
        let key = format!("ui-command-{command}");
        assert_eq!(*label, localizer.text(&key), "{command}");
    }
}

#[test]
fn the_six_configurable_actions_are_the_primary_rows() {
    let rows = describe_command_shortcuts(&english(), &PreferencesModel::new(&english()));
    assert_eq!(rows.iter().filter(|row| row.primary).count(), 6);
}

#[test]
fn without_areas_the_area_shortcuts_are_left_out() {
    let mut model = PreferencesModel::new(&english());
    let before = describe_command_shortcuts(&english(), &model);
    assert!(
        before
            .iter()
            .any(|row| row.subject == ShortcutSubject::Areas)
    );
    model
        .general
        .unavailable
        .insert("workspaces.assignments".into(), String::new());
    let after = describe_command_shortcuts(&english(), &model);
    assert!(
        !after
            .iter()
            .any(|row| row.subject == ShortcutSubject::Areas)
    );
}

#[test]
fn a_query_ignores_the_filter() {
    let rows = describe_command_shortcuts(&english(), &PreferencesModel::new(&english()));
    assert_eq!(
        filter_command_shortcuts(&rows, ShortcutFilter::Primary, "").len(),
        6
    );
    let (position, label) = rows
        .iter()
        .enumerate()
        .find(|(_, row)| row.command == "throw-space-10")
        .map(|(position, row)| (position, row.label.clone()))
        .expect("the throw-space-10 row");
    assert!(filter_command_shortcuts(&rows, ShortcutFilter::Primary, &label).contains(&position));
}

#[test]
fn a_collision_reaches_the_row_of_its_command() {
    let mut model = PreferencesModel::new(&english());
    model.shortcuts.collisions.push(ShortcutCollisionRow {
        command: ShortcutAction::FocusMain.action_id().into(),
        accelerator: "<Control><Alt>Return".into(),
        owner: "GNOME Shell".into(),
    });
    let rows = describe_command_shortcuts(&english(), &model);
    let position = rows
        .iter()
        .position(|row| row.command == ShortcutAction::FocusMain.action_id())
        .expect("the focus-main row");
    assert_eq!(rows[position].conflict, Some("GNOME Shell".into()));
    assert_eq!(
        filter_command_shortcuts(&rows, ShortcutFilter::Conflicts, ""),
        vec![position]
    );
}

#[test]
fn a_collision_on_a_command_that_is_not_main_reaches_its_row() {
    let mut model = PreferencesModel::new(&english());
    model.shortcuts.collisions.push(ShortcutCollisionRow {
        command: "focus-cw".into(),
        accelerator: "<Alt>k".into(),
        owner: "GNOME Shell".into(),
    });
    let rows = describe_command_shortcuts(&english(), &model);
    let conflicts: Vec<&str> = filter_command_shortcuts(&rows, ShortcutFilter::Conflicts, "")
        .into_iter()
        .map(|index| rows[index].command.as_str())
        .collect();
    assert_eq!(conflicts, ["focus-cw"]);
    assert_eq!(
        rows.iter()
            .find(|row| row.command == "focus-cw")
            .unwrap()
            .conflict,
        Some("GNOME Shell".into())
    );
}

/// A command without a row can still collide: the collision shows on the
/// rows that hold the same combination, never disappears with its command.
#[test]
fn a_collision_of_a_command_without_a_row_shows_on_the_row_with_its_combination() {
    let mut model = PreferencesModel::new(&english());
    let held = model.shortcuts.command_accelerators["focus-cw"].clone();
    assert!(!held.is_empty(), "focus-cw has a default combination");
    model
        .shortcuts
        .command_accelerators
        .insert("toggle-sticky".into(), held.clone());
    model.shortcuts.collisions.push(ShortcutCollisionRow {
        command: "toggle-sticky".into(),
        accelerator: held,
        owner: "bound to more than one Tessera action".into(),
    });
    let rows = describe_command_shortcuts(&english(), &model);
    let conflicts: Vec<&str> = filter_command_shortcuts(&rows, ShortcutFilter::Conflicts, "")
        .into_iter()
        .map(|index| rows[index].command.as_str())
        .collect();
    assert_eq!(conflicts, ["focus-cw"]);
}

#[test]
fn the_conflicts_caption_has_no_number_without_conflicts() {
    assert_eq!(
        ShortcutFilter::Conflicts.caption(&portuguese(), 0),
        "Conflitos"
    );
    assert_eq!(
        ShortcutFilter::Conflicts.caption(&english(), 0),
        "Conflicts"
    );
    assert!(
        ShortcutFilter::Conflicts
            .caption(&portuguese(), 2)
            .contains('2')
    );
}

#[test]
fn a_modifier_group_is_checked_before_it_is_sent() {
    use tessera_ui::preferences::{
        ModifierGroupError as E, ShortcutsPaneModel, modifier_group_error,
    };
    let names =
        |list: &[&str]| -> Vec<String> { list.iter().map(|name| (*name).to_owned()).collect() };
    let mut model = ShortcutsPaneModel {
        modifier_groups: [
            Some(names(&["option", "shift"])),
            Some(names(&["option", "shift", "control"])),
            None,
            None,
        ],
        modifier_group_uses: [23, 25, 0, 0],
        ..ShortcutsPaneModel::default()
    };

    assert_eq!(modifier_group_error(&model, 1, &[]), Some(E::Empty));
    assert_eq!(
        modifier_group_error(&model, 3, &[]),
        None,
        "an unused third group may be cleared"
    );
    model.modifier_groups[2] = Some(names(&["command"]));
    model.modifier_group_uses[2] = 3;
    assert_eq!(modifier_group_error(&model, 3, &[]), Some(E::InUse(3)));
    assert_eq!(
        modifier_group_error(&model, 1, &names(&["shift"])),
        Some(E::ShiftOnly)
    );
    assert_eq!(
        modifier_group_error(&model, 1, &names(&["hyper"])),
        Some(E::UnknownModifier("hyper".into()))
    );
    assert_eq!(
        modifier_group_error(&model, 1, &names(&["option", "command"])),
        None
    );
}

#[test]
fn shortcuts_panel_session_row() {
    let rows = describe_command_shortcuts(&english(), &PreferencesModel::new(&english()));
    let row = rows
        .iter()
        .find(|r| r.command == "show-shortcuts")
        .expect("panel command");
    assert_eq!(
        ShortcutSubject::of_command(&row.command),
        Some(ShortcutSubject::Session)
    );
    assert!(row.accelerator.ends_with('/') || row.accelerator.ends_with("slash"));
}

#[test]
fn shortcuts_panel_tracks_bindings_and_session() {
    use tessera_ui::panel::Panel;
    let l = english();
    let mut model = PreferencesModel::new(&l);
    let panel = Panel::build(&model, &l, 1, 0, "tall", [0, 0, 0]);
    assert!(panel.bands.iter().any(|b| b.cards.iter().any(|c| c.active)));
    assert!(panel.bands.iter().all(|b| b.columns[2].is_empty()));
    assert_ne!(panel.accent, [0, 0, 0]);
    let keys = &mut model.shortcuts.command_accelerators;
    keys.insert("focus-cw".into(), "<Control>y".into());
    keys.insert("swap-main".into(), String::new());
    for i in 1..=3 {
        keys.insert(format!("focus-screen-{i}"), format!("<Alt>{i}"));
    }
    let panel = Panel::build(&model, &l, 3, 0, "wide", [255, 255, 255]);
    let mut items = panel.bands.iter().flat_map(|b| b.columns.iter().flatten());
    assert!(
        items
            .clone()
            .any(|i| i.commands == ["focus-cw"] && i.keys == ["Y"])
    );
    assert!(
        !items
            .clone()
            .any(|i| i.commands.contains(&"swap-main".to_string()))
    );
    assert!(items.any(|i| i.keys == ["1", "…", "3"]));
}

#[test]
fn shortcuts_panel_shared_scene_preserves_names_sizes_and_held_keys() {
    use tessera_ui::panel::Panel;
    let l = english();
    let mut model = PreferencesModel::new(&l);
    model.shortcuts.command_accelerators.insert(
        "show-shortcuts".into(),
        "<Control><Shift><Alt><Super>Page_Down".into(),
    );
    let mut panel = Panel::build(&model, &l, 2, 3, "tall", [10, 132, 255]);
    let idle = panel.scene(&[]);
    let first = panel
        .bands
        .iter()
        .find(|b| !b.modifiers.is_empty())
        .unwrap();
    panel.held = first.chord;
    let held = panel.scene(&[]);
    assert_ne!(held, idle);
    assert_eq!(held.cells.iter().filter(|c| c.edit).count(), 1);
    assert!(held.cells.iter().any(|c| c.edit && c.name == panel.change));
    for item in panel
        .bands
        .iter()
        .flat_map(|b| b.cards.iter().chain(b.columns.iter().flatten()))
    {
        assert!(!item.accessible.is_empty());
        assert!(
            held.cells
                .iter()
                .any(|c| c.name == item.accessible && c.text == item.label)
        );
    }
    for cell in &held.cells {
        assert!(
            cell.width > 0
                && cell.height > 0
                && cell.x >= 0
                && cell.y >= 0
                && cell.x + cell.width <= held.width
                && cell.y + cell.height <= held.height,
            "{cell:?}"
        );
        if cell.fill == Some(panel.accent) && !cell.text.is_empty() {
            assert!(cell.radius > 0);
            assert_eq!(cell.ink, panel.ink);
        }
    }
}
