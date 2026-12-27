// SPDX-License-Identifier: GPL-3.0-or-later
//! The WinUI 3 provider: ranked above Win32, passed over with a typed reason when its
//! runtime is missing or its loop is not there, and measured by the Fluent table.

use std::cell::RefCell;
use tessera_ui::toolkit::component::Level;

use tessera_i18n::Localizer;
use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
use tessera_ui::provider::availability::WinUiUnavailable as Unavailable;
use tessera_ui::provider::{Platform, UiSessionFacts, UiUnavailableReason};
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::layout::{
    Direction, Frame, ShellFrame, Size, TranslationTable, Viewport, solve,
};
use tessera_ui::toolkit::names::{ControlSize, Measure, Spacing, Text};
use tessera_ui::{UiError, UiRegistry};
use tessera_ui_tables::windows::Win32Translation;
use tessera_ui_windows::provider::{FRAMEWORK_NOT_INSTALLED, IDS, RUNTIME_FILES_MISSING};
use tessera_ui_windows::{WINUI_PROVIDER_ID, WinUiProfile, WinUiProviderFactory, WinUiTranslation};

static NO_FILES: WinUiProviderFactory =
    WinUiProviderFactory::with_runtime(|| Err(Unavailable::RuntimeFilesMissing));
static NO_FRAMEWORK: WinUiProviderFactory =
    WinUiProviderFactory::with_runtime(|| Err(Unavailable::FrameworkNotInstalled));
static PRESENT: WinUiProviderFactory = WinUiProviderFactory::with_runtime(|| Ok(()));

fn registry(winui: &'static WinUiProviderFactory) -> UiRegistry {
    UiRegistry::new().register(winui)
}

/// The catalog id the refusal names; the registry holds no other provider, so the start
/// fails and no window is opened.
fn refusal(registry: &UiRegistry) -> tessera_i18n::Message {
    let facts = UiSessionFacts::new(Platform::Windows);
    let Err(UiError::NoAvailableProvider { reasons }) = registry.select(&facts) else {
        panic!("a missing runtime must refuse the start");
    };
    match reasons.as_slice() {
        [
            (
                id,
                UiUnavailableReason::Provider {
                    provider,
                    reason_id,
                    ..
                },
            ),
        ] => {
            assert_eq!(*id, WINUI_PROVIDER_ID);
            assert_eq!(*provider, WINUI_PROVIDER_ID);
            *reason_id
        }
        other => panic!("one winui reason expected, got {other:?}"),
    }
}

#[test]
fn winui_is_the_only_provider() {
    assert_eq!(registry(&PRESENT).ids(), vec![WINUI_PROVIDER_ID]);
}

#[test]
fn a_missing_runtime_refuses_with_its_reason_and_opens_nothing() {
    assert_eq!(refusal(&registry(&NO_FILES)), RUNTIME_FILES_MISSING);
    assert_eq!(refusal(&registry(&NO_FRAMEWORK)), FRAMEWORK_NOT_INSTALLED);
}

#[test]
fn an_available_runtime_opens_the_window_without_a_fallback() {
    let facts = UiSessionFacts::new(Platform::Windows);
    let selection = registry(&PRESENT).select(&facts).expect("winui opens");
    assert_eq!(selection.id, WINUI_PROVIDER_ID);
    assert!(selection.fallback.is_none());
    assert!(selection.application.catalog().is_some());
    assert!(selection.application.fatal_alert().is_some());
}

#[test]
fn every_refusal_id_is_distinct() {
    let mut ids = IDS.to_vec();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), IDS.len());
}

#[test]
fn the_fluent_table_answers_every_name_with_the_windows_11_value() {
    let (fluent, win32) = (WinUiTranslation::default(), Win32Translation);
    assert_eq!(fluent.row_cards(), win32.row_cards());
    for &name in Spacing::ALL {
        assert_eq!(fluent.spacing(name), win32.spacing(name));
    }
    for &name in ControlSize::ALL {
        assert_eq!(fluent.control_size(name), win32.control_size(name));
    }
    for &name in Text::ALL {
        assert_eq!(fluent.text(name), win32.text(name));
    }
    for &name in Measure::ALL {
        assert_eq!(fluent.metric(name), win32.metric(name));
    }
    for role in [
        ShellFrame::PageBlock,
        ShellFrame::TreeGap,
        ShellFrame::SelectorMargin,
        ShellFrame::SelectorHeight,
    ] {
        assert_eq!(fluent.shell_frame(role), win32.shell_frame(role));
    }
}

#[test]
fn winui_shell_frames_match_windows_11_layout() {
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::pages::shell::{ShellOptions, headed, shell_with};
    use tessera_ui::toolkit::component::{Tree, TreeNode};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::id::{NodeId, Surface};

    let table = WinUiTranslation::default();
    // The page-column geometry revision set the top spacing to 22; this pin trailed it.
    assert_eq!(table.shell_frame(ShellFrame::PageBlock), 22);
    assert_eq!(table.shell_frame(ShellFrame::TreeGap), 10);
    assert_eq!(table.shell_frame(ShellFrame::SelectorMargin), 18);
    assert_eq!(table.shell_frame(ShellFrame::SelectorHeight), 33);

    let shell = shell_with(
        |_| true,
        SectionId::Rules,
        Some(true),
        &ShellOptions::default(),
    );
    let window = NodeId::root(Surface::Preferences).child("window");
    let sidebar = window.child("sidebar");
    let content = window.child("content");
    let page_id = content.keyed("page", SectionId::Rules.id());
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let page_node = headed(
        TreeNode::new(page_id, NodeKind::Group),
        SectionId::Rules,
        &model,
        None,
    );
    let mut root = shell.root().clone();
    root.children
        .iter_mut()
        .find(|child| child.id == content)
        .expect("content")
        .children
        .push(page_node);
    let tree = Tree::new(root).expect("the shell ids are unique and nested");

    let viewport = Viewport {
        size: Size {
            width: 1024,
            height: 760,
        },
        compact: false,
    };
    let frames = solve(
        &tree,
        &table,
        viewport,
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, _| Size {
            width: 100,
            height: 20,
        },
    );
    let frame_of = |id: &NodeId| -> &Frame {
        frames
            .iter()
            .find(|frame| &frame.id == id)
            .expect("frame present")
    };

    let kids = &tree.get(&sidebar).expect("sidebar").children;
    assert_eq!(
        kids[1].id,
        sidebar.child("list"),
        "the list follows the search"
    );
    let search = frame_of(&kids[0].id);
    let list = frame_of(&kids[1].id);
    assert_eq!(
        list.rect.y - (search.rect.y + search.rect.height),
        table.shell_frame(ShellFrame::TreeGap)
    );
    let first_nav = frame_of(&kids[1].children[0].id);
    assert_eq!(first_nav.rect.y, list.rect.y, "the rows start at the list");

    let page = frame_of(&content);
    let first_page_child = &tree.get(&content).expect("content").children[0];
    assert_eq!(
        frame_of(&first_page_child.id).rect.y - page.rect.y,
        table.shell_frame(ShellFrame::PageBlock)
    );
}

#[test]
fn a_control_is_a_fluent_class() {
    assert_eq!(
        WinUiProfile::control(NodeKind::Switch),
        "Microsoft.UI.Xaml.Controls.ToggleSwitch"
    );
    assert_eq!(
        WinUiProfile::control(NodeKind::Dialog),
        WinUiProfile::control(NodeKind::Sheet)
    );
}

#[test]
fn winui_switch_change_reaches_configured_callback() {
    let localizer = Localizer::with_locale("en");
    let model = PreferencesModel::new(&localizer);
    let seen = RefCell::new(None);

    let (result, refreshed, open_windows) = tessera_ui_windows::dispatch_preferences_change(
        PreferencesChange::SetTilingEnabled(true),
        &|change| {
            *seen.borrow_mut() = Some(change);
            Ok(())
        },
        &|| model.clone(),
        &|| OpenWindows::Unsupported,
    );

    assert!(result.is_ok());
    assert!(matches!(
        seen.into_inner(),
        Some(PreferencesChange::SetTilingEnabled(true))
    ));
    assert_eq!(refreshed.locale, model.locale);
    assert_eq!(open_windows, OpenWindows::Unsupported);
}
#[test]
fn app_notification_payload_uses_the_core_notification_text() {
    let tree = tessera_ui::toolkit::tray::notification_of(
        "Tessera",
        tessera_ui::hud::HudNotice::told(Level::Info, "Window moved"),
    );
    let localizer = Localizer::with_locale("ja");

    let payload = tessera_ui_platform_windows::notification::AppNotificationPayload::from_tree(
        &tree, &localizer,
    )
    .expect("core notification card has payload");

    assert_eq!(payload.title(), "Tessera");
    assert_eq!(payload.body(), "Window moved");
}

#[test]
fn winui_tray_menu_realizes_the_neutral_tree_in_order() {
    use tessera_core::layout::LayoutId;
    use tessera_ui::toolkit::tray::{tray_items, tray_menu};
    use tessera_ui::tray::TrayMenuModel;

    let model = TrayMenuModel::new(true, LayoutId::Grid, vec![LayoutId::Grid, LayoutId::Tall]);
    let tree = tray_menu(&model);
    let localizer = Localizer::with_locale("en");
    let items = tray_items(&tree, &localizer);

    assert!(!items.is_empty(), "the menu declares entries");
    assert!(!items[0].is_separator, "the status line leads the menu");
    assert!(
        !items[0].label.is_empty(),
        "the status line carries its text"
    );
    assert!(
        items.iter().any(|item| item.is_separator),
        "separators keep the menu's groups"
    );
    for separator in items.iter().filter(|item| item.is_separator) {
        assert!(!separator.enabled, "a separator is never activated");
        assert!(separator.label.is_empty(), "a separator has no text");
    }
}

#[test]
fn winui_tray_layout_entries_are_one_single_choice_submenu() {
    use tessera_core::layout::LayoutId;
    use tessera_ui::toolkit::tray::{tray_items, tray_menu};
    use tessera_ui::tray::TrayMenuModel;

    let model = TrayMenuModel::new(true, LayoutId::Grid, vec![LayoutId::Grid, LayoutId::Tall]);
    let localizer = Localizer::with_locale("en");
    let items = tray_items(&tray_menu(&model), &localizer);

    let layouts = items
        .iter()
        .find(|item| item.submenu.iter().any(|entry| entry.layout.is_some()))
        .expect("the layout submenu is declared");
    assert!(
        !layouts.choices.is_empty(),
        "the layouts are a single choice"
    );
    assert_eq!(
        layouts.choices.len(),
        layouts
            .submenu
            .iter()
            .filter(|entry| entry.layout.is_some())
            .count(),
        "each layout entry is a choice"
    );
    assert!(
        layouts
            .submenu
            .iter()
            .filter(|entry| entry.layout.is_some())
            .all(|entry| entry.action.is_some()),
        "each layout entry carries its action"
    );
}

#[test]
fn winui_tray_tooltip_is_worded_in_the_locale() {
    use tessera_core::layout::LayoutId;
    use tessera_ui::toolkit::tray::{tooltip_text, tray_menu};
    use tessera_ui::tray::TrayMenuModel;

    let model = TrayMenuModel::new(true, LayoutId::Grid, vec![LayoutId::Grid]);
    let tree = tray_menu(&model);
    let english = tooltip_text(&tree, &Localizer::with_locale("en"));
    let japanese = tooltip_text(&tree, &Localizer::with_locale("ja"));

    assert!(!english.is_empty() && !japanese.is_empty());
    assert_ne!(english, japanese, "the tray tooltip follows the locale");
}

#[test]
fn winui_notification_card_round_trips_title_and_body() {
    use tessera_core::layout::LayoutId;
    use tessera_ui::toolkit::tray::{notification_of, notification_text, tray_menu};
    use tessera_ui::tray::TrayMenuModel;

    let localizer = Localizer::with_locale("en");
    let card = notification_of(
        "Tessera",
        tessera_ui::hud::HudNotice::told(Level::Info, "Window moved"),
    );
    assert_eq!(
        notification_text(&card, &localizer),
        Some(("Tessera".to_owned(), "Window moved".to_owned()))
    );

    let menu = tray_menu(&TrayMenuModel::new(
        true,
        LayoutId::Grid,
        vec![LayoutId::Grid],
    ));
    assert_eq!(
        notification_text(&menu, &localizer),
        None,
        "a menu is no card"
    );
}

#[test]
fn winui_tray_layout_label_uses_monitor_name_or_layout_fallback() {
    use tessera_core::layout::LayoutId;
    use tessera_ui::toolkit::tray::{tray_items, tray_menu};
    use tessera_ui::tray::{TrayLayoutPlace, TrayMenuModel};

    let localizer = Localizer::with_locale("en");

    // With no place, the layout submenu reads "Layout: <layout>".
    let fallback = tray_items(
        &tray_menu(&TrayMenuModel::new(
            true,
            LayoutId::Grid,
            vec![LayoutId::Grid],
        )),
        &localizer,
    );
    let fallback_label = &fallback
        .iter()
        .find(|item| item.submenu.iter().any(|entry| entry.layout.is_some()))
        .expect("the layout submenu is declared")
        .label;
    assert!(
        fallback_label.starts_with("Layout: "),
        "the fallback reads Layout: <layout>, got {fallback_label:?}"
    );

    // With a monitor place, it reads "Layout in <monitor>".
    let monitored = tray_items(
        &tray_menu(
            &TrayMenuModel::new(true, LayoutId::Grid, vec![LayoutId::Grid])
                .with_layout_place(Some(TrayLayoutPlace::Monitor("HDMI-1".to_owned()))),
        ),
        &localizer,
    );
    let monitored_label = &monitored
        .iter()
        .find(|item| item.submenu.iter().any(|entry| entry.layout.is_some()))
        .expect("the layout submenu is declared")
        .label;
    assert!(
        monitored_label.starts_with("Layout in "),
        "the monitor place reads Layout in <where>, got {monitored_label:?}"
    );
    assert!(
        monitored_label.contains("HDMI-1"),
        "the monitor name is the place, got {monitored_label:?}"
    );
}

#[test]
fn winui_tray_shortcut_uses_system_key_name() {
    use tessera_core::layout::LayoutId;
    use tessera_ui::toolkit::tray::{tray_items, tray_menu};
    use tessera_ui::tray::{TrayMenuModel, TrayShortcut};

    let localizer = Localizer::with_locale("en");
    let shortcut = TrayShortcut::parse("<Control><Shift>t").expect("the accelerator parses");
    let model = TrayMenuModel::new(true, LayoutId::Grid, vec![LayoutId::Grid])
        .with_toggle_shortcut(Some(shortcut.clone()));
    let items = tray_items(&tray_menu(&model), &localizer);

    // The hint rides the "Organize windows" entry; it is decoration, not a registered
    // shortcut, so the tree carries it but never acts on it.
    let hinted = items
        .iter()
        .find(|item| item.shortcut.is_some())
        .expect("a menu entry carries the configured hint");
    assert_eq!(
        hinted.shortcut.as_ref().map(|s| s.display(&localizer)),
        Some(shortcut.display(&localizer)),
        "the displayed hint is the system key name of the configured key"
    );
    assert_eq!(
        hinted.shortcut.as_ref().map(|s| s.key.as_str()),
        Some("t"),
        "the hint keeps the accelerator's key"
    );
}

/// Task 4.2: an available toast service delivers the card payload once and the
/// HUD stays silent. The toast stand-in is the landed core recording backend
/// contract (`try_notify` over `NotificationStrategy`); no new WinUI delivery
/// API is introduced here — native `AppNotificationManager` proof stays a
/// Windows-runner readback (`UNRUN` without one).
#[test]
fn winui_notification_uses_app_notification_manager_when_available() {
    use std::rc::Rc;
    use tessera_settings::NotificationStyle;
    use tessera_ui::hud::HudNotice;
    use tessera_ui::notification::{NotificationError, NotificationStrategy, Notifier};

    struct Recorder {
        delivers: bool,
        seen: RefCell<Vec<(String, String)>>,
    }
    impl NotificationStrategy for Recorder {
        fn try_deliver(&self, title: &str, notice: &HudNotice) -> Result<(), NotificationError> {
            self.seen
                .borrow_mut()
                .push((title.to_owned(), notice.text.clone()));
            if self.delivers {
                Ok(())
            } else {
                Err(NotificationError::DeliveryFailed("down".to_owned()))
            }
        }
    }

    let localizer = Localizer::with_locale("en");
    let card = tessera_ui::toolkit::tray::notification_of(
        "Tessera",
        tessera_ui::hud::HudNotice::told(Level::Info, "Window moved"),
    );
    let payload = tessera_ui_platform_windows::notification::AppNotificationPayload::from_tree(
        &card, &localizer,
    )
    .expect("the card resolves a toast payload");
    assert_eq!(payload.title(), "Tessera");
    assert_eq!(payload.body(), "Window moved");

    let system = Rc::new(Recorder {
        delivers: true,
        seen: RefCell::new(Vec::new()),
    });
    let hud = Rc::new(Recorder {
        delivers: true,
        seen: RefCell::new(Vec::new()),
    });
    let outcome = Notifier::with_strategies(NotificationStyle::System, system.clone(), hud.clone())
        .try_notify(Level::Info, payload.title(), payload.body(), &localizer);

    assert!(
        matches!(outcome, Ok(None)),
        "an available toast reports direct delivery, got {outcome:?}"
    );
    assert_eq!(
        system.seen.borrow().len(),
        1,
        "one toast call with the card payload"
    );
    assert_eq!(system.seen.borrow()[0].1, "Window moved");
    assert!(
        hud.seen.borrow().is_empty(),
        "no HUD duplicate while the toast lands"
    );
}

/// Task 4.4: an unavailable toast service hands the identical payload to the
/// shared HUD, and a double failure propagates instead of going silent. The
/// shared HUD post API itself is not landed (peer-surfaces 4.1/4.2 open), so
/// this pins payload parity through the landed `Notifier` fallback contract;
/// native HUD delivery proof stays `UNRUN` without the Windows runner.
#[test]
fn winui_notification_falls_back_to_hud_with_identical_payload() {
    use std::rc::Rc;
    use tessera_settings::NotificationStyle;
    use tessera_ui::hud::HudNotice;
    use tessera_ui::notification::{NotificationError, NotificationStrategy, Notifier};

    struct Recorder {
        delivers: bool,
        seen: RefCell<Vec<(String, String)>>,
    }
    impl NotificationStrategy for Recorder {
        fn try_deliver(&self, title: &str, notice: &HudNotice) -> Result<(), NotificationError> {
            self.seen
                .borrow_mut()
                .push((title.to_owned(), notice.text.clone()));
            if self.delivers {
                Ok(())
            } else {
                Err(NotificationError::DeliveryFailed("down".to_owned()))
            }
        }
    }

    let localizer = Localizer::with_locale("en");
    let card = tessera_ui::toolkit::tray::notification_of(
        "Tessera",
        tessera_ui::hud::HudNotice::told(Level::Info, "Window moved"),
    );
    let payload = tessera_ui_platform_windows::notification::AppNotificationPayload::from_tree(
        &card, &localizer,
    )
    .expect("the card resolves a toast payload");

    // Toast down, HUD up: the HUD receives the value-equal payload and the
    // toast failure is carried out, never swallowed.
    let system = Rc::new(Recorder {
        delivers: false,
        seen: RefCell::new(Vec::new()),
    });
    let hud = Rc::new(Recorder {
        delivers: true,
        seen: RefCell::new(Vec::new()),
    });
    let outcome = Notifier::with_strategies(NotificationStyle::System, system.clone(), hud.clone())
        .try_notify(Level::Info, payload.title(), payload.body(), &localizer);
    assert!(
        matches!(outcome, Ok(Some(_))),
        "a caught fallback still reports the toast failure, got {outcome:?}"
    );
    assert_eq!(
        system.seen.borrow().len(),
        1,
        "the toast was offered the payload first"
    );
    assert_eq!(
        hud.seen.borrow().len(),
        1,
        "one HUD call only when the toast is unavailable"
    );
    assert_eq!(
        hud.seen.borrow()[0],
        system.seen.borrow()[0],
        "the HUD receives the identical payload"
    );

    // Both down: the toast failure propagates; nothing claims delivery.
    let system_down = Rc::new(Recorder {
        delivers: false,
        seen: RefCell::new(Vec::new()),
    });
    let hud_down = Rc::new(Recorder {
        delivers: false,
        seen: RefCell::new(Vec::new()),
    });
    let outcome = Notifier::with_strategies(NotificationStyle::System, system_down, hud_down)
        .try_notify(Level::Info, payload.title(), payload.body(), &localizer);
    assert!(
        outcome.is_err(),
        "a double failure must not become silent success, got {outcome:?}"
    );
}
