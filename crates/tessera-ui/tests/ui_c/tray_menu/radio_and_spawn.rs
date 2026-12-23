// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn rearrange_windows_has_one_name_and_no_shortcut_hint() {
    let localizer = Localizer::with_locale("pt-BR");
    let model = TrayMenuModel::new(true, LayoutId::Tall, vec![LayoutId::Tall])
        .with_toggle_shortcut(TrayShortcut::parse("<Control><Alt>t"));
    let items = model.tree_items(&localizer);
    let rearrange = entry(&items, &TrayAction::Reevaluate);
    assert_eq!(
        rearrange.label,
        localizer.text("ui-command-reevaluate-windows")
    );
    assert_eq!(rearrange.shortcut, None);
}

/// The icon shows whether windows are organized, never the tiling switch alone.
#[test]
fn the_tray_icon_follows_organizing() {
    use tessera_ui::tray::TrayIcon;
    let model = TrayMenuModel::new(true, LayoutId::Tall, vec![LayoutId::Tall]);
    assert_eq!(model.icon(), TrayIcon::Enabled);
    assert_eq!(
        model.with_permission_missing(true).icon(),
        TrayIcon::Disabled
    );
    let off = TrayMenuModel::new(false, LayoutId::Tall, vec![LayoutId::Tall]);
    assert_eq!(off.icon(), TrayIcon::Disabled);
}

/// The offered provider is the one that shows; the provider's own tray is the fallback only
/// when none was offered or the offered one declines, never a second icon.
#[test]
fn an_offered_tray_is_spawned_first_and_the_own_one_only_when_it_declines() {
    let own = Answering::new(Ok(()));

    let none = spawn_offered(None, &own);
    assert!(none.is_ok());
    assert_eq!(own.asked(), 1);

    let offered = Answering::new(Ok(()));
    assert!(spawn_offered(Some(&offered), &own).is_ok());
    assert_eq!((offered.asked(), own.asked()), (1, 1));

    let declining = Answering::new(Err(TrayError::Unsupported("gnome")));
    assert!(spawn_offered(Some(&declining), &own).is_ok());
    assert_eq!((declining.asked(), own.asked()), (1, 2));

    let failing = Answering::new(Err(TrayError::ServiceUnavailable(
        TrayFailure::ServiceStopped,
    )));
    assert_eq!(
        spawn_offered(Some(&failing), &own).err(),
        Some(TrayError::ServiceUnavailable(TrayFailure::ServiceStopped))
    );
    assert_eq!((failing.asked(), own.asked()), (1, 2));
}

#[test]
fn a_radio_submenu_declares_every_option_as_a_member() {
    let item = TrayMenuItem::radio_submenu(
        "Pick",
        vec![
            ("A".to_owned(), TrayAction::SelectLayout(LayoutId::Tall)),
            ("B".to_owned(), TrayAction::SelectLayout(LayoutId::Wide)),
        ],
        0,
    );
    assert_eq!(item.choices, vec![0, 1]);
}

#[test]
fn the_layout_group_declares_only_its_layouts() {
    let localizer = Localizer::with_locale("en");
    let cycle = [LayoutId::Tall, LayoutId::Wide, LayoutId::Column];
    let menu = tree_items(&localizer, true, LayoutId::Wide, &cycle);

    let layouts = layout_submenu(&menu);
    assert!(layouts.children().iter().all(|child| !child.is_separator()));
    assert_eq!(layouts.choices, (0..cycle.len()).collect::<Vec<_>>());
    assert_eq!(layouts.children().len(), layouts.choices.len());
}

#[test]
fn a_greyed_layout_group_keeps_its_choices_and_children() {
    let localizer = Localizer::with_locale("en");
    let menu = TrayMenuModel::new(true, LayoutId::Tall, vec![LayoutId::Tall, LayoutId::Wide])
        .with_permission_missing(true)
        .tree_items(&localizer);

    let layouts = layout_submenu(&menu);
    assert!(!layouts.is_enabled());
    assert_eq!(layouts.choices, vec![0, 1]);
    assert_eq!(layouts.children().len(), layouts.choices.len());
}

/// What a library receives for the tray tree: the shortcut hint and the attention text arrive
/// as data of the entry, the attention in the language of the moment, and either change
/// reaches the existing peer.
#[test]
fn the_realized_entries_carry_the_hint_and_the_attention_in_the_language_of_the_moment() {
    use std::rc::Rc;
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::factory::{Position, ResolvedNode};
    use tessera_ui::toolkit::id::NodeId;
    use tessera_ui::toolkit::layout::Rect;

    let chord = TrayShortcut::parse("<Control><Alt>t");
    let model = TrayMenuModel::new(true, LayoutId::Tall, vec![LayoutId::Tall])
        .with_toggle_shortcut(chord.clone());
    let handed = |model: &TrayMenuModel, locale: &str| {
        let tree = tray_menu(model);
        let organize = tree
            .get(
                &NodeId::root(tessera_ui::toolkit::id::Surface::Tray)
                    .child("menu")
                    .child("organize"),
            )
            .expect("the menu has the organize entry")
            .clone();
        ResolvedNode::of(
            &organize,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 10,
                height: 10,
            }),
            &Localizer::with_locale(locale),
            Rc::new(DrawnValues::DEFAULT),
        )
    };

    let shortcut = handed(&model, "en");
    assert_eq!(shortcut.accelerator, chord);
    assert_eq!(shortcut.attention, None);

    let paused = model.clone().with_permission_missing(true);
    let english = handed(&paused, "en");
    let portuguese = handed(&paused, "pt-BR");
    assert_eq!(english.accelerator, None);
    assert_eq!(
        english.attention.as_deref().map(str::to_owned),
        Some(Localizer::with_locale("en").text("ui-tray-state-permission"))
    );
    assert_eq!(
        portuguese.attention.as_deref().map(str::to_owned),
        Some(Localizer::with_locale("pt-BR").text("ui-tray-state-permission"))
    );
    assert_ne!(
        english.attention, portuguese.attention,
        "a language switch rewords it"
    );
    assert_ne!(shortcut, handed(&model.with_toggle_shortcut(None), "en"));
    assert_ne!(
        shortcut, english,
        "a change of the hint or the attention updates the peer"
    );
}
