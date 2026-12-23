// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_core::layout::LayoutId;

#[test]
fn a_missing_permission_marks_the_items_that_need_the_user_with_the_warning_glyph() {
    let tree = tray_menu(
        &TrayMenuModel::new(true, LayoutId::Grid, vec![LayoutId::Grid])
            .with_permission_missing(true),
    );
    let organize = tree
        .root()
        .children
        .iter()
        .find(|child| child.attention.is_some())
        .expect("the organize item asks for attention");
    assert_eq!(organize.symbol, Some(Symbol::Warning));
    assert_eq!(tree.root().symbol, Some(Symbol::Warning));
}

/// The layout submenu of a menu that knows one custom layout, `spiral`, under `gate`.
fn layout_submenu(gate: FeatureGate) -> TreeNode {
    let tree = tray_menu(
        &TrayMenuModel::new(true, LayoutId::Grid, vec![LayoutId::Grid]).with_custom_layouts(
            vec!["spiral".to_owned()],
            None,
            gate,
        ),
    );
    tree.root()
        .children
        .iter()
        .find(|child| child.id.to_string().ends_with("/layout"))
        .expect("the menu has the layout submenu")
        .clone()
}

fn opens_pro(node: &TreeNode) -> bool {
    node.action == SectionId::by_slug("pro").map(TrayAction::OpenPage)
}

#[test]
fn on_an_unknown_platform_no_custom_layout_is_listed() {
    let submenu = layout_submenu(FeatureGate::Unsupported);
    assert!(
        !submenu
            .children
            .iter()
            .any(|child| child.text == Some(TextRef::verbatim("spiral")) || opens_pro(child)),
        "{:?}",
        submenu.children
    );
}

#[test]
fn a_licensed_custom_layout_is_chosen_from_the_menu() {
    let submenu = layout_submenu(FeatureGate::Available);
    let spiral = submenu
        .children
        .iter()
        .find(|child| child.text == Some(TextRef::verbatim("spiral")))
        .expect("listed");
    assert!(spiral.enabled);
    assert_eq!(
        spiral.action,
        Some(TrayAction::SelectCustomLayout("spiral".to_owned()))
    );
    assert!(!submenu.children.iter().any(opens_pro));
}
