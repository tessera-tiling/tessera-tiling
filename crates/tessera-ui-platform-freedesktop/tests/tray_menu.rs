// SPDX-License-Identifier: GPL-3.0-or-later
//! The mapping of the neutral tray menu onto ksni (dbusmenu) entries.
#![cfg(target_os = "linux")]

use ksni::MenuItem;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::tray::{tray_items, tray_menu};
use tessera_ui::tray::TrayMenuModel;

use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::tray::{TrayAction, TrayMenuItem};
use tessera_ui_platform_freedesktop::tray_internals::{Activate, map_menu};

struct Probe;

impl Activate for Probe {
    fn activate(&mut self, _: TrayAction) {}
}

fn map(items: &[TrayMenuItem]) -> Vec<MenuItem<Probe>> {
    map_menu(items, &DrawnValues::DEFAULT)
}

fn radio_group(submenu: TrayMenuItem) -> ksni::menu::RadioGroup<Probe> {
    let MenuItem::SubMenu(submenu) = map(&[submenu]).remove(0) else {
        panic!("a single-choice group is a submenu");
    };
    match submenu.submenu.into_iter().next() {
        Some(MenuItem::RadioGroup(group)) => group,
        _ => panic!("the submenu opens with one radio group"),
    }
}

fn layout_choices() -> Vec<(String, TrayAction)> {
    [("Tall", LayoutId::Tall), ("Wide", LayoutId::Wide)]
        .map(|(label, id)| (label.to_owned(), TrayAction::SelectLayout(id)))
        .into()
}

/// The tree greys the layout submenu when the system withholds what tiling needs: the
/// entries it holds stay in the menu, because what it holds is the tree's and only the
/// state of the entry itself is greyed.
#[test]
fn a_greyed_submenu_keeps_the_entries_the_tree_gives_it() {
    let localizer = Localizer::with_locale("en");
    let model = TrayMenuModel::new(true, LayoutId::Grid, [LayoutId::Tall, LayoutId::Grid])
        .with_permission_missing(true);
    let tree = tray_menu(&model);
    let menu = map(&tray_items(&tree, &localizer));

    let MenuItem::SubMenu(layouts) = &menu[2] else {
        panic!("the layouts stay a submenu");
    };
    assert!(!layouts.enabled, "the tree greys the submenu");
    assert_eq!(layouts.submenu.len(), 1, "the layouts are one radio group");
}

#[test]
fn the_layout_submenu_keeps_its_single_choice_mark() {
    let localizer = Localizer::with_locale("en");
    let items = tray_items(
        &tray_menu(&tessera_ui::tray::TrayMenuModel::new(
            true,
            LayoutId::Grid,
            [LayoutId::Tall, LayoutId::Grid],
        )),
        &localizer,
    );
    let menu = map(&items);
    let MenuItem::SubMenu(layouts) = &menu[2] else {
        panic!("layouts must be a submenu");
    };
    let MenuItem::RadioGroup(group) = &layouts.submenu[0] else {
        panic!("the layouts open with one radio group");
    };
    assert_eq!(group.options.len(), 2, "only the layouts are choices");
    assert_eq!(group.selected, 1, "the layout in use stays marked");
    assert!(
        group
            .options
            .iter()
            .all(|option| option.icon_data.starts_with(b"\x89PNG\r\n\x1a\n")),
        "each layout carries its thumbnail"
    );
    assert_eq!(
        layouts.submenu.len(),
        1,
        "the submenu is only the radio group"
    );
}

#[test]
fn underscores_in_labels_are_escaped_for_dbus_menu() {
    let menu = map(&[TrayMenuItem::action("a_b", TrayAction::Quit)]);
    assert!(matches!(&menu[0], MenuItem::Standard(i) if i.label == "a__b"));
}

#[test]
fn a_single_choice_group_without_a_checked_option_selects_nothing() {
    let group = radio_group(TrayMenuItem::radio_submenu("Layout", layout_choices(), 9));
    assert_eq!(group.selected, 2, "none checked: past the end");
}

#[test]
fn a_disabled_option_of_a_single_choice_group_stays_disabled() {
    let mut layouts = TrayMenuItem::radio_submenu("Layout", layout_choices(), 0);
    layouts.submenu[1].enabled = false;
    let group = radio_group(layouts);
    let enabled: Vec<bool> = group.options.iter().map(|option| option.enabled).collect();
    assert_eq!(enabled, [true, false]);
}

/// The tree names no radio group, only which children are choices: a choice that does not
/// open the submenu is still a group, and what follows it keeps its place.
#[test]
fn the_choices_group_where_the_tree_places_them() {
    let mut submenu = TrayMenuItem::radio_submenu("Layout", layout_choices(), 0);
    submenu
        .submenu
        .insert(0, TrayMenuItem::action("First", TrayAction::Quit));
    for choice in &mut submenu.choices {
        *choice += 1;
    }
    let MenuItem::SubMenu(mapped) = map(&[submenu]).remove(0) else {
        panic!("a submenu stays a submenu");
    };

    assert!(matches!(&mapped.submenu[0], MenuItem::Standard(first) if first.label == "First"));
    assert!(matches!(&mapped.submenu[1], MenuItem::RadioGroup(group) if group.options.len() == 2));
}

/// An entry the tree marks for attention carries the dbusmenu warning disposition, and only
/// that one does.
#[test]
fn an_entry_the_tree_marks_for_attention_is_a_warning() {
    let localizer = Localizer::with_locale("en");
    let tree = tray_menu(
        &TrayMenuModel::new(true, LayoutId::Grid, [LayoutId::Grid]).with_permission_missing(true),
    );
    let menu = map(&tray_items(&tree, &localizer));

    assert!(matches!(&menu[1], MenuItem::Standard(organize)
        if organize.disposition == ksni::menu::Disposition::Warning));
    assert!(matches!(&menu[3], MenuItem::Standard(reevaluate)
        if reevaluate.disposition == ksni::menu::Disposition::Normal));
}

/// A locked custom layout keeps its place in the layout submenu, beside one ordinary entry that
/// asks for the Pro page when it is activated.
#[test]
fn the_entry_that_opens_the_pro_page_is_activated_from_the_layout_submenu() {
    use std::cell::RefCell;
    use std::rc::Rc;
    use tessera_ui::extension::FeatureGate;
    use tessera_ui::preferences::navigation::{
        APPLICATION_ICON, ContributedSection, NavGroup, SectionAnchors, SectionDescriptor,
        SectionId, register_sections,
    };

    // The Pro page is contributed: the tray routes to whichever section holds the slug `pro`.
    static PRO: SectionDescriptor = SectionDescriptor {
        id: SectionId::Contributed(ContributedSection::of(&PRO)),
        slug: "pro",
        title_id: tessera_i18n::ids::UI_TAB_APPLICATION,
        header_description_id: tessera_i18n::ids::UI_HEADER_DESC_APPLICATION,
        icon_name: APPLICATION_ICON,
        glyph: "",
        group: NavGroup::Contributed(tessera_i18n::ids::UI_SECTION_INTEGRATION),
        anchors: SectionAnchors::Controls(&[]),
        requires: None,
        offered: |_| true,
    };
    static CONTRIBUTED: [&SectionDescriptor; 1] = [&PRO];
    register_sections(&CONTRIBUTED).expect("the slug pro is free");

    struct Record(Rc<RefCell<Vec<TrayAction>>>);
    impl Activate for Record {
        fn activate(&mut self, action: TrayAction) {
            self.0.borrow_mut().push(action);
        }
    }

    let model = TrayMenuModel::new(true, LayoutId::Grid, [LayoutId::Tall, LayoutId::Grid])
        .with_custom_layouts(vec!["spiral".to_owned()], None, FeatureGate::Locked);
    let mut menu = map_menu::<Record>(
        &tray_items(&tray_menu(&model), &Localizer::with_locale("en")),
        &DrawnValues::DEFAULT,
    );
    let MenuItem::SubMenu(layouts) = &mut menu[2] else {
        panic!("the layouts stay a submenu");
    };
    let mut route = layouts.submenu.iter_mut().filter_map(|item| match item {
        MenuItem::Standard(item) if item.label.contains("Requires Pro") => Some(item),
        _ => None,
    });
    let item = route.next().expect("the submenu holds the entry");
    assert!(item.enabled, "the entry can be activated");
    let seen = Rc::new(RefCell::new(Vec::new()));
    (item.activate)(&mut Record(Rc::clone(&seen)));
    assert!(route.next().is_none(), "the submenu holds one such entry");
    assert_eq!(seen.take(), [TrayAction::OpenPage(PRO.id)]);
}
