// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::toolkit::{component::TextRef, id::Surface};

#[test]
fn a_shortcut_is_read_once_with_its_notes_and_its_button_name() {
    let words = Localizer::with_locale("en");
    for action in [false, true] {
        let mut tree = TreeNode::new(
            NodeId::root(Surface::Preferences),
            NodeKind::ShortcutRecorder,
        )
        .with_state(NodeState::Text("<Control>F9".into()))
        .with_subject(TextRef::verbatim("Pause"))
        .with_accessible_name(TextRef::verbatim("Record shortcut"));
        tree = if action {
            tree.with_shortcut_action(TextRef::verbatim("Change"))
        } else {
            tree.with_text(TextRef::verbatim("Press keys"))
        };
        let mut node = ResolvedNode::of(
            &tree,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 100,
                height: 24,
            }),
            &words,
            Rc::new(DrawnValues::DEFAULT),
        );
        let [modifier, key] = node.keycaps.as_slice() else {
            panic!("expected two keys")
        };
        let keys = format!("{modifier}+{key}");
        assert_eq!(
            node.spoken_label,
            Some(format!("Pause, shortcut {modifier}{key}"))
        );
        for passes_value in [false, true] {
            for help in [None, Some(keys.clone()), Some(format!("{keys} Help"))] {
                node.description.clone_from(&help);
                let read = node.reader_text(passes_value);
                assert_eq!(read.name, if action { "Change" } else { "Record shortcut" });
                let separate = passes_value && !action;
                assert_eq!(read.value, separate.then(|| keys.clone()));
                let notes = if help.as_ref().is_some_and(|s| s.ends_with("Help")) {
                    "Help "
                } else {
                    ""
                };
                let expected = if action {
                    Some(format!("{notes}Pause, shortcut {keys}"))
                } else if separate {
                    help
                } else {
                    Some(format!("{notes}{keys}"))
                };
                assert_eq!(read.description, expected);
            }
        }
    }
}
