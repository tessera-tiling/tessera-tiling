// SPDX-License-Identifier: GPL-3.0-or-later
//! Notification-area popup menu planning and layout-reset dialog tests.

use std::cell::Cell;
use std::rc::Rc;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::tray::{tooltip_text, tray_items, tray_menu};
use tessera_ui::tray::Mark;
use tessera_ui::{ShortcutPart, TrayAction, TrayMenuItem};
use tessera_ui_platform_windows::tray::menu::{
    KeyLookup, MenuEntry, key_lookup, key_name_lparam, plan_menu, reset_layouts,
};

fn radio(label: &str, id: usize) -> MenuEntry<'_> {
    MenuEntry::Command {
        label,
        id,
        grayed: false,
        checked: false,
        shortcut: None,
        layout: None,
        mark: Mark::Radio,
    }
}

fn command(label: &str, id: usize) -> MenuEntry<'_> {
    MenuEntry::Command {
        label,
        id,
        grayed: false,
        checked: false,
        shortcut: None,
        layout: None,
        mark: Mark::Plain,
    }
}

/// The tray items the shared tree declares: what the host receives through `publish`.
fn tree_items(
    localizer: &Localizer,
    tiling_enabled: bool,
    active: LayoutId,
    cycle: &[LayoutId],
) -> Vec<TrayMenuItem> {
    let model = tessera_ui::TrayMenuModel::new(tiling_enabled, active, cycle);
    tray_items(&tray_menu(&model), localizer)
}

#[test]
fn tray_reset_asks_and_only_applies_confirmation() {
    for confirmed in [false, true] {
        let asked = Cell::new(0);
        let resets = Rc::new(Cell::new(0));
        let changes = Rc::clone(&resets);
        let result = reset_layouts(
            Box::new(move |change| {
                assert_eq!(
                    change,
                    tessera_ui::preferences::PreferencesChange::ResetLayouts
                );
                changes.set(changes.get() + 1);
                Ok(())
            }),
            |question| {
                asked.set(asked.get() + 1);
                Ok::<_, ()>(
                    question
                        .id
                        .child(if confirmed { "confirm" } else { "cancel" }),
                )
            },
        );
        assert!(result.expect("question shown").is_ok());
        assert_eq!(asked.get(), 1);
        assert_eq!(resets.get(), usize::from(confirmed));
    }
}

#[test]
fn tooltip_is_the_root_text_of_the_shared_tree_not_its_status_line() {
    let localizer = Localizer::with_locale("pt-BR");
    let model = tessera_ui::TrayMenuModel::new(false, LayoutId::Column, vec![LayoutId::Column]);
    let tree = tray_menu(&model);
    let shared = tooltip_text(&tree, &localizer);
    assert!(shared.starts_with("Tessera: "), "{shared}");
    assert_ne!(shared, tray_items(&tree, &localizer)[0].label);
}

#[test]
fn the_menu_displays_the_attention_reason_in_place_of_the_shortcut() {
    let mut item = TrayMenuItem::action("Organize", TrayAction::ToggleTiling);
    item.shortcut = tessera_ui::TrayShortcut::parse("<Alt>t");
    item.attention = Some("Permission required".into());
    let items = [item];
    let mut actions = Vec::new();
    let plan = plan_menu(&items, &mut actions, &Localizer::with_locale("en"), &|_| {
        panic!("a blocked shortcut must not query native key names")
    });
    assert!(
        matches!(&plan.entries[0], MenuEntry::Command { shortcut: Some(reason), .. }
        if reason == "Permission required")
    );
}

#[test]
fn enabled_actions_get_consecutive_command_ids_from_one() {
    let items = [
        TrayMenuItem::disabled("Status"),
        TrayMenuItem::separator(),
        TrayMenuItem::action("Command", TrayAction::OpenPreferences),
        TrayMenuItem::action("Command", TrayAction::Quit),
    ];
    let mut actions = Vec::new();
    let plan = plan_menu(&items, &mut actions, &Localizer::with_locale("en"), &|_| {
        None
    });
    assert_eq!(actions, [TrayAction::OpenPreferences, TrayAction::Quit]);
    assert_eq!(
        plan.entries,
        [
            MenuEntry::Command {
                label: "Status",
                id: 0,
                grayed: true,
                checked: false,
                shortcut: None,
                layout: None,
                mark: Mark::Plain,
            },
            MenuEntry::Separator,
            command("Command", 1),
            command("Command", 2),
        ]
    );
}

#[test]
fn a_disabled_action_is_grayed_and_has_no_command() {
    let mut item = TrayMenuItem::action("Quit", TrayAction::Quit);
    item.enabled = false;
    let items = [item];
    let mut actions = Vec::new();
    let plan = plan_menu(&items, &mut actions, &Localizer::with_locale("en"), &|_| {
        None
    });
    assert!(actions.is_empty());
    assert_eq!(
        plan.entries,
        [MenuEntry::Command {
            label: "Quit",
            id: 0,
            grayed: true,
            checked: false,
            shortcut: None,
            layout: None,
            mark: Mark::Plain,
        }]
    );
}

#[test]
fn a_checkbox_is_checked_outside_a_single_choice_group() {
    let items = [TrayMenuItem::checkbox(
        "Organize",
        true,
        TrayAction::ToggleTiling,
    )];
    let mut actions = Vec::new();
    let plan = plan_menu(&items, &mut actions, &Localizer::with_locale("en"), &|_| {
        None
    });
    assert_eq!(
        plan.entries,
        [MenuEntry::Command {
            label: "Organize",
            id: 1,
            grayed: false,
            checked: true,
            shortcut: None,
            layout: None,
            mark: Mark::Check,
        }]
    );
}

#[test]
fn the_chosen_entry_of_a_single_choice_group_is_a_check_mark() {
    let layouts = [
        ("Grid".to_owned(), TrayAction::SelectLayout(LayoutId::Grid)),
        (
            "Stack".to_owned(),
            TrayAction::SelectLayout(LayoutId::Column),
        ),
    ];
    let items = [TrayMenuItem::radio_submenu("Layout", layouts.to_vec(), 1)];
    let mut actions = Vec::new();
    let plan = plan_menu(&items, &mut actions, &Localizer::with_locale("en"), &|_| {
        None
    });
    let MenuEntry::Popup {
        label,
        grayed,
        checked,
        plan: group,
    } = &plan.entries[0]
    else {
        panic!("a popup entry: {:?}", plan.entries);
    };
    assert_eq!((*label, *grayed, *checked), ("Layout", false, false));
    assert_eq!(
        group.entries,
        [
            radio("Grid", 1),
            MenuEntry::Command {
                label: "Stack",
                id: 2,
                grayed: false,
                checked: true,
                shortcut: None,
                layout: None,
                mark: Mark::Radio,
            },
        ]
    );
    assert_eq!(actions, [layouts[0].1.clone(), layouts[1].1.clone()]);
}

#[test]
fn a_single_choice_group_without_a_choice_checks_nothing() {
    let items = [TrayMenuItem::radio_submenu(
        "Layout",
        vec![("Grid".to_owned(), TrayAction::SelectLayout(LayoutId::Grid))],
        5,
    )];
    let mut actions = Vec::new();
    let plan = plan_menu(&items, &mut actions, &Localizer::with_locale("en"), &|_| {
        None
    });
    let MenuEntry::Popup { plan: group, .. } = &plan.entries[0] else {
        panic!("a popup entry");
    };
    assert_eq!(group.entries, [radio("Grid", 1)]);
}

#[test]
fn a_layout_entry_carries_its_layout_so_the_menu_can_draw_its_thumbnail() {
    let mut items = [
        TrayMenuItem::action("Go", TrayAction::Reevaluate),
        TrayMenuItem::radio_submenu(
            "Layout",
            vec![("Grid".to_owned(), TrayAction::SelectLayout(LayoutId::Grid))],
            0,
        ),
    ];
    items[1].submenu[0].layout = Some(LayoutId::Grid);
    let mut actions = Vec::new();
    let plan = plan_menu(&items, &mut actions, &Localizer::with_locale("en"), &|_| {
        None
    });
    let layout_of = |entry: &MenuEntry<'_>| match entry {
        MenuEntry::Command { layout, .. } => *layout,
        other => panic!("a command: {other:?}"),
    };
    assert_eq!(layout_of(&plan.entries[0]), None);
    let MenuEntry::Popup { plan: group, .. } = &plan.entries[1] else {
        panic!("a popup entry");
    };
    assert_eq!(layout_of(&group.entries[0]), Some(LayoutId::Grid));
}

#[test]
fn the_layout_submenu_checks_the_layout_in_use_and_only_it() {
    let localizer = Localizer::with_locale("en");
    let items = tree_items(
        &localizer,
        true,
        LayoutId::Grid,
        &[LayoutId::Tall, LayoutId::Grid],
    );
    let mut actions = Vec::new();
    let plan = plan_menu(&items, &mut actions, &Localizer::with_locale("en"), &|_| {
        None
    });
    let MenuEntry::Popup { plan: group, .. } = &plan.entries[3] else {
        panic!("the layout submenu: {:?}", plan.entries);
    };
    let checked: Vec<bool> = group
        .entries
        .iter()
        .map(|entry| matches!(entry, MenuEntry::Command { checked: true, .. }))
        .collect();
    assert_eq!(checked, [false, true], "the check mark is the only mark");
    assert_eq!(group.entries.len(), 2);
}

#[test]
fn the_popup_follows_the_decided_order_and_help_restores_layouts_by_one_name() {
    let localizer = Localizer::with_locale("en");
    let items = tree_items(
        &localizer,
        true,
        LayoutId::Grid,
        &[LayoutId::Tall, LayoutId::Grid],
    );
    let mut actions = Vec::new();
    let plan = plan_menu(&items, &mut actions, &Localizer::with_locale("en"), &|_| {
        None
    });
    // Status line, Organize, Layout >, Reorganize, Windows back, ─, Shortcuts, Preferences, Help >,
    // ─, Quit.
    let shape: Vec<&str> = plan
        .entries
        .iter()
        .map(|entry| match entry {
            MenuEntry::Separator => "-",
            MenuEntry::Command { .. } => "item",
            MenuEntry::Popup { .. } => "sub",
        })
        .collect();
    assert_eq!(
        shape,
        [
            "item", "item", "item", "sub", "item", "-", "item", "item", "sub", "-", "item"
        ]
    );
    let label = |index: usize| match &plan.entries[index] {
        MenuEntry::Command { label, .. } | MenuEntry::Popup { label, .. } => *label,
        MenuEntry::Separator => "",
    };
    for (index, id) in [
        (2, "ui-command-restore-window-positions"),
        (4, "ui-command-reevaluate-windows"),
        (6, "ui-tray-shortcuts"),
        (7, "ui-tray-preferences"),
        (8, "ui-tray-help"),
        (10, "ui-tray-quit"),
    ] {
        assert_eq!(label(index), localizer.text(id), "{id}");
    }
    let MenuEntry::Popup { plan: help, .. } = &plan.entries[8] else {
        panic!("the help submenu: {:?}", plan.entries);
    };
    let reset = help
        .entries
        .iter()
        .find_map(|entry| match entry {
            MenuEntry::Command { label, id, .. }
                if *label == localizer.text("ui-tray-reset-layouts") =>
            {
                Some(*id)
            }
            _ => None,
        })
        .expect("Restore layouts… in Help");
    assert_eq!(actions[reset - 1], TrayAction::ResetLayouts);
}

#[test]
fn command_ids_keep_counting_across_submenus_in_depth_first_order() {
    let items = [
        TrayMenuItem::action("Reevaluate", TrayAction::Reevaluate),
        TrayMenuItem::submenu(
            "Help",
            vec![TrayMenuItem::action("Copy report", TrayAction::CopyReport)],
        ),
        TrayMenuItem::action("Quit", TrayAction::Quit),
    ];
    let mut actions = Vec::new();
    let plan = plan_menu(&items, &mut actions, &Localizer::with_locale("en"), &|_| {
        None
    });
    assert_eq!(
        actions,
        [
            TrayAction::Reevaluate,
            TrayAction::CopyReport,
            TrayAction::Quit
        ]
    );
    let ids: Vec<usize> = match &plan.entries[1] {
        MenuEntry::Popup { plan, .. } => plan
            .entries
            .iter()
            .map(|entry| match entry {
                MenuEntry::Command { id, .. } => *id,
                other => panic!("a command: {other:?}"),
            })
            .collect(),
        other => panic!("a popup: {other:?}"),
    };
    assert_eq!(ids, [2]);
    assert_eq!(plan.entries[2], command("Quit", 3));
}

#[test]
fn a_platform_name_replaces_the_english_words_in_the_hint() {
    let mut organize = TrayMenuItem::checkbox("Arrange windows", true, TrayAction::ToggleTiling);
    organize.shortcut = tessera_ui::TrayShortcut::parse("<Control><Shift>t");
    let items = [organize];
    let mut actions = Vec::new();
    let german = |part: ShortcutPart<'_>| match part {
        ShortcutPart::Control => Some("Strg".to_owned()),
        ShortcutPart::Shift => Some("Umschalt".to_owned()),
        _ => None,
    };
    let plan = plan_menu(&items, &mut actions, &Localizer::with_locale("en"), &german);
    let MenuEntry::Command { shortcut, .. } = &plan.entries[0] else {
        panic!("a command: {:?}", plan.entries);
    };
    assert_eq!(shortcut.as_deref(), Some("Strg+Umschalt+T"));
}

#[test]
fn shortcut_parts_map_to_the_keys_the_system_names() {
    assert_eq!(
        key_lookup(ShortcutPart::Control),
        Some(KeyLookup::Scan {
            scan: 0x1D,
            extended: false
        })
    );
    assert_eq!(
        key_lookup(ShortcutPart::Super),
        Some(KeyLookup::Scan {
            scan: 0x5B,
            extended: true
        })
    );
    // The registered virtual key, not the layout's reading of the character.
    assert_eq!(
        key_lookup(ShortcutPart::Key("t")),
        Some(KeyLookup::Virtual {
            vk: 0x54,
            extended: false
        })
    );
    assert_eq!(
        key_lookup(ShortcutPart::Key("7")),
        Some(KeyLookup::Virtual {
            vk: 0x37,
            extended: false
        })
    );
    // `=` and `/` register VK_OEM_PLUS / VK_OEM_2 but `VkKeyScanW` answers Shift+0 / Shift+7
    // on a German layout: no layout lookup, the accelerator's own spelling stays.
    assert_eq!(key_lookup(ShortcutPart::Key("=")), None);
    assert_eq!(key_lookup(ShortcutPart::Key("/")), None);
    assert_eq!(key_lookup(ShortcutPart::Key("é")), None);
    assert_eq!(
        key_lookup(ShortcutPart::Key("Page_Up")),
        Some(KeyLookup::Virtual {
            vk: 0x21,
            extended: true
        })
    );
    assert_eq!(
        key_lookup(ShortcutPart::Key("F5")),
        Some(KeyLookup::Virtual {
            vk: 0x74,
            extended: false
        })
    );
    assert_eq!(key_lookup(ShortcutPart::Key("F25")), None);
    assert_eq!(key_lookup(ShortcutPart::Key("XF86Back")), None);
    assert_eq!(key_name_lparam(0x1D, false), 0x001D_0000);
    assert_eq!(key_name_lparam(0x5B, true), 0x015B_0000);
}
