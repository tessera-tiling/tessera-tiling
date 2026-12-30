// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::toolkit::{
    component::{Look, NodeState},
    id::Surface,
    names::Color,
};

#[test]
fn nested_nodes_inherit_the_nearest_painted_role() {
    let root = NodeId::root(Surface::Preferences);
    let sidebar = root.child("sidebar");
    let card = sidebar.child("card");
    let selected = card.child("selected");
    let accent = selected.child("accent");
    let leaf = accent.child("leaf");
    let tree = Tree::new(
        TreeNode::new(root, NodeKind::Window).with_child(
            TreeNode::new(sidebar.clone(), NodeKind::Sidebar).with_child(
                TreeNode::new(card.clone(), NodeKind::Card).with_child(
                    TreeNode::new(selected.clone(), NodeKind::NavItem)
                        .with_state(NodeState::Checked(true))
                        .with_child(
                            TreeNode::new(accent.clone(), NodeKind::Group)
                                .with_look(Look::IconTile)
                                .with_child(TreeNode::new(leaf.clone(), NodeKind::Info)),
                        ),
                ),
            ),
        ),
    )
    .unwrap();
    let nodes = resolve(
        &tree,
        &Rc::new(DrawnValues::DEFAULT),
        &Localizer::with_locale("en"),
        Placement::Containers,
        false,
        &[],
    )
    .unwrap();
    for (id, color) in [
        (sidebar, Color::Sidebar),
        (card, Color::Card),
        (selected, Color::Card),
        (accent, Color::Accent),
        (leaf, Color::Accent),
    ] {
        assert_eq!(
            nodes
                .iter()
                .find(|n| n.id == id)
                .unwrap()
                .surface_color
                .role,
            color
        );
    }
}

#[test]
fn changing_only_the_surface_updates_the_peer() {
    let id = NodeId::root(Surface::Preferences);
    let tree = Tree::new(TreeNode::new(id.clone(), NodeKind::Window)).unwrap();
    let nodes = resolve(
        &tree,
        &Rc::new(DrawnValues::DEFAULT),
        &Localizer::with_locale("en"),
        Placement::Containers,
        false,
        &[],
    )
    .unwrap();
    let mut changed = nodes.clone();
    changed[0].surface_color = crate::toolkit::names::ColorSpec::role(Color::Card);
    assert_eq!(diff(&nodes, &changed), vec![Patch::Update(id)]);
}

#[test]
fn public_tree_resolution_preserves_inherited_surface() {
    let root = NodeId::root(Surface::Preferences);
    let id = root.child("card").child("symbol");
    let tree = Tree::new(
        TreeNode::new(root.clone(), NodeKind::Window).with_child(
            TreeNode::new(root.child("card"), NodeKind::Card)
                .with_child(TreeNode::new(id.clone(), NodeKind::Diagram)),
        ),
    )
    .unwrap();
    let nodes = resolve_tree(
        &tree,
        &DrawnValues::DEFAULT,
        &Localizer::with_locale("en"),
        Placement::Containers,
        false,
    )
    .unwrap();
    assert_eq!(
        nodes
            .iter()
            .find(|node| node.id == id)
            .unwrap()
            .surface_color
            .role,
        Color::Card
    );
}
