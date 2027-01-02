// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_i18n::{FluentArgs, Localizer};
use tessera_ui::preferences::sections::*;
use tessera_ui::preferences::*;

fn en() -> Localizer {
    Localizer::with_locale("en")
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|name| (*name).to_owned()).collect()
}

fn model_with_bases(groups: [Option<Vec<String>>; 4], uses: [usize; 4]) -> ShortcutsPaneModel {
    let mut model = PreferencesModel::new(&en()).shortcuts;
    model.modifier_groups = groups;
    model.modifier_group_uses = uses;
    model
}

#[test]
fn shortcuts_plan_ticks_a_base_and_refuses_an_empty_group() {
    let en = en();
    let model = model_with_bases(
        [
            Some(names(&["option", "shift"])),
            Some(names(&["option"])),
            Some(names(&["command"])),
            None,
        ],
        [23, 5, 3, 0],
    );
    let plans = base_plans(&en, &model);
    assert_eq!(
        plans.iter().map(|plan| plan.boxes).collect::<Vec<_>>(),
        [
            [false, true, true, false],
            [false, true, false, false],
            [false, false, false, true],
            [false; 4],
        ]
    );
    let unset = en.text("ui-shortcuts-base-unset");
    assert_eq!(plans[3].uses, unset);
    assert_eq!(
        plans[0].uses,
        en.text_with(
            "ui-shortcuts-base-uses",
            &FluentArgs::from_iter([("number", 1), ("count", 23)])
        )
    );
    // Ticking sends the whole group.
    assert_eq!(
        base_tick_change(&model, 1, 3, true),
        Ok(PreferencesChange::SetModifierGroup {
            group: 1,
            modifiers: names(&["option", "shift", "command"]),
        })
    );
    // Emptying a group is refused with the reason the page shows, and nothing is sent.
    let refused = base_tick_change(&model, 2, 1, false).expect_err("empty group");
    assert_eq!(
        modifier_group_error_text(&en, 2, &refused),
        en.text_with(
            "error-ui-modifier-group-empty",
            &FluentArgs::from_iter([("number", 2)])
        )
    );
    for group in [0, 5] {
        assert!(base_tick_change(&model, group, 0, true).is_err());
    }
    // A group some shortcut still uses cannot be emptied.
    let used = base_tick_change(&model, 3, 3, false).expect_err("in use");
    assert_eq!(
        modifier_group_error_text(&en, 3, &used),
        en.text_with(
            "error-ui-modifier-group-in-use",
            &FluentArgs::from_iter([("number", 3), ("count", 3)])
        )
    );
}

#[test]
fn the_change_sent_follows_the_command_and_the_text() {
    use tessera_core::actions::chord::PrimaryModifier::Command;
    let en = en();
    let main = ShortcutAction::ALL[0];
    assert_eq!(
        shortcut_change_for_text(main.action_id(), " <Alt>space ", &en, Command, |_| false).ok(),
        Some((
            PreferencesChange::SetShortcut {
                shortcut: main,
                accelerator: "<Alt>space".into(),
            },
            "<Alt>space".to_owned()
        ))
    );
    assert_eq!(
        shortcut_change_for_text("focus-screen-1", "  ", &en, Command, |_| false).ok(),
        Some((
            PreferencesChange::SetCommandShortcut {
                command: "focus-screen-1".into(),
                accelerator: String::new(),
            },
            String::new()
        ))
    );
    let rejected = shortcut_change_for_text("focus-screen-1", "Alt+1", &en, Command, |_| false)
        .expect_err("not GTK syntax");
    assert_eq!(
        rejected.rejection(),
        Some(en.text("error-ui-shortcut-accelerator-invalid").as_str())
    );
    let reserved = shortcut_change_for_text("focus-screen-1", "<Alt>1", &en, Command, |_| true)
        .expect_err("reserved");
    assert_eq!(
        reserved.rejection(),
        Some(en.text("ui-shortcut-collision-system").as_str())
    );
}

#[test]
fn the_filter_and_search_list_the_commands_the_page_shows() {
    let en = en();
    let model = PreferencesModel::new(&en);
    let rows = describe_command_shortcuts(&en, &model);
    let choices = shortcut_filter_choices(&rows);
    assert_eq!(choices[0], ShortcutFilter::Primary);
    assert_eq!(
        choices[choices.len() - 2..],
        [ShortcutFilter::All, ShortcutFilter::Conflicts]
    );
    let label = |row: &CommandShortcutRow| row.label.clone();
    assert_eq!(
        shortcut_commands_kept(&rows, choices[0], "", label).len(),
        ShortcutAction::ALL.len() + 1
    );
    for action in ShortcutAction::ALL {
        assert_eq!(
            ShortcutSubject::of(action),
            ShortcutSubject::of_command(action.action_id()).expect("known command id")
        );
    }
    // A search ignores the filter: a command that is not primary is found.
    let other = rows.iter().find(|row| !row.primary).expect("a command");
    assert!(
        shortcut_commands_kept(
            &rows,
            ShortcutFilter::Primary,
            &other.label.to_lowercase(),
            label
        )
        .contains(&other.command)
    );
    // Without areas the subject has no rows and no choice.
    let mut without_areas = PreferencesModel::new(&en);
    without_areas
        .general
        .unavailable
        .insert("workspaces.assignments".into(), String::new());
    let choices = shortcut_filter_choices(&describe_command_shortcuts(&en, &without_areas));
    assert!(!choices.contains(&ShortcutFilter::Subject(ShortcutSubject::Areas)));
}

#[test]
fn the_announcement_names_the_combination_or_that_it_is_off_and_who_holds_it() {
    let en = en();
    let said = shortcut_announcement(&en, "Cycle layout", "Alt+Space", Some("Spotlight"), " ");
    assert!(said.starts_with(&en.text_with(
        "ui-shortcut-announce-set",
        &FluentArgs::from_iter([("action", "Cycle layout"), ("combination", "Alt+Space")])
    )));
    assert!(said.ends_with(" Spotlight"), "{said}");
    assert_eq!(
        shortcut_announcement(&en, "Cycle layout", "", None, " "),
        en.text_with(
            "ui-shortcut-announce-disabled",
            &FluentArgs::from_iter([("action", "Cycle layout")])
        )
    );
}
