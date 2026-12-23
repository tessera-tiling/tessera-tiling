// SPDX-License-Identifier: Elastic-2.0
//! The tray entries that lead to the Pro page: one inside the layout submenu while custom
//! layouts are locked, one inside a locked Profile submenu, and none of their own.

use tessera_core::layout::LayoutId;
use tessera_pro::access::{FeatureAccess, FreeReason, ProFeature, ProStatus};
use tessera_pro::preferences::pro::SECTION;
use tessera_ui::toolkit::component::{TextRef, TreeNode};
use tessera_ui::toolkit::tray::tray_menu;
use tessera_ui::tray::{TrayAction, TrayMenuModel, TrayProfiles};
use tessera_ui_test_support::assert_eq;

use crate::registered;

fn model() -> TrayMenuModel {
    TrayMenuModel::new(true, LayoutId::Grid, vec![LayoutId::Grid, LayoutId::Bsp])
}

fn node<'a>(tree: &'a tessera_ui::toolkit::component::Tree, id: &str) -> &'a TreeNode {
    tree.nodes()
        .find(|node| node.id.to_string() == id)
        .unwrap_or_else(|| panic!("{id} is in the tree"))
}

fn profiles(manual: Option<&str>, locked: bool) -> TrayProfiles {
    TrayProfiles {
        names: vec!["docked".into(), "evening".into()],
        manual: manual.map(str::to_owned),
        locked,
    }
}

fn opens_pro(node: &TreeNode) -> bool {
    node.action == Some(TrayAction::OpenPage(SECTION))
}

/// The layout submenu of a menu that knows one custom layout, `spiral`, under `access`.
fn layout_submenu(access: &FeatureAccess) -> TreeNode {
    let tree = tray_menu(
        &TrayMenuModel::new(true, LayoutId::Grid, vec![LayoutId::Grid]).with_custom_layouts(
            vec!["spiral".to_owned()],
            None,
            access.access(ProFeature::CustomLayouts).into(),
        ),
    );
    tree.root()
        .children
        .iter()
        .find(|child| child.id.to_string().ends_with("/layout"))
        .expect("the menu has the layout submenu")
        .clone()
}

/// The menu has no Pro item of its own: even with locked custom layouts, the only way to the Pro
/// page is the one entry inside the layout submenu.
#[test]
fn the_menu_holds_no_pro_item_of_its_own() {
    registered();
    let menu = tray_menu(&model().with_custom_layouts(
        vec!["spiral".to_owned()],
        None,
        tessera_ui::extension::FeatureGate::Locked,
    ));
    let opens_pro = |node: &&TreeNode| node.action == Some(TrayAction::OpenPage(SECTION));
    assert!(!menu.root().children.iter().any(|child| opens_pro(&child)));
    let routes: Vec<_> = menu.nodes().filter(opens_pro).collect();
    assert_eq!(routes.len(), 1);
    assert!(
        routes[0].id.to_string().contains("/layout/"),
        "{}",
        routes[0].id
    );
}

/// Without Pro the entries stay in sight but nobody can choose them, and the submenu leads to
/// the page that unlocks them.
#[test]
fn a_locked_profile_submenu_is_inert_and_leads_to_pro() {
    registered();
    let tree = tray_menu(&model().with_profiles(Some(profiles(None, true))));
    let submenu = node(&tree, "tray/menu/profile");
    let (choices, rest): (Vec<_>, Vec<_>) = submenu
        .children
        .iter()
        .partition(|child| submenu.choices.contains(&child.id));
    assert_eq!(choices.len(), 3);
    assert!(choices.iter().all(|child| !child.enabled), "{choices:?}");
    assert_eq!(rest.len(), 1, "{rest:?}");
    assert_eq!(
        rest[0].text,
        Some(TextRef::new(
            tessera_i18n::ids::UI_FEATURE_GATE_PROFILES_REQUIRES_PRO
        ))
    );
    assert!(rest[0].enabled);
    assert_eq!(rest[0].action, Some(TrayAction::OpenPage(SECTION)));
}

#[test]
fn a_locked_custom_layout_is_listed_inert_with_one_entry_that_opens_the_pro_page() {
    registered();
    let submenu = layout_submenu(&FeatureAccess::offered(ProStatus::Free(FreeReason::Absent)));
    let spiral = submenu
        .children
        .iter()
        .find(|child| child.text == Some(TextRef::verbatim("spiral")))
        .expect("the custom layout stays listed");
    assert!(!spiral.enabled, "a locked custom layout cannot be chosen");
    assert_eq!(
        spiral.disabled_reason,
        Some(TextRef::new(
            tessera_i18n::ids::UI_FEATURE_GATE_REQUIRES_PRO
        ))
    );
    let routes: Vec<&TreeNode> = submenu.children.iter().filter(|c| opens_pro(c)).collect();
    assert_eq!(routes.len(), 1, "{:?}", submenu.children);
    assert_eq!(
        routes[0].text,
        Some(TextRef::new(tessera_i18n::ids::UI_TRAY_PRO_REQUIRED))
    );
    assert!(routes[0].enabled);
    assert!(
        !submenu.choices.contains(&routes[0].id),
        "the route is no layout choice"
    );
}
