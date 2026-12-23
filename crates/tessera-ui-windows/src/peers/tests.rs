// SPDX-License-Identifier: GPL-3.0-or-later
use super::WinUiToolkitFactory;
use std::rc::Rc;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode, ToolkitFactory};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::Rect;
use tessera_ui::toolkit::peers::{DialogPeer, Peer};

fn resolve(node: TreeNode) -> ResolvedNode {
    let localizer = Localizer::with_locale("en");
    let drawn = Rc::new(DrawnValues::DEFAULT);
    let tree = Tree::new(node).expect("valid tree");
    ResolvedNode::of(
        tree.root(),
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 480,
            height: 400,
        }),
        &localizer,
        Rc::clone(&drawn),
    )
}

fn preferences_root() -> NodeId {
    NodeId::root(Surface::Preferences)
}

#[test]
fn dialog_peer_keeps_name_enabled_state_and_open_lifecycle() {
    let mut factory = WinUiToolkitFactory;
    let root_id = preferences_root();

    let node = TreeNode::new(root_id.keyed("dialog", "confirm"), NodeKind::Dialog)
        .with_accessible_name(TextRef::verbatim("Discard changes?"));
    let mut peer = factory.dialog(&resolve(node.clone()));
    assert!(!peer.is_sheet(), "dialog does not use the sheet peer");
    assert_eq!(peer.accessible_name(), Some("Discard changes?"));
    assert!(peer.enabled());
    assert!(!peer.is_open());
    peer.present();
    assert!(peer.is_open());

    let mut updated = node;
    updated.accessible_name = Some(TextRef::verbatim("Quit without saving?"));
    updated.enabled = false;
    peer.update(&resolve(updated));
    assert_eq!(peer.accessible_name(), Some("Quit without saving?"));
    assert!(!peer.enabled());
    assert!(peer.is_open());
    peer.close();
    assert!(!peer.is_open());
}

#[test]
fn link_peer_keeps_its_spoken_name() {
    let mut factory = WinUiToolkitFactory;
    let root_id = preferences_root();

    // A link with only text is spoken by its text: the name the WinUI
    // HyperlinkButton exposes (Painter::link sets it from the same value).
    let node = TreeNode::new(
        root_id.keyed("link", "mouse.open-shortcuts"),
        NodeKind::Link,
    )
    .with_text(TextRef::verbatim("Edit in Shortcuts"));
    let mut peer = factory.link(&resolve(node.clone()));
    assert_eq!(peer.control(), "Microsoft.UI.Xaml.Controls.HyperlinkButton");
    assert_eq!(peer.accessible_name(), Some("Edit in Shortcuts"));

    // An explicit accessible name wins over the text.
    let mut updated = node;
    updated.accessible_name = Some(TextRef::verbatim("Open the Shortcuts page"));
    peer.update(&resolve(updated));
    assert_eq!(peer.accessible_name(), Some("Open the Shortcuts page"));
}

#[test]
fn only_checked_segments_and_fold_headers_publish_a_toggle() {
    use tessera_ui::toolkit::component::NodeState;
    for checked in [false, true] {
        let state = NodeState::Checked(checked);
        assert_eq!(
            super::toggle_state(NodeKind::Chip, true, &state),
            Some(checked)
        );
        assert_eq!(
            super::toggle_state(NodeKind::Fold, false, &state),
            Some(checked)
        );
        assert_eq!(super::toggle_state(NodeKind::Chip, false, &state), None);
    }
}
