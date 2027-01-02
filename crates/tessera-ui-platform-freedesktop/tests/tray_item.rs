// SPDX-License-Identifier: GPL-3.0-or-later
//! The item the StatusNotifierItem tray publishes: pixmaps, tooltip, attention, the menu it maps
//! from the tree, and the host that spawns the offered tray first.
#![cfg(target_os = "linux")]

use std::sync::{Arc, Mutex};

use ksni::{MenuItem, Tray};
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::SectionId;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::tray::{tooltip_text, tray_items, tray_menu};
use tessera_ui::tray::{TrayAction, TrayMenuModel, TrayShortcut};

use tessera_ui_platform_freedesktop::tray_internals::PublishedTray;

fn model() -> TrayMenuModel {
    let cycle = vec![LayoutId::Tall, LayoutId::Wide, LayoutId::Maximized];
    TrayMenuModel::new(true, LayoutId::Tall, cycle)
}

/// The item as the backend publishes `model`, in English.
fn published(
    model: &TrayMenuModel,
    on_action: impl Fn(TrayAction) + Send + Sync + 'static,
) -> PublishedTray {
    let localizer = Localizer::with_locale("en");
    let tree = tray_menu(model);
    PublishedTray {
        icon: model.icon(),
        items: tray_items(&tree, &localizer),
        tooltip: tooltip_text(&tree, &localizer),
        attention: tree
            .root()
            .attention
            .as_ref()
            .map(|reason| reason.resolve(&localizer)),
        drawn: DrawnValues::DEFAULT,
        on_action: Arc::new(on_action),
    }
}

/// The pixmap edge lengths the panel receives are the core's `ICON_SIZES`, not this crate's.
#[test]
fn the_pixmaps_have_the_sizes_the_core_declares() {
    let sizes: Vec<(i32, i32)> = published(&model(), |_| {})
        .icon_pixmap()
        .iter()
        .map(|icon| (icon.width, icon.height))
        .collect();
    let declared: Vec<(i32, i32)> = tessera_ui::tray::ICON_SIZES
        .iter()
        .map(|&size| (size as i32, size as i32))
        .collect();
    assert_eq!(sizes, declared);
}

/// The words of the icon itself: the tooltip is the root of the tree, not the status
/// line the menu shows first.
#[test]
fn the_tooltip_is_the_root_of_the_tree_and_not_the_status_line() {
    let localizer = Localizer::with_locale("en");
    let tree = tray_menu(&model());
    let status = tray_items(&tree, &localizer)[0].label.clone();
    let title = published(&model(), |_| {}).tool_tip().title;

    assert_ne!(title, status, "the tooltip is not the status line");
    assert_eq!(
        title,
        tooltip_text(&tree, &localizer),
        "the tooltip is the root of the tree"
    );
}

/// The item as a whole needs the user while the root of the tree carries a reason: the
/// panel is told, and the reason is spoken as the tooltip's description.
#[test]
fn the_root_attention_of_the_tree_reaches_the_item_status_and_tooltip() {
    let localizer = Localizer::with_locale("en");
    let calm = published(&model(), |_| {});
    assert_eq!(calm.status(), ksni::Status::Active);
    assert!(calm.tool_tip().description.is_empty());

    let model = model().with_permission_missing(true);
    let blocked = published(&model, |_| {});
    let reason = tray_menu(&model)
        .root()
        .attention
        .as_ref()
        .expect("a missing grant marks the root")
        .resolve(&localizer);
    assert_eq!(blocked.status(), ksni::Status::NeedsAttention);
    assert_eq!(blocked.tool_tip().description, reason);
    assert_eq!(blocked.attention_icon_name(), blocked.icon_name());
}

/// What the tree declares is what the menu shows: kind, text, state and children of every
/// entry, in the tree's order. The words are the tree's own, never this crate's.
#[test]
fn the_menu_maps_every_entry_faithfully() {
    let localizer = Localizer::with_locale("en");
    let items = tray_items(&tray_menu(&model()), &localizer);
    let menu = published(&model(), |_| {}).menu();
    assert_eq!(menu.len(), items.len());

    let MenuItem::Standard(status) = &menu[0] else {
        panic!("the state line must be a standard item");
    };
    assert_eq!(status.label, items[0].label);
    assert!(!status.enabled);

    let MenuItem::Checkmark(organize) = &menu[1] else {
        panic!("organize must be a checkmark item");
    };
    assert_eq!(organize.label, items[1].label);
    assert!(organize.enabled);
    assert!(organize.checked);

    let MenuItem::Submenu(layouts) = &menu[3] else {
        panic!("layouts must be a submenu");
    };
    assert_eq!(layouts.label, items[3].label);
    assert_eq!(
        layouts.submenu.len(),
        items[3].submenu.len() - items[3].choices.len() + 1,
        "the choices are one radio group, the rest keep their entries"
    );
    let MenuItem::RadioGroup(group) = &layouts.submenu[0] else {
        panic!("layouts must be one radio group");
    };
    let labels: Vec<&str> = group.options.iter().map(|o| o.label.as_str()).collect();
    let declared: Vec<&str> = items[3]
        .choices
        .iter()
        .map(|&index| items[3].submenu[index].label.as_str())
        .collect();
    assert_eq!(labels, declared);
    assert!(group.options.iter().all(|option| option.enabled));
    assert_eq!(group.selected, 0);

    for index in [2, 4, 6, 7, 10] {
        assert!(
            matches!(&menu[index], MenuItem::Standard(entry) if entry.label == items[index].label)
        );
    }
    for index in [5, 9] {
        assert!(matches!(menu[index], MenuItem::Separator));
    }
    let MenuItem::Submenu(help) = &menu[8] else {
        panic!("help must be a submenu");
    };
    assert_eq!(help.label, items[8].label);
    assert_eq!(help.submenu.len(), items[8].submenu.len());
}

#[test]
fn the_organize_entry_publishes_the_configured_shortcut_as_the_dbusmenu_property() {
    let shortcut = TrayShortcut::parse("<Control><Alt><Shift>t");
    let menu = published(&model().with_toggle_shortcut(shortcut), |_| {}).menu();
    let MenuItem::Checkmark(organize) = &menu[1] else {
        panic!("organize must be a checkmark item");
    };
    assert_eq!(organize.shortcut, vec![["Control", "Alt", "Shift", "T"]]);
    // No other standard entry carries a hint.
    for index in [2, 4, 6, 7] {
        assert!(matches!(&menu[index], MenuItem::Standard(i) if i.shortcut.is_empty()));
    }

    // Unbound: the entry shows no hint.
    let menu = published(&model().with_toggle_shortcut(None), |_| {}).menu();
    assert!(matches!(&menu[1], MenuItem::Checkmark(i) if i.shortcut.is_empty()));
}

/// The entry that re-runs the arrangement is the command of the Shortcuts page: Plasma lists
/// it under the same name the page gives it.
#[test]
fn the_reevaluate_entry_is_named_as_the_shortcuts_page_names_the_command() {
    let localizer = Localizer::with_locale("en");
    let menu = published(&model(), |_| {}).menu();
    let MenuItem::Standard(entry) = &menu[4] else {
        panic!("reevaluate must be a standard item");
    };
    let command = tessera_ui::preferences::command_label(
        tessera_core::actions::ids::REEVALUATE_WINDOWS,
        &localizer,
    );
    assert_eq!(entry.label, command);
}

#[test]
fn every_entry_reports_its_action_to_the_app_callback() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&log);
    let mut item = published(&model(), move |action| sink.lock().unwrap().push(action));
    let menu = item.menu();

    let MenuItem::Checkmark(organize) = &menu[1] else {
        panic!("organize must be a checkmark item");
    };
    (organize.activate)(&mut item, None);
    let MenuItem::Submenu(layouts) = &menu[3] else {
        panic!("layouts must be a submenu");
    };
    let MenuItem::RadioGroup(group) = &layouts.submenu[0] else {
        panic!("layouts must be one radio group");
    };
    (group.select)(&mut item, 1, None);
    // An index outside the group is ignored, never a panic.
    (group.select)(&mut item, 99, None);
    let MenuItem::Submenu(help) = &menu[8] else {
        panic!("help must be a submenu");
    };
    let entries = [
        &menu[4],
        &menu[2],
        &menu[6],
        &menu[7],
        &help.submenu[0],
        &help.submenu[1],
        &help.submenu[2],
        &help.submenu[3],
        &menu[10],
    ];
    for entry in entries {
        let MenuItem::Standard(entry) = entry else {
            panic!("every other entry must be a standard item");
        };
        (entry.activate)(&mut item, None);
    }

    assert_eq!(
        *log.lock().unwrap(),
        [
            TrayAction::ToggleTiling,
            TrayAction::SelectLayout(LayoutId::Wide),
            TrayAction::Reevaluate,
            TrayAction::RestoreWindowPositions,
            TrayAction::ShowShortcuts,
            TrayAction::OpenPreferences,
            TrayAction::OpenPage(SectionId::About),
            TrayAction::CopyReport,
            TrayAction::ResetLayouts,
            TrayAction::Relaunch,
            TrayAction::Quit,
        ]
    );
}

/// The host spawns the tray the session offered before its own StatusNotifierItem one,
/// as the runtimes of every Linux UI library need.
#[test]
fn the_host_spawns_the_offered_tray_first() {
    use std::rc::Rc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use tessera_ui::TrayHost as _;
    use tessera_ui::toolkit::component::Tree;
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::tray::{NoopTrayHandle, TrayActionCallback, TrayHandle, TrayIcon};

    struct Offered(Arc<AtomicUsize>);
    impl tessera_ui::tray::TrayProvider for Offered {
        fn spawn(
            &self,
            _icon: TrayIcon,
            _tree: &Tree,
            _drawn: &DrawnValues,
            _localizer: Arc<Localizer>,
            _on_action: TrayActionCallback,
        ) -> Result<Box<dyn TrayHandle>, tessera_ui::tray::TrayError> {
            self.0.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(NoopTrayHandle))
        }
    }

    let spawned = Arc::new(AtomicUsize::new(0));
    let host = tessera_ui_platform_freedesktop::FreedesktopTrayHost::default();
    host.set_tray_backend(Rc::new(Offered(Arc::clone(&spawned))));
    let model = model();
    let handle = host.create_tray(
        model.icon(),
        &tray_menu(&model),
        Arc::new(Localizer::with_locale("en")),
        Arc::new(|_| {}),
        DrawnValues::DEFAULT,
    );

    assert!(handle.is_ok(), "{:?}", handle.err());
    assert_eq!(spawned.load(Ordering::SeqCst), 1);
}
