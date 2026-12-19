// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn an_empty_layout_cycle_offers_the_active_layout() {
    let localizer = Localizer::with_locale("en");
    let model = TrayMenuModel::new(true, LayoutId::Wide, Vec::new());

    let items = model.tree_items(&localizer);
    let layouts = layout_submenu(&items).children();
    // Only the active layout is offered, and it is the checked one.
    assert!(child(layouts, &TrayAction::SelectLayout(LayoutId::Wide)).is_checked());
    assert_eq!(layouts.iter().filter(|l| l.is_checked()).count(), 1);
}

#[test]
fn the_organize_entry_carries_the_configured_shortcut_and_nothing_else_does() {
    let localizer = Localizer::with_locale("en");
    let shortcut = TrayShortcut::parse("<Control><Alt><Shift>t").expect("a valid accelerator");
    let model = TrayMenuModel::new(true, LayoutId::Tall, vec![LayoutId::Tall, LayoutId::Wide])
        .with_toggle_shortcut(Some(shortcut.clone()));

    let items = model.tree_items(&localizer);
    let organize = entry(&items, &TrayAction::ToggleTiling);
    assert_eq!(organize.action, Some(TrayAction::ToggleTiling));
    assert_eq!(organize.shortcut, Some(shortcut));
    fn others_have_none(items: &[TrayMenuItem], skip: &Option<TrayAction>) {
        for item in items.iter().filter(|item| item.action != *skip) {
            assert_eq!(item.shortcut, None, "{}", item.label);
            others_have_none(item.children(), skip);
        }
    }
    others_have_none(&items, &Some(TrayAction::ToggleTiling));

    // A binding the user disabled leaves the entry without a hint.
    let unbound = model.clone().with_toggle_shortcut(None);
    assert_eq!(
        entry(&unbound.tree_items(&localizer), &TrayAction::ToggleTiling).shortcut,
        None
    );
}

#[test]
fn an_accelerator_becomes_dbusmenu_keys_and_readable_text() {
    let localizer = Localizer::with_locale("en");
    let shortcut = TrayShortcut::parse("<Control><Alt><Shift>t").expect("parses");
    assert_eq!(shortcut.dbusmenu_keys(), ["Control", "Alt", "Shift", "T"]);
    let modifiers = ["ui-key-ctrl", "ui-key-alt", "ui-key-shift"];
    let expected = modifiers
        .map(|id| localizer.text(id))
        .into_iter()
        .chain(["T".to_owned()]);
    assert_eq!(
        shortcut.display(&localizer),
        expected.collect::<Vec<_>>().join("+")
    );

    for locale in tessera_i18n::shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let named = TrayShortcut::parse("<Super>Page_Up").expect("parses");
        let expected = [
            localizer.text("ui-key-super"),
            localizer.text("ui-key-page-up"),
        ]
        .join("+");
        assert_eq!(named.display(&localizer), expected, "{locale}");
    }

    let named = TrayShortcut::parse("<Super>Page_Up").expect("parses");
    assert_eq!(named.dbusmenu_keys(), ["Super", "Page_Up"]);

    let function = TrayShortcut::parse("<Alt>F5").expect("parses");
    assert_eq!(
        function.display(&localizer),
        format!("{}+F5", localizer.text("ui-key-alt"))
    );
    // A platform that names the parts (Windows, `GetKeyNameTextW`) replaces the English words;
    // a part it cannot name keeps the fallback.
    let german = |part: tessera_ui::ShortcutPart<'_>| match part {
        tessera_ui::ShortcutPart::Control => Some("Strg".to_owned()),
        tessera_ui::ShortcutPart::Shift => Some("Umschalt".to_owned()),
        _ => None,
    };
    assert_eq!(
        shortcut.display_with(&localizer, german),
        format!("Strg+{}+Umschalt+T", localizer.text("ui-key-alt"))
    );

    for rejected in ["", "<Control>", "t<Alt>", "<Hyper>t", "<Control><Control>"] {
        assert_eq!(TrayShortcut::parse(rejected), None, "{rejected:?}");
    }
}

#[test]
fn the_tooltip_uses_localized_state_and_layout_names() {
    for locale in tessera_i18n::shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let layout = tessera_ui::layout_label(LayoutId::Column, &localizer);
        let mut args = tessera_i18n::FluentArgs::new();
        args.set("state", localizer.text("ui-tray-state-on"));
        args.set("layout", layout);
        let model = TrayMenuModel::new(true, LayoutId::Column, vec![LayoutId::Column]);
        assert_eq!(
            model.tooltip(&localizer),
            localizer.text_with("ui-tray-tooltip", &args),
            "{locale}"
        );

        let layout = tessera_ui::layout_label(LayoutId::Wide, &localizer);
        let mut args = tessera_i18n::FluentArgs::new();
        args.set("state", localizer.text("ui-tray-state-off"));
        args.set("layout", layout);
        let model = TrayMenuModel::new(false, LayoutId::Wide, vec![LayoutId::Wide]);
        assert_eq!(
            model.tooltip(&localizer),
            localizer.text_with("ui-tray-tooltip", &args),
            "{locale}"
        );
    }
}

#[test]
fn a_layout_outside_the_cycle_is_named_but_not_offered() {
    let localizer = Localizer::with_locale("en");
    let menu = tree_items(
        &localizer,
        true,
        LayoutId::Column,
        &[LayoutId::Wide, LayoutId::Tall],
    );
    // The submenu label and the state line still say what is active …
    assert_eq!(
        state_line(&menu).label,
        localizer.text_with_pairs(
            "ui-tray-state-line",
            &[
                ("state", localizer.text("ui-tray-state-on")),
                ("layout", layout_label(LayoutId::Column, &localizer)),
            ],
        )
    );
    let layout = layout_submenu(&menu);
    assert_eq!(
        layout.label,
        localizer.text_with_pairs(
            "ui-tray-layout",
            &[("layout", layout_label(LayoutId::Column, &localizer))]
        )
    );
    // … the choices are exactly the cycle, and the group checks none of them
    // rather than inventing a Column entry the user left out of the cycle.
    let offered: Vec<_> = layout
        .children()
        .iter()
        .filter(|child| child.layout.is_some())
        .map(|child| {
            (
                child.label.as_str(),
                child.action.clone(),
                child.is_checked(),
            )
        })
        .collect();
    let expected =
        [LayoutId::Wide, LayoutId::Tall].map(|layout| tessera_ui::layout_label(layout, &localizer));
    assert_eq!(
        offered
            .iter()
            .map(|(label, _, _)| *label)
            .collect::<Vec<_>>(),
        expected.iter().map(String::as_str).collect::<Vec<_>>()
    );
    assert_eq!(
        offered
            .iter()
            .map(|(_, action, checked)| (action.clone(), *checked))
            .collect::<Vec<_>>(),
        [
            (Some(TrayAction::SelectLayout(LayoutId::Wide)), false),
            (Some(TrayAction::SelectLayout(LayoutId::Tall)), false),
        ]
    );
}

/// The menu has no areas entry and no "all layouts" entry.
#[test]
fn the_menu_has_no_areas_or_all_layouts_entry() {
    let localizer = Localizer::with_locale("en");
    let menu = tree_items(
        &localizer,
        true,
        LayoutId::Tall,
        &[LayoutId::Tall, LayoutId::Wide],
    );
    assert!(
        menu.iter()
            .all(|item| item.action != Some(TrayAction::OpenPage(SectionId::Session)))
    );
    let layouts = layout_submenu(&menu);
    assert!(
        layouts
            .children()
            .iter()
            .all(|item| item.action != Some(TrayAction::OpenPage(SectionId::Layouts)))
    );
    assert_eq!(layouts.children().len(), 2);
}

#[test]
fn reorganize_and_layout_shortcuts_follow_the_binding_and_stay_when_disabled() {
    let localizer = Localizer::with_locale("en");
    let reorganize = TrayShortcut::parse("<Control>z").expect("parses");
    let tall = TrayShortcut::parse("<Alt>a").expect("parses");
    let model = TrayMenuModel::new(true, LayoutId::Tall, vec![LayoutId::Tall, LayoutId::Wide])
        .with_custom_layouts(
            vec!["spiral".into()],
            None,
            tessera_ui::extension::FeatureGate::Available,
        )
        .with_reevaluate_shortcut(Some(reorganize.clone()))
        .with_layout_shortcuts(vec![(LayoutId::Tall, tall.clone())]);
    let items = model.tree_items(&localizer);
    assert_eq!(
        entry(&items, &TrayAction::Reevaluate).shortcut,
        Some(reorganize.clone())
    );
    let layouts = layout_submenu(&items).children();
    assert_eq!(
        child(layouts, &TrayAction::SelectLayout(LayoutId::Tall)).shortcut,
        Some(tall)
    );
    assert_eq!(
        child(layouts, &TrayAction::SelectLayout(LayoutId::Wide)).shortcut,
        None
    );
    assert_eq!(
        child(layouts, &TrayAction::SelectCustomLayout("spiral".into())).shortcut,
        None
    );

    let paused = model.with_permission_missing(true).tree_items(&localizer);
    let rearrange = entry(&paused, &TrayAction::Reevaluate);
    assert!(!rearrange.is_enabled());
    assert_eq!(rearrange.shortcut, Some(reorganize));
}

/// The layout choice stays a native radio submenu
/// and names every layout as the Layouts page does; the tray never keeps a
/// second set of names.
#[test]
fn the_layout_submenu_names_layouts_as_the_layouts_page_does() {
    let cycle = [
        LayoutId::Tall,
        LayoutId::Wide,
        LayoutId::Column,
        LayoutId::Maximized,
    ];
    for locale in tessera_i18n::shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let menu = tree_items(&localizer, true, LayoutId::Wide, &cycle);
        let submenu = layout_submenu(&menu);
        assert!(submenu.is_exclusive(), "{locale}");
        let shown: Vec<_> = submenu
            .children()
            .iter()
            .filter(|c| c.layout.is_some())
            .map(|c| c.label.clone())
            .collect();
        let expected: Vec<_> = cycle
            .iter()
            .map(|&layout| tessera_ui::layout_label(layout, &localizer))
            .collect();
        assert_eq!(shown, expected, "{locale}");
    }
}

#[test]
fn custom_layouts_join_the_single_choice_layout_submenu() {
    let localizer = Localizer::with_locale("en");
    let model = TrayMenuModel::new(true, LayoutId::Tall, vec![LayoutId::Tall, LayoutId::Wide])
        .with_custom_layouts(
            vec!["spiral".into(), "grid2".into()],
            None,
            tessera_ui::extension::FeatureGate::Available,
        );
    let items = model.tree_items(&localizer);
    let choices = layout_submenu(&items).children();
    // The layouts of the cycle, then the customs. Nothing else.
    assert_eq!(choices.len(), 4);
    let spiral = child(choices, &TrayAction::SelectCustomLayout("spiral".into()));
    assert_eq!(
        spiral.action,
        Some(TrayAction::SelectCustomLayout("spiral".into()))
    );
    assert_eq!(
        child(choices, &TrayAction::SelectCustomLayout("grid2".into())).label,
        "grid2"
    );
    assert!(
        child(choices, &TrayAction::SelectLayout(LayoutId::Tall)).checked,
        "no custom layout owns the arrangement"
    );
    assert!(!spiral.checked);
    assert!(
        child(choices, &TrayAction::SelectCustomLayout("grid2".into()))
            .action
            .as_ref()
            .unwrap()
            .is_checkable()
    );
}

#[test]
fn the_active_custom_layout_takes_the_check_mark_from_the_native_ones() {
    let localizer = Localizer::with_locale("en");
    let model = TrayMenuModel::new(true, LayoutId::Tall, vec![LayoutId::Tall]).with_custom_layouts(
        vec!["spiral".into()],
        Some("spiral".into()),
        tessera_ui::extension::FeatureGate::Available,
    );
    let items = model.tree_items(&localizer);
    let choices = layout_submenu(&items).children();
    assert!(!child(choices, &TrayAction::SelectLayout(LayoutId::Tall)).checked);
    assert!(child(choices, &TrayAction::SelectCustomLayout("spiral".into())).checked);
}

#[test]
fn without_custom_layouts_the_menu_is_the_native_one() {
    let localizer = Localizer::with_locale("en");
    let model = TrayMenuModel::new(true, LayoutId::Tall, vec![LayoutId::Tall, LayoutId::Wide]);
    assert_eq!(
        model.tree_items(&localizer),
        tree_items(
            &localizer,
            true,
            LayoutId::Tall,
            &[LayoutId::Tall, LayoutId::Wide]
        )
    );
}

#[test]
fn each_layout_entry_carries_its_layout() {
    let localizer = Localizer::with_locale("en");
    let items = tree_items(
        &localizer,
        true,
        LayoutId::Tall,
        &[LayoutId::Tall, LayoutId::Wide],
    );
    let submenu = layout_submenu(&items);
    let selects: Vec<_> = submenu
        .children()
        .iter()
        .filter_map(|entry| match entry.action {
            Some(TrayAction::SelectLayout(id)) => Some((id, entry.layout)),
            _ => None,
        })
        .collect();
    assert_eq!(
        selects,
        [
            (LayoutId::Tall, Some(LayoutId::Tall)),
            (LayoutId::Wide, Some(LayoutId::Wide))
        ]
    );
}

#[test]
fn the_modifier_fallback_names_come_from_every_catalog() {
    let shortcut = TrayShortcut::parse("<Control><Alt><Shift><Super>t").expect("parses");
    for locale in tessera_i18n::shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let expected = ["ui-key-ctrl", "ui-key-alt", "ui-key-shift", "ui-key-super"]
            .map(|id| localizer.text(id))
            .join("+");
        assert_eq!(
            shortcut.display(&localizer),
            format!("{expected}+T"),
            "{locale}"
        );
    }
}

#[test]
fn a_missing_permission_pauses_the_icon_and_says_why_in_the_tooltip() {
    let granted = TrayMenuModel::new(true, LayoutId::Tall, vec![LayoutId::Tall]);
    let missing = granted.clone().with_permission_missing(true);
    assert!(granted.organizing());
    assert!(!missing.organizing(), "the off icon shows a paused tray");
    assert!(
        !TrayMenuModel::new(false, LayoutId::Tall, vec![LayoutId::Tall]).organizing(),
        "off by choice stays off"
    );

    for locale in tessera_i18n::shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let tooltip = missing.tooltip(&localizer);
        assert_eq!(tooltip, localizer.text("ui-tray-tooltip-permission"));
        assert_ne!(tooltip, granted.tooltip(&localizer), "{locale}");
        assert_eq!(
            state_line(&missing.tree_items(&localizer)).label,
            localizer.text("ui-tray-state-permission")
        );
    }
}
