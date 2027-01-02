// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::toolkit::component::NodeState;

fn control(kind: NodeKind, name: &'static str, key: &str, state: NodeState) -> gtk4::Widget {
    gtk4::init().expect("GTK display is available");
    let window = NodeId::root(Surface::Preferences).child("window");
    let page = window.child("content");
    let id = page.keyed(name, key);
    let node = TreeNode::new(id.clone(), kind).with_state(state);
    let tree = Tree::new(
        TreeNode::new(window, NodeKind::Window)
            .with_child(TreeNode::new(page, NodeKind::Page).with_child(node)),
    )
    .unwrap();
    let mut renderer = realizer(&application());
    realize(&mut renderer, &tree, "en");
    renderer.factory().control_of(&id).unwrap()
}

#[test]
#[ignore = "live session: needs a GTK display"]
fn pressing_the_chosen_permission_level_keeps_its_mark() {
    gtk4::test_synced(|| {
        let level = control(NodeKind::Chip, "level", "read", NodeState::Checked(true))
            .downcast::<gtk4::ToggleButton>()
            .unwrap();
        assert!(level.is_active());
        level.emit_clicked();
        assert!(level.is_active());
    });
}

#[test]
#[ignore = "live session: needs a GTK display"]
fn pressing_a_filter_during_search_keeps_it_unmarked() {
    gtk4::test_synced(|| {
        let filter = control(NodeKind::Chip, "chip", "layouts", NodeState::Checked(false))
            .downcast::<gtk4::ToggleButton>()
            .unwrap();
        assert!(!filter.is_active());
        filter.emit_clicked();
        assert!(!filter.is_active());
    });
}

#[test]
#[ignore = "live session: needs a GTK display"]
fn the_rgb_dialog_offers_no_opacity() {
    gtk4::test_synced(|| {
        let button = control(NodeKind::Color, "row", "general.accent", NodeState::None)
            .downcast::<gtk4::ColorDialogButton>()
            .unwrap();
        assert!(!button.dialog().unwrap().is_with_alpha());
    });
}
