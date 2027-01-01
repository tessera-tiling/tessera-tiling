// SPDX-License-Identifier: GPL-3.0-or-later
//! The menu plan, decided without a toolkit.

use super::{KeyEquivalent, MenuEntry, PlanKey, plan_menu};
use crate::tray::TrayMenuItem;
use crate::tray::{TrayAction, TrayShortcut};
use tessera_core::layout::LayoutId;

type Row<'a> = (
    &'a str,
    bool,
    bool,
    Option<isize>,
    Option<&'a Vec<MenuEntry<'a>>>,
);

fn item<'a>(entry: &'a MenuEntry<'a>) -> Row<'a> {
    match entry {
        MenuEntry::Item {
            title,
            enabled,
            checked,
            tag,
            submenu,
            ..
        } => (title, *enabled, *checked, *tag, submenu.as_ref()),
        MenuEntry::Separator => panic!("expected an item"),
    }
}

#[test]
fn tags_index_the_action_list_across_nested_menus_in_build_order() {
    let items = vec![
        TrayMenuItem::action("Toggle", TrayAction::ToggleTiling),
        TrayMenuItem::submenu(
            "More",
            vec![
                TrayMenuItem::action("Prefs", TrayAction::OpenPreferences),
                TrayMenuItem::action("Again", TrayAction::Reevaluate),
            ],
        ),
        TrayMenuItem::action("Copy", TrayAction::CopyReport),
    ];
    let (entries, actions) = plan_menu(&items);
    assert_eq!(
        actions,
        [
            TrayAction::ToggleTiling,
            TrayAction::OpenPreferences,
            TrayAction::Reevaluate,
            TrayAction::CopyReport,
        ]
    );
    assert_eq!(item(&entries[0]).3, Some(0));
    let nested = item(&entries[1]).4.expect("submenu");
    assert_eq!(item(&nested[0]).3, Some(1));
    assert_eq!(item(&nested[1]).3, Some(2));
    assert_eq!(item(&entries[2]).3, Some(3));
}

#[test]
fn only_checked_items_are_marked_and_the_radio_group_marks_one() {
    let items = vec![TrayMenuItem::radio_submenu(
        "Layout",
        vec![
            ("A".into(), TrayAction::ToggleTiling),
            ("B".into(), TrayAction::Reevaluate),
        ],
        1,
    )];
    let (entries, _) = plan_menu(&items);
    let children = item(&entries[0]).4.expect("submenu");
    assert!(!item(&children[0]).2);
    assert!(item(&children[1]).2);
}

#[test]
fn items_without_an_action_get_no_tag_and_keep_their_enabled_state() {
    let items = vec![
        TrayMenuItem::disabled("Status"),
        TrayMenuItem::separator(),
        TrayMenuItem::action("Go", TrayAction::ToggleTiling),
    ];
    let (entries, actions) = plan_menu(&items);
    assert_eq!(item(&entries[0]), ("Status", false, false, None, None));
    assert_eq!(entries[1], MenuEntry::Separator);
    assert!(item(&entries[2]).1);
    assert_eq!(actions.len(), 1);
}

/// The key equivalent the plan gives the only item of a menu.
fn planned_key(item: TrayMenuItem) -> Option<KeyEquivalent> {
    let items = [item];
    let (entries, _) = plan_menu(&items);
    match &entries[0] {
        MenuEntry::Item { key, .. } => key.clone(),
        MenuEntry::Separator => panic!("expected an item"),
    }
}

fn shortcut_item(accelerator: &str) -> TrayMenuItem {
    let mut organize = TrayMenuItem::checkbox("Organize", true, TrayAction::ToggleTiling);
    organize.shortcut = TrayShortcut::parse(accelerator);
    organize
}

#[test]
fn a_shortcut_becomes_a_lowercase_key_equivalent_with_its_modifiers() {
    assert_eq!(
        planned_key(shortcut_item("<Control><Alt><Shift>t")),
        Some(KeyEquivalent {
            key: PlanKey::Char('t'),
            control: true,
            alt: true,
            shift: true,
            super_key: false,
        })
    );
    let key = planned_key(shortcut_item("<Super>K")).expect("a key equivalent");
    assert_eq!(key.key, PlanKey::Char('k'));
    assert!(key.super_key && !key.control && !key.alt && !key.shift);
}

#[test]
fn named_keys_stay_logical() {
    for (accelerator, expected) in [
        ("<Control>Return", PlanKey::Return),
        ("<Control>Escape", PlanKey::Escape),
        ("<Control>Tab", PlanKey::Tab),
        ("<Control>BackSpace", PlanKey::BackSpace),
        ("<Control>Delete", PlanKey::Delete),
        ("<Control>Left", PlanKey::Left),
        ("<Control>Page_Up", PlanKey::PageUp),
        ("<Control>F1", PlanKey::Function(1)),
        ("<Control>F12", PlanKey::Function(12)),
    ] {
        assert_eq!(
            planned_key(shortcut_item(accelerator)).map(|key| key.key),
            Some(expected),
            "{accelerator}"
        );
    }
    // A key with no character shows no equivalent rather than a wrong one.
    assert_eq!(planned_key(shortcut_item("<Control>Menu")), None);
}

#[test]
fn entries_without_a_shortcut_have_no_key_equivalent() {
    assert_eq!(
        planned_key(TrayMenuItem::action("Go", TrayAction::Reevaluate)),
        None
    );
}

#[test]
fn a_layout_entry_carries_its_layout_and_the_others_none() {
    let mut items = [
        TrayMenuItem::action("Go", TrayAction::Reevaluate),
        TrayMenuItem::radio_submenu(
            "Layout",
            vec![("Grid".into(), TrayAction::SelectLayout(LayoutId::Grid))],
            0,
        ),
    ];
    items[1].submenu[0].layout = Some(LayoutId::Grid);
    let (entries, _) = plan_menu(&items);
    let layout = |entry: &MenuEntry<'_>| match entry {
        MenuEntry::Item { layout, .. } => *layout,
        MenuEntry::Separator => panic!("expected an item"),
    };
    assert_eq!(layout(&entries[0]), None);
    let children = item(&entries[1]).4.expect("layout submenu");
    assert_eq!(layout(&children[0]), Some(LayoutId::Grid));
}

#[test]
fn an_attention_reason_reaches_the_entry_and_only_that_entry() {
    let mut organize = TrayMenuItem::action("Organize", TrayAction::OpenPermissions);
    organize.attention = Some("Permission required".to_owned());
    let items = [organize, TrayMenuItem::action("Go", TrayAction::Reevaluate)];
    let (entries, actions) = plan_menu(&items);
    fn attention<'a>(entry: &MenuEntry<'a>) -> Option<&'a str> {
        match entry {
            MenuEntry::Item { attention, .. } => *attention,
            MenuEntry::Separator => panic!("expected an item"),
        }
    }
    assert_eq!(attention(&entries[0]), Some("Permission required"));
    assert_eq!(attention(&entries[1]), None);
    assert_eq!(actions[0], TrayAction::OpenPermissions);
}

/// The shared model builds "Restart Tessera"; the menu shows it, with a
/// tag that reaches `TrayAction::Relaunch`, and the Shortcuts page gives it a row.
#[test]
fn the_relaunch_entry_and_its_action_are_offered() {
    fn has_relaunch(items: &[TrayMenuItem]) -> bool {
        items
            .iter()
            .any(|item| item.action == Some(TrayAction::Relaunch) || has_relaunch(item.children()))
    }
    fn walk(entries: &[MenuEntry<'_>], titles: &mut Vec<String>) {
        for entry in entries {
            if let MenuEntry::Item { title, submenu, .. } = entry {
                titles.push((*title).to_owned());
                walk(submenu.as_deref().unwrap_or_default(), titles);
            }
        }
    }
    let localizer = tessera_i18n::Localizer::with_locale("en");
    let model = crate::TrayMenuModel::new(true, LayoutId::Tall, vec![LayoutId::Tall]);
    let items =
        crate::toolkit::tray::tray_items(&crate::toolkit::tray::tray_menu(&model), &localizer);
    assert!(has_relaunch(&items), "the shared model builds the entry");
    let (entries, actions) = plan_menu(&items);
    let mut titles = Vec::new();
    walk(&entries, &mut titles);
    let shown = titles.contains(&localizer.text("ui-tray-relaunch"));
    let reachable = actions.contains(&TrayAction::Relaunch);
    assert!(shown, "the entry");
    assert!(reachable, "a tag reaching the action");
    let rows = crate::preferences::sections::describe_command_shortcuts(
        &localizer,
        &crate::preferences::PreferencesModel::new(&localizer),
    );
    assert_eq!(
        rows.iter()
            .any(|row| row.command == tessera_core::actions::ids::RELAUNCH_CONTROLLER),
        reachable,
        "the Shortcuts row follows the menu bar"
    );
}

#[test]
fn shortcuts_entry_spells_punctuation_for_each_host() {
    let s = crate::tray::TrayShortcut::parse("<Alt><Shift>slash").unwrap();
    assert_eq!(
        super::key_equivalent(&s).unwrap().key,
        super::PlanKey::Char('/')
    );
    assert_eq!(s.dbusmenu_keys(), ["Alt", "Shift", "slash"]);
    assert_eq!(s.qt_menu_keys(), ["Alt", "Shift", "/"]);
}

#[test]
fn indicator_roles_follow_the_item_and_group_state() {
    use crate::tray::IndicatorKind;
    let action = TrayMenuItem::action("Action", TrayAction::Reevaluate);
    let check = TrayMenuItem::checkbox("Check", true, TrayAction::ToggleTiling);
    let submenu = TrayMenuItem::submenu("Menu", vec![action.clone()]);
    for (item, choice, enabled, role, activates) in [
        (
            TrayMenuItem::separator(),
            false,
            true,
            IndicatorKind::Separator,
            false,
        ),
        (
            TrayMenuItem::disabled("Header"),
            false,
            true,
            IndicatorKind::Header,
            false,
        ),
        (submenu, false, true, IndicatorKind::Submenu, false),
        (check, false, true, IndicatorKind::Check, true),
        (action.clone(), false, true, IndicatorKind::Action, true),
        (action.clone(), true, true, IndicatorKind::Radio, true),
        (action, true, false, IndicatorKind::Action, true),
    ] {
        let actual = item.indicator_kind(choice, enabled);
        assert_eq!(actual, role);
        assert_eq!(actual.is_activatable(), activates);
    }
}

#[test]
fn an_attention_reason_replaces_the_shortcut_without_rendering_it() {
    let shortcut = crate::TrayShortcut::parse("<Alt>t");
    let hint = super::secondary_label(Some("Permission required"), shortcut.as_ref(), |_| {
        panic!("a blocked shortcut must not be rendered")
    });
    assert_eq!(hint.as_deref(), Some("Permission required"));
    let hint = super::secondary_label(None, shortcut.as_ref(), |_| "Alt+T".into());
    assert_eq!(hint.as_deref(), Some("Alt+T"));
}

#[test]
fn radio_selection_picks_the_first_checked_entry_or_the_end() {
    let mut items = [TrayMenuItem::radio_submenu(
        "Layout",
        vec![
            ("A".into(), TrayAction::Reevaluate),
            ("B".into(), TrayAction::Quit),
        ],
        0,
    )];
    items[0].submenu[1].checked = true;
    let (entries, _) = plan_menu(&items);
    let children = item(&entries[0]).4.unwrap();
    assert_eq!(super::selected_radio(children), 0);
    items[0].submenu[0].checked = false;
    items[0].submenu[1].checked = false;
    let (entries, _) = plan_menu(&items);
    let children = item(&entries[0]).4.unwrap();
    assert_eq!(super::selected_radio(children), children.len());
}
