// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::toolkit::component::{NodeState, TextRef};

#[test]
fn saved_session_draws_and_names_the_combination() {
    let store = MirrorStore::new();
    let id = NodeId::root(Surface::Preferences).child("recorder");
    let recorder = TreeNode::new(id.clone(), NodeKind::ShortcutRecorder)
        .with_text(TextRef::verbatim("Change"))
        .with_accessible_name(TextRef::verbatim("Change"))
        .with_subject(TextRef::verbatim("Work"))
        .with_state(NodeState::Text("<Control><Alt>j".to_owned()));
    put_node(&store, &recorder);
    let items = plan(&store, Surface::Preferences);
    let item = items.iter().find(|item| item.id == id).expect("recorder");
    assert_eq!(item.widget, Widget::Button("Ctrl+Alt+J".to_owned()));
    assert_eq!(item.semantics.name, "Change");
    let update = crate::a11y::tree(&items, "", false, None);
    let (_, spoken) = update
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some("Change"))
        .expect("the recorder is announced");
    assert_eq!(spoken.value(), Some("Ctrl+Alt+J"));

    let en = Localizer::with_locale("en");
    let button = TreeNode::new(id, NodeKind::Button).with_text(TextRef::verbatim("Ctrl+Alt+J"));
    assert_eq!(
        crate::preferences::measure(&recorder, 1000, &en),
        crate::preferences::measure(&button, 1000, &en)
    );
}
