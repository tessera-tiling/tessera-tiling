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
    assert_eq!(spoken.description(), Some("Work, shortcut Ctrl+Alt+J"));
    assert_eq!(spoken.value(), None, "announce the keys only once");

    let en = Localizer::with_locale("en");
    let button = TreeNode::new(id, NodeKind::Button).with_text(TextRef::verbatim("Ctrl+Alt+J"));
    assert_eq!(
        crate::preferences::measure(&recorder, 1000, &en),
        crate::preferences::measure(&button, 1000, &en)
    );
}

#[test]
fn at_spi_gets_the_session_and_keys_from_the_button_description() {
    let store = MirrorStore::new();
    let id = NodeId::root(Surface::Preferences).child("recorder");
    let mut recorder = TreeNode::new(id, NodeKind::ShortcutRecorder)
        .with_shortcut_action(TextRef::verbatim("Change"))
        .with_accessible_name(TextRef::verbatim("Change shortcut for Work"))
        .with_subject(TextRef::verbatim("Work"))
        .with_state(NodeState::Text("<Control>F9".to_owned()));
    recorder.description = Some(TextRef::verbatim("Ctrl+F9"));
    let en = Localizer::with_locale("en");
    let mut resolved = ResolvedNode::of(
        &recorder,
        None,
        0,
        Position::Frame(FRAME),
        &en,
        Rc::new(DrawnValues::DEFAULT),
    );
    // The realizer supplies the description after resolving the node.
    resolved.description = recorder.description.as_ref().map(|text| text.resolve(&en));
    let mut peer = IcedPeer::new(&resolved, &store);
    peer.update(&resolved);
    let items = plan(&store, Surface::Preferences);
    let update = crate::a11y::tree(&items, "", false, None);
    let (_, button) = update
        .nodes
        .iter()
        .find(|(_, node)| node.role() == accesskit::Role::Button)
        .expect("shortcut button");
    assert_eq!(
        (button.label(), button.description()),
        (Some("Change"), Some("Work, shortcut Ctrl+F9"))
    );
    assert_eq!(button.value(), None, "announce the keys only once");
}
