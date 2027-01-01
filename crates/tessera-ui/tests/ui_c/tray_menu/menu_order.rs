// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn a_missing_permission_marks_organize_windows_and_opens_permissions() {
    let localizer = Localizer::with_locale("pt-BR");
    let cycle = vec![LayoutId::Tall];
    let granted = TrayMenuModel::new(true, LayoutId::Tall, cycle.clone())
        .with_toggle_shortcut(TrayShortcut::parse("<Control><Alt>t"))
        .tree_items(&localizer);
    let missing = TrayMenuModel::new(true, LayoutId::Tall, cycle)
        .with_toggle_shortcut(TrayShortcut::parse("<Control><Alt>t"))
        .with_permission_missing(true)
        .tree_items(&localizer);

    let mut unanswered =
        TrayMenuModel::new(true, LayoutId::Tall, vec![]).with_permission_missing(true);
    unanswered.waiting_for_answer = true;
    entry(
        &unanswered.tree_items(&localizer),
        &TrayAction::OpenPermissions,
    );

    assert_eq!(missing.len(), granted.len());
    let permission_text = localizer.text("ui-tray-state-permission");
    assert_eq!(state_line(&missing).label, permission_text);
    assert!(!state_line(&missing).is_enabled());
    // The entry opens Permissions without prompting and never reads as on.
    let organize = entry(&granted, &TrayAction::ToggleTiling);
    assert!(organize.is_checked() && organize.attention.is_none());
    let paused = entry(&missing, &TrayAction::OpenPermissions);
    assert_eq!(paused.label, localizer.text("ui-tray-give-permission"));
    assert!(paused.is_enabled() && !paused.is_checked());
    assert_eq!(paused.shortcut, None, "the shortcut does nothing either");
    assert_eq!(paused.attention.as_deref(), Some(permission_text.as_str()));
    // Layout and "Reorganize windows now" are greyed out in place: a click would act
    // as if windows were being organized.
    let rearrange = entry(&granted, &TrayAction::Reevaluate);
    assert!(layout_submenu(&granted).is_enabled() && rearrange.is_enabled());
    assert_eq!(
        layout_submenu(&missing).label,
        layout_submenu(&granted).label
    );
    assert_eq!(
        entry(&missing, &TrayAction::Reevaluate).label,
        rearrange.label
    );
    assert!(
        !layout_submenu(&missing).is_enabled(),
        "Layout needs the permission"
    );
    assert!(
        !entry(&missing, &TrayAction::Reevaluate).is_enabled(),
        "Reorganize needs the permission"
    );
    // The ways out stay live and the rest of the menu is the granted one, untouched.
    for action in [TrayAction::OpenPreferences, TrayAction::Quit] {
        assert_eq!(entry(&missing, &action), entry(&granted, &action));
    }
    assert_eq!(help_submenu(&missing), help_submenu(&granted));
    assert!(
        granted
            .iter()
            .all(|item| item.action != Some(TrayAction::OpenPermissions)),
        "Linux and a granted macOS never show the entry"
    );
}

#[test]
fn the_menu_follows_the_design_order() {
    let localizer = Localizer::with_locale("en");
    let cycle = [LayoutId::Tall, LayoutId::Wide, LayoutId::Maximized];
    let menu = tree_items(&localizer, true, LayoutId::Tall, &cycle);

    let state = state_line(&menu);
    assert_eq!(
        state.label,
        localizer.text_with_pairs(
            "ui-tray-state-line",
            &[
                ("state", localizer.text("ui-tray-state-on")),
                ("layout", layout_label(LayoutId::Tall, &localizer)),
            ],
        )
    );
    assert!(!state.is_enabled());
    assert!(!state.is_separator());
    assert_eq!(state.action, None);

    let organize = entry(&menu, &TrayAction::ToggleTiling);
    assert!(organize.is_enabled());
    assert!(organize.is_checked());

    let layout = layout_submenu(&menu);
    assert_eq!(
        layout.label,
        localizer.text_with_pairs(
            "ui-tray-layout",
            &[("layout", layout_label(LayoutId::Tall, &localizer))]
        )
    );
    assert!(layout.is_submenu());
    assert!(layout.is_exclusive());
    assert_eq!(layout.children().len(), cycle.len());

    let rearrange = entry(&menu, &TrayAction::Reevaluate);
    assert!(rearrange.is_enabled());
    assert!(!rearrange.is_checked());

    let preferences = entry(&menu, &TrayAction::OpenPreferences);
    let help = help_submenu(&menu);
    assert_eq!(help.action, None);

    let quit = entry(&menu, &TrayAction::Quit);
    assert!(quit.is_enabled());

    let order = [
        place_of(&menu, state),
        place_of(&menu, organize),
        place_of(&menu, layout),
        place_of(&menu, rearrange),
        place_of(&menu, preferences),
        place_of(&menu, help),
        place_of(&menu, quit),
    ];
    assert!(
        order.windows(2).all(|pair| pair[0] < pair[1]),
        "the entries do not follow the design order: {order:?}"
    );
    assert_eq!(
        before(&menu, preferences).action,
        Some(TrayAction::ShowShortcuts)
    );
    assert!(before(&menu, entry(&menu, &TrayAction::ShowShortcuts)).is_separator());
    assert!(before(&menu, quit).is_separator());
    assert_eq!(
        menu.last().and_then(|item| item.action.as_ref()),
        Some(&TrayAction::Quit)
    );
}

#[test]
fn exit_names_the_application() {
    for (locale, label) in [("en", "Quit Tessera"), ("pt-BR", "Sair do Tessera")] {
        let localizer = Localizer::with_locale(locale);
        let menu = tree_items(&localizer, true, LayoutId::Tall, &[LayoutId::Tall]);
        let quit = menu.last().expect("quit is last");
        assert_eq!(quit.action, Some(TrayAction::Quit), "{locale}");
        assert_eq!(quit.label, localizer.text("ui-tray-quit"), "{locale}");
        assert_eq!(quit.label, label, "{locale}");
    }
}

#[test]
fn help_has_one_entry_for_about_and_diagnostics() {
    let localizer = Localizer::with_locale("en");
    let menu = tree_items(&localizer, true, LayoutId::Tall, &[LayoutId::Tall]);
    let help = menu
        .iter()
        .find(|item| item.label == localizer.text("ui-tray-help"))
        .expect("the menu has a Help submenu");
    let pages: Vec<_> = help
        .children()
        .iter()
        .filter_map(|item| match item.action {
            Some(TrayAction::OpenPage(section)) => Some(section),
            _ => None,
        })
        .collect();
    assert_eq!(pages, [SectionId::About]);
}

/// Help comes last: About first, Restart last; restoring asks for confirmation.
#[test]
fn help_groups_diagnostics_and_recovery() {
    for locale in ["en", "pt-BR"] {
        let localizer = Localizer::with_locale(locale);
        let menu = tree_items(&localizer, true, LayoutId::Tall, &[LayoutId::Tall]);
        let help = menu
            .iter()
            .find(|item| item.is_submenu() && !item.is_exclusive())
            .expect("the menu has a Help submenu");

        let labels = help
            .children()
            .iter()
            .map(|item| item.label.clone())
            .collect::<Vec<_>>();
        assert_eq!(
            labels,
            [
                "ui-tray-about",
                "ui-tray-copy-report",
                "ui-tray-reset-layouts",
                "ui-tray-relaunch",
            ]
            .map(|id| localizer.text(id)),
            "{locale}"
        );
        let actions = help
            .children()
            .iter()
            .map(|item| item.action.clone())
            .collect::<Vec<_>>();
        assert_eq!(
            actions,
            [
                Some(TrayAction::OpenPage(SectionId::About)),
                Some(TrayAction::CopyReport),
                Some(TrayAction::ResetLayouts),
                Some(TrayAction::Relaunch),
            ],
            "{locale}"
        );
        assert!(help.children().iter().all(|item| item.is_enabled()));
        assert!(!help.is_exclusive());
    }
}

/// "Reorganize windows now" has nothing to do while organizing is off or without the grant.
#[test]
fn rearrange_is_greyed_while_organizing_is_off_or_the_grant_is_missing() {
    let localizer = Localizer::with_locale("en");
    let rearrange = |tiling: bool, missing: bool| {
        TrayMenuModel::new(tiling, LayoutId::Tall, vec![LayoutId::Tall])
            .with_permission_missing(missing)
            .tree_items(&localizer)
            .into_iter()
            .find(|item| item.action == Some(TrayAction::Reevaluate))
            .expect("the entry is always present")
    };
    assert!(rearrange(true, false).is_enabled());
    assert!(!rearrange(false, false).is_enabled());
    assert!(!rearrange(true, true).is_enabled());
}

/// The layout submenu includes a named or numbered workspace in its label.
#[test]
fn the_layout_line_names_the_workspace_by_its_name() {
    let localizer = Localizer::with_locale("pt-BR");
    let label = |name: Option<&str>| {
        let model = TrayMenuModel::new(true, LayoutId::Tall, vec![LayoutId::Tall])
            .with_layout_place(Some(TrayLayoutPlace::Workspace {
                index: 0,
                name: name.map(Into::into),
            }));
        let menu = model.tree_items(&localizer);
        let layout = menu
            .iter()
            .find(|item| item.is_submenu() && item.is_exclusive())
            .expect("the menu has a layout submenu");
        layout.label.clone()
    };
    let named = label(Some("Trabalho"));
    let numbered = label(None);
    assert!(named.contains("Trabalho"));
    assert!(numbered.contains(&tessera_i18n::workspace_name(&localizer, 1)));
    assert_ne!(named, numbered);
}

/// The layout submenu names the place its layout applies to; without
/// a known place it keeps naming the layout.
#[test]
fn the_layout_submenu_names_its_place() {
    let cycle = vec![LayoutId::Tall, LayoutId::Wide];
    for locale in ["en", "pt-BR"] {
        let localizer = Localizer::with_locale(locale);
        let model = TrayMenuModel::new(true, LayoutId::Tall, cycle.clone());
        let label = |model: TrayMenuModel| {
            let menu = model.tree_items(&localizer);
            let layout = menu
                .iter()
                .find(|item| item.is_submenu() && item.is_exclusive())
                .expect("the menu has a layout submenu");
            layout.label.clone()
        };
        let placed = label(
            model
                .clone()
                .with_layout_place(Some(TrayLayoutPlace::Workspace {
                    index: 0,
                    name: Some("Workspace 1".into()),
                })),
        );
        assert!(placed.contains("Workspace 1"), "{locale}");
        let without_place = label(model.with_layout_place(None));
        assert!(
            without_place.contains(&tessera_ui::layout_label(LayoutId::Tall, &localizer)),
            "{locale}"
        );
    }
}

/// "Start at login" is set once, on the Application page: the menu does not
/// offer it, in any language.
#[test]
fn start_at_login_is_not_in_the_menu() {
    for locale in ["en", "pt-BR"] {
        let localizer = Localizer::with_locale(locale);
        let menu =
            TrayMenuModel::new(true, LayoutId::Tall, vec![LayoutId::Tall]).tree_items(&localizer);
        let mut labels = Vec::new();
        all_labels(&menu, &mut labels);
        assert!(labels.contains(&localizer.text("ui-tray-help")), "{locale}");
        assert!(
            !labels.contains(&localizer.text("ui-label-autostart")),
            "{locale}"
        );
    }
}

#[test]
fn the_menu_starts_with_the_state_and_layout() {
    let localizer = Localizer::with_locale("en");
    let on = tree_items(&localizer, true, LayoutId::Column, &[LayoutId::Column]);
    let off = tree_items(&localizer, false, LayoutId::Column, &[LayoutId::Column]);

    let on_state = state_line(&on);
    assert!(!on_state.is_enabled());
    assert_eq!(on_state.action, None);
    assert!(on_state.label.contains(&localizer.text("ui-tray-state-on")));
    let layout = tessera_ui::layout_label(LayoutId::Column, &localizer);
    assert!(on_state.label.contains(&layout));
    assert!(
        state_line(&off)
            .label
            .contains(&localizer.text("ui-tray-state-off"))
    );
    assert!(state_line(&off).label.contains(&layout));
    // The state comes first, and the "Arrange windows" checkbox mirrors the state.
    assert_eq!(place_of(&on, on_state), 0);
    let on_organize = entry(&on, &TrayAction::ToggleTiling);
    let off_organize = entry(&off, &TrayAction::ToggleTiling);
    assert_eq!(on_organize.label, localizer.text("ui-tray-organize"));
    assert!(on_organize.is_checked());
    assert!(!off_organize.is_checked());
    assert_eq!(off_organize.action, Some(TrayAction::ToggleTiling));
}

#[test]
fn layouts_are_a_radio_group() {
    let localizer = Localizer::with_locale("en");
    let cycle = [LayoutId::Tall, LayoutId::Wide, LayoutId::Column];
    let menu = tree_items(&localizer, true, LayoutId::Wide, &cycle);

    let layouts = layout_submenu(&menu);
    assert!(layouts.is_exclusive());
    assert_eq!(layouts.children().iter().filter(|c| c.checked).count(), 1);
    assert!(
        child(
            layouts.children(),
            &TrayAction::SelectLayout(LayoutId::Wide)
        )
        .is_checked()
    );
    // Only the layout submenu is exclusive.
    assert_eq!(menu.iter().filter(|item| item.is_exclusive()).count(), 1);
}

#[test]
fn a_layout_outside_the_cycle_checks_nothing() {
    let localizer = Localizer::with_locale("en");
    let menu = tree_items(
        &localizer,
        true,
        LayoutId::Floating,
        &[LayoutId::Tall, LayoutId::Wide],
    );
    let layout = layout_submenu(&menu);
    assert!(layout.is_exclusive());
    assert!(layout.children().iter().all(|child| !child.is_checked()));
}

#[test]
fn radio_submenu_checks_the_selected_option() {
    let item = TrayMenuItem::radio_submenu(
        "Pick",
        vec![
            ("A".to_owned(), TrayAction::SelectLayout(LayoutId::Tall)),
            ("B".to_owned(), TrayAction::SelectLayout(LayoutId::Wide)),
        ],
        1,
    );
    assert!(item.is_exclusive());
    assert!(item.is_enabled());
    assert!(item.is_submenu());
    assert_eq!(item.children()[0].label, "A");
    assert!(!item.children()[0].is_checked());
    assert!(item.children()[1].is_checked());
    assert_eq!(
        item.children()[1].action,
        Some(TrayAction::SelectLayout(LayoutId::Wide))
    );
    assert!(!TrayMenuItem::submenu("x", vec![]).is_exclusive());
}

#[test]
fn the_state_text_is_localized() {
    let layout = [LayoutId::Tall];
    let texts = |locale: &str| {
        let localizer = Localizer::with_locale(locale);
        let on = tree_items(&localizer, true, LayoutId::Tall, &layout);
        let off = tree_items(&localizer, false, LayoutId::Tall, &layout);
        (
            state_line(&on).label.clone(),
            state_line(&off).label.clone(),
            entry(&on, &TrayAction::ToggleTiling).label.clone(),
        )
    };
    let en = texts("en");
    let pt = texts("pt-BR");
    assert_ne!(en.0, en.1, "the two states read differently");
    assert_ne!(pt.0, pt.1, "the two states read differently");
    for text in [&en.0, &en.1, &en.2, &pt.0, &pt.1, &pt.2] {
        let lower = text.to_lowercase();
        assert!(
            !lower.contains("tiling") && !lower.contains("mosaico"),
            "tray text names the tiling mechanism: {text}"
        );
    }
    let localizer = Localizer::with_locale("pt-BR");
    assert!(
        pt.0.contains(&localizer.text("ui-tray-state-on")),
        "{}",
        pt.0
    );
    assert_eq!(pt.2, localizer.text("ui-tray-organize"));
}

#[test]
fn shortcuts_entry_above_preferences_even_when_paused_and_without_permission() {
    for key in [TrayShortcut::parse("<Alt><Shift>slash"), None] {
        let items = TrayMenuModel::new(false, LayoutId::Tall, vec![LayoutId::Tall])
            .with_permission_missing(true)
            .with_panel_shortcut(key.clone())
            .tree_items(&Localizer::with_locale("en"));
        let index = items
            .iter()
            .position(|i| i.action == Some(TrayAction::OpenPreferences))
            .unwrap();
        let panel = &items[index - 1];
        assert_eq!(panel.action, Some(TrayAction::ShowShortcuts));
        assert!(panel.is_enabled());
        assert_eq!(panel.shortcut, key);
    }
}
#[test]
fn restore_is_available_with_tiling_off_but_requires_permission() {
    for missing in [false, true] {
        let menu = TrayMenuModel::new(false, LayoutId::Tall, vec![LayoutId::Tall])
            .with_permission_missing(missing)
            .tree_items(&Localizer::with_locale("en"));
        let restore = entry(&menu, &TrayAction::RestoreWindowPositions);
        assert_eq!(restore.is_enabled(), !missing);
        assert_eq!(place_of(&menu, restore), 2, "under the switch");
    }
}

#[test]
fn put_back_is_off_when_no_window_has_a_place_to_go_back_to() {
    let mut model = TrayMenuModel::new(true, LayoutId::Tall, vec![LayoutId::Tall]);
    model.nothing_to_put_back = true;
    let menu = model.tree_items(&Localizer::with_locale("en"));
    assert!(!entry(&menu, &TrayAction::RestoreWindowPositions).is_enabled());
}
