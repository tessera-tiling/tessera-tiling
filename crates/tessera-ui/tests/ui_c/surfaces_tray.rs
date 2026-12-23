// SPDX-License-Identifier: GPL-3.0-or-later
//! The tray menu and the desktop notification declared once as trees: the entries in their
//! order, with their kind, role, enabled state and check mark, and every text a catalog id
//! with its arguments.

use std::fmt::Write as _;

use tessera_core::layout::LayoutId;
use tessera_core::overflow::OverflowPolicy;
use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::APP_NAME;
use tessera_ui::hud::HudMessage;
use tessera_ui::toolkit::component::{NodeKind, NodeState, TextArg, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::tray::{notification, tooltip_text, tray_menu};
use tessera_ui::tray::{TrayLayoutPlace, TrayMenuModel, TrayProfiles, TrayShortcut};

fn model() -> TrayMenuModel {
    TrayMenuModel::new(true, LayoutId::Grid, vec![LayoutId::Grid, LayoutId::Bsp])
}

/// The layout in force is one value in the tree: the menu root carries the thumbnail the panel
/// indicator draws, and the entry that stands for the layout carries the same one.
#[test]
fn the_menu_root_and_the_layout_entry_carry_the_same_thumbnail() {
    let tree = tray_menu(&model());
    let thumbnail = node(&tree, "tray/menu")
        .miniature
        .as_ref()
        .expect("the menu root carries the thumbnail the indicator draws")
        .clone();
    assert_eq!(thumbnail.layout, LayoutId::Grid);
    assert_eq!(
        node(&tree, "tray/menu/layout/layout:layout-grid").miniature,
        Some(thumbnail),
        "the entry that stands for the layout in force shows the same thumbnail"
    );
    assert_eq!(
        node(&tree, "tray/menu/layout/layout:layout-bsp").miniature,
        None,
        "an entry that stands for another layout carries no thumbnail of it"
    );
}

fn messages() -> Vec<HudMessage<'static>> {
    vec![
        HudMessage::LayoutChanged(LayoutId::Grid),
        HudMessage::LayoutChangedIn {
            layout: LayoutId::Grid,
            detail: "Mail · 3 windows",
        },
        HudMessage::CardDetail {
            place: "Mail",
            windows: "3 windows",
        },
        HudMessage::ScopeChanged("Mail"),
        HudMessage::ArrangementChanged("Manual"),
        HudMessage::GeometryAdjusted {
            requested: "1280x800",
            effective: "1276x796",
        },
        HudMessage::GeometryRejected {
            layout: LayoutId::Bsp,
        },
        HudMessage::WindowCount(3),
        HudMessage::WindowNotPlaced { app: "Firefox" },
        HudMessage::McpAgentsChanged(2),
        HudMessage::OverflowApplied {
            policy: OverflowPolicy::Float,
            window: "Files",
        },
        HudMessage::PermissionRevoked,
        HudMessage::PermissionGranted,
        HudMessage::FocusFollowsMouseChanged(true),
        HudMessage::FocusFollowsMouseChanged(false),
    ]
}

fn node<'a>(tree: &'a Tree, id: &str) -> &'a TreeNode {
    tree.nodes()
        .find(|node| node.id.to_string() == id)
        .unwrap_or_else(|| panic!("{id} is in the tree"))
}

fn outline(node: &TreeNode, depth: usize, out: &mut String) {
    write!(
        out,
        "{}{} {:?} {:?}",
        "  ".repeat(depth),
        node.id,
        node.kind,
        node.role
    )
    .unwrap();
    if !node.enabled {
        out.push_str(" disabled");
    }
    if let NodeState::Checked(checked) = node.state {
        write!(out, " checked={checked}").unwrap();
    }
    if let Some(shortcut) = &node.accelerator {
        write!(out, " accelerator={}", shortcut.dbusmenu_keys().join("+")).unwrap();
    }
    if let Some(reason) = &node.attention {
        write!(out, " attention={}", reason.id).unwrap();
    }
    if let Some(text) = &node.text {
        write!(out, " {}", text.id).unwrap();
        for (name, value) in &text.args {
            match value {
                TextArg::Count(count) => write!(out, " {name}={count}"),
                TextArg::Data(data) => write!(out, " {name}={data:?}"),
                TextArg::Shortcut(data) => write!(out, " {name}={data:?}"),
                TextArg::Text(inner) => write!(out, " {name}=<{}>", inner.id),
                TextArg::Lines(lines) => write!(
                    out,
                    " {name}=<{}>",
                    lines
                        .iter()
                        .map(|line| line.id.clone())
                        .collect::<Vec<_>>()
                        .join("|")
                ),
            }
            .unwrap();
        }
    }
    out.push('\n');
    for child in &node.children {
        outline(child, depth + 1, out);
    }
}

fn outlined(trees: &[(String, Tree)]) -> String {
    let mut out = String::new();
    for (name, tree) in trees {
        writeln!(out, "# {name}").unwrap();
        outline(tree.root(), 0, &mut out);
    }
    out
}

#[test]
fn the_tray_menu_golden_covers_the_state_the_place_and_the_custom_layouts() {
    let organizing = model();
    let shortcuts = model().with_toggle_shortcut(TrayShortcut::parse("<Control><Alt>t"));
    let paused = shortcuts.clone().with_permission_missing(true);
    let off = TrayMenuModel::new(false, LayoutId::Grid, vec![LayoutId::Grid, LayoutId::Bsp]);
    let placed = model()
        .with_layout_place(Some(TrayLayoutPlace::Workspace {
            index: 1,
            name: Some("Mail".to_owned()),
        }))
        .with_custom_layouts(
            vec!["ripple".to_owned(), "spiral".to_owned()],
            Some("spiral".to_owned()),
            tessera_ui::extension::FeatureGate::Available,
        );
    let numbered = model().with_layout_place(Some(TrayLayoutPlace::Workspace {
        index: 1,
        name: None,
    }));
    let monitor = model().with_layout_place(Some(TrayLayoutPlace::Monitor("HDMI-1".to_owned())));

    insta::assert_snapshot!(
        "tray_menu",
        outlined(&[
            ("organizing".to_owned(), tray_menu(&organizing)),
            ("shortcuts".to_owned(), tray_menu(&shortcuts)),
            ("permission missing".to_owned(), tray_menu(&paused)),
            ("tiling off".to_owned(), tray_menu(&off)),
            ("place and custom layouts".to_owned(), tray_menu(&placed)),
            ("numbered workspace".to_owned(), tray_menu(&numbered)),
            ("monitor".to_owned(), tray_menu(&monitor)),
        ])
    );
}

#[test]
fn a_shortcut_and_the_missing_grant_are_node_data_of_the_entry_never_children() {
    let toggle = TrayShortcut::parse("<Control><Alt>t");
    let model = model().with_toggle_shortcut(toggle.clone());
    let organizing = tray_menu(&model);
    let organize = node(&organizing, "tray/menu/organize");
    assert_eq!(organize.accelerator, toggle);
    assert!(organize.attention.is_none());
    assert!(organize.children.is_empty());
    assert!(
        node(&organizing, "tray/menu/reevaluate")
            .accelerator
            .is_none()
    );
    assert!(
        node(&organizing, "tray/menu/preferences")
            .accelerator
            .is_none()
    );

    // The entry only opens the page that gives the grant: it shows why, and no shortcut.
    let paused = tray_menu(&model.with_permission_missing(true));
    let organize = node(&paused, "tray/menu/organize");
    assert_eq!(
        organize.attention.as_ref().map(|reason| reason.id.as_str()),
        Some("ui-tray-state-permission")
    );
    assert!(organize.accelerator.is_none());
    assert!(organize.children.is_empty());
    let label = |tree: &Tree| node(tree, "tray/menu/organize").text.clone().unwrap().id;
    assert_eq!(label(&organizing), "ui-tray-organize");
    assert_eq!(label(&paused), "ui-tray-give-permission");
}

#[test]
fn the_notification_golden_covers_every_announcement() {
    let trees = messages()
        .into_iter()
        .map(|message| (message.message().as_str().to_owned(), notification(message)))
        .collect::<Vec<_>>();
    insta::assert_snapshot!("notification", outlined(&trees));
}

#[test]
fn a_separator_is_the_entry_without_text_that_nobody_can_act_on() {
    let tree = tray_menu(&model());
    for id in ["tray/menu/separator-windows", "tray/menu/separator-quit"] {
        let separator = node(&tree, id);
        assert_eq!(separator.kind, NodeKind::MenuItem, "{id}");
        assert!(separator.text.is_none(), "{id}");
        assert!(!separator.enabled, "{id}");
    }
}

#[test]
fn a_missing_grant_pauses_the_menu_and_a_custom_layout_takes_the_check_mark() {
    let paused = tray_menu(&model().with_permission_missing(true));
    assert_eq!(
        node(&paused, "tray/menu/state").text.as_ref().unwrap().id,
        "ui-tray-state-permission"
    );
    assert_eq!(
        node(&paused, "tray/menu/organize").state,
        NodeState::Checked(false)
    );
    assert!(!node(&paused, "tray/menu/layout").enabled);
    assert!(!node(&paused, "tray/menu/reevaluate").enabled);
    // The item as a whole asks for attention while the grant is missing; an unpaused menu asks
    // for none.
    assert_eq!(
        paused
            .root()
            .attention
            .as_ref()
            .map(|reason| reason.id.as_str()),
        Some("ui-tray-state-permission")
    );
    assert!(tray_menu(&model()).root().attention.is_none());

    let custom = tray_menu(&model().with_custom_layouts(
        vec!["spiral".to_owned()],
        Some("spiral".to_owned()),
        tessera_ui::extension::FeatureGate::Available,
    ));
    assert_eq!(
        node(&custom, "tray/menu/layout/layout:layout-grid").state,
        NodeState::Checked(false)
    );
    assert_eq!(
        node(&custom, "tray/menu/layout/custom:spiral").state,
        NodeState::Checked(true)
    );
}

#[test]
fn the_notification_is_named_by_the_application_in_every_catalog() {
    let tree = notification(HudMessage::LayoutChanged(LayoutId::Grid));
    assert_eq!(
        tree.root().id,
        NodeId::root(Surface::Notification).child("notification")
    );
    assert_eq!(tree.root().kind, NodeKind::Notification);
    for locale in shipped_locales() {
        let title = tree
            .root()
            .text
            .as_ref()
            .expect("the card is named")
            .resolve(&Localizer::with_locale(locale));
        assert_eq!(title, APP_NAME, "{locale}");
    }
}

#[test]
fn every_text_reads_as_its_catalog_message_in_every_locale() {
    let mut trees = vec![tray_menu(&model().with_custom_layouts(
        vec!["spiral".to_owned()],
        Some("spiral".to_owned()),
        tessera_ui::extension::FeatureGate::Available,
    ))];
    trees.extend(messages().into_iter().map(notification));

    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for tree in &trees {
            for node in tree.nodes() {
                let Some(text) = &node.text else { continue };
                let shown = text.resolve(&localizer);
                // A missing message resolves to its own id.
                assert_ne!(shown, text.id, "{} in {locale}", node.id);
                assert!(!shown.is_empty(), "{} in {locale}", node.id);
            }
        }
    }
}

#[test]
fn a_custom_layout_is_named_by_the_script_the_user_wrote() {
    let tree = tray_menu(&model().with_custom_layouts(
        vec!["spiral".to_owned()],
        Some("spiral".to_owned()),
        tessera_ui::extension::FeatureGate::Available,
    ));
    let text = node(&tree, "tray/menu/layout/custom:spiral")
        .text
        .as_ref()
        .expect("the entry is named");
    assert_eq!(text.id, "ui-verbatim");
    assert_eq!(text.args, [("value", TextArg::Data("spiral".to_owned()))]);
    assert!(
        text.resolve(&Localizer::with_locale("ja"))
            .contains("spiral"),
        "the script keeps its name in every language"
    );
}

#[test]
fn tooltip_falls_back_to_the_product_name() {
    let id = NodeId::root(Surface::Tray).child("menu");
    let tree = Tree::new(TreeNode::new(id, NodeKind::TrayMenu)).expect("the tray menu is valid");
    assert_eq!(tooltip_text(&tree, &Localizer::with_locale("en")), APP_NAME);
}

fn profiles(manual: Option<&str>, locked: bool) -> TrayProfiles {
    TrayProfiles {
        names: vec!["docked".into(), "evening".into()],
        manual: manual.map(str::to_owned),
        locked,
    }
}

/// The Profile submenu follows the layouts: Automatic, then each profile by the name the user
/// gave it, one of them checked, each choosing itself.
#[test]
fn the_profile_submenu_offers_automatic_and_each_profile_as_one_choice() {
    use tessera_ui::tray::TrayAction;
    let tree = tray_menu(&model().with_profiles(Some(profiles(Some("evening"), false))));
    let ids: Vec<String> = tree
        .root()
        .children
        .iter()
        .map(|child| child.id.to_string())
        .collect();
    let at = ids
        .iter()
        .position(|id| id == "tray/menu/profile")
        .expect("the menu has the Profile submenu");
    assert_eq!(ids[at - 1], "tray/menu/layout", "{ids:?}");
    let submenu = node(&tree, "tray/menu/profile");
    assert_eq!(
        submenu.text,
        Some(TextRef::new(tessera_i18n::ids::UI_TRAY_PROFILE))
    );
    let rows: Vec<(Option<TrayAction>, NodeState, bool)> = submenu
        .children
        .iter()
        .map(|child| (child.action.clone(), child.state.clone(), child.enabled))
        .collect();
    assert_eq!(
        rows,
        [
            (
                Some(TrayAction::UseProfile(None)),
                NodeState::Checked(false),
                true
            ),
            (
                Some(TrayAction::UseProfile(Some("docked".into()))),
                NodeState::Checked(false),
                true
            ),
            (
                Some(TrayAction::UseProfile(Some("evening".into()))),
                NodeState::Checked(true),
                true
            ),
        ]
    );
    assert_eq!(submenu.choices.len(), 3, "one single choice");
    assert_eq!(
        submenu.children[1].text,
        Some(TextRef::verbatim("docked".to_owned()))
    );
    let automatic = tray_menu(&model().with_profiles(Some(profiles(None, false))));
    assert_eq!(
        node(&automatic, "tray/menu/profile").children[0].state,
        NodeState::Checked(true),
        "no profile chosen by hand checks Automatic"
    );
}

/// Where profiles are not offered at all, the menu has no Profile submenu.
#[test]
fn without_profiles_on_offer_the_menu_has_no_profile_submenu() {
    let tree = tray_menu(&model().with_profiles(None));
    assert!(
        !tree
            .nodes()
            .any(|node| node.id.to_string() == "tray/menu/profile"),
        "no Profile submenu"
    );
    assert_eq!(tray_menu(&model()), tree, "None is the default");
}

/// The core menu has no window-session submenu: an extension contributes it.
#[test]
fn the_core_menu_has_no_restore_session_submenu() {
    use tessera_ui::extension::FeatureGate;
    let tree =
        tray_menu(&model().with_window_sessions(FeatureGate::Available, vec!["work".to_owned()]));
    assert!(
        !tree
            .nodes()
            .any(|node| node.id.to_string().contains("restore-session")),
        "no restore session submenu"
    );
}

#[test]
fn integration_band_tray_reports_the_reason_and_disables_layouts() {
    let mut tray = model();
    let mut ui = tessera_ui::view_model::UiModel::for_locale("en");
    tessera_ui::preferences::capture::missing_integration(&mut ui.preferences);
    let status = ui.preferences.debug.integration.unwrap().status().clone();
    let reason = TextRef::new(status.reason());
    tray.integration = Some(status);
    let tree = tray_menu(&tray);
    let root = &tree.root().id;
    assert_eq!(
        tree.get(&root.child("state")).unwrap().text.as_ref(),
        Some(&reason)
    );
    assert!(!tree.get(&root.child("reevaluate")).unwrap().enabled);

    for key in ["layout", "reevaluate"] {
        let entry = tree.get(&root.child(key)).unwrap();
        assert!(!entry.enabled);
        assert_eq!(entry.disabled_reason.as_ref(), Some(&reason));
    }
    assert_eq!(
        tree.get(&root.child("organize"))
            .unwrap()
            .text
            .as_ref()
            .unwrap()
            .id
            .as_str(),
        "ui-integration-tray-install"
    );
}
