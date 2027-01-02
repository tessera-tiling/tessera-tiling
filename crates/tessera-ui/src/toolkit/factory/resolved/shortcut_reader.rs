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
                    help.filter(|notes| *notes != keys)
                } else {
                    Some(format!("{notes}{keys}"))
                };
                assert_eq!(read.description, expected);
            }
        }
    }
}

#[test]
fn a_choice_and_a_field_are_read_with_their_value() {
    let words = Localizer::with_locale("en");
    let node = |kind: NodeKind| TreeNode::new(NodeId::root(Surface::Preferences), kind);
    let option = |text: &str| crate::toolkit::component::ChoiceOption {
        key: text.to_owned(),
        text: TextRef::verbatim(text),
        accessible_name: None,
    };
    for (tree, value) in [
        (
            node(NodeKind::Choice).with_options([option("Tall"), option("Wide")], Some(1)),
            "Wide",
        ),
        (
            node(NodeKind::Color).with_state(NodeState::Text("#c2410c".into())),
            "#c2410c",
        ),
        (
            node(NodeKind::Entry).with_state(NodeState::Text(String::new())),
            "",
        ),
    ] {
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
        for notes in [None, Some("Help".to_owned())] {
            node.description.clone_from(&notes);
            let passed = node.reader_text(true);
            assert_eq!(passed.value.as_deref(), Some(value));
            assert_eq!(passed.description, notes);
            let dropped = node.reader_text(false);
            assert_eq!(dropped.value.as_deref(), Some(value));
            let heard: Vec<&str> = notes
                .as_deref()
                .into_iter()
                .chain((!value.is_empty()).then_some(value))
                .collect();
            assert_eq!(
                dropped.description.unwrap_or_default(),
                heard.join(" "),
                "{:?}",
                node.kind
            );
        }
    }
}

/// A recorder without keys is not silent: a reader hears the text it shows, which is the caption
/// of the button itself where the recorder is an action.
#[test]
fn a_recorder_without_keys_is_read_with_the_text_it_shows() {
    let words = Localizer::with_locale("en");
    let read = |change: fn(TreeNode) -> TreeNode, passes_value| {
        let tree = TreeNode::new(
            NodeId::root(Surface::Preferences),
            NodeKind::ShortcutRecorder,
        )
        .with_state(NodeState::Text(String::new()))
        .with_subject(TextRef::verbatim("Pause"));
        let read = ResolvedNode::of(
            &change(tree),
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
        )
        .reader_text(passes_value);
        (read.value, read.description)
    };
    let named = |tree: TreeNode| {
        tree.with_text(TextRef::verbatim("Press keys"))
            .with_accessible_name(TextRef::verbatim("Change the shortcut for Pause"))
    };
    let off = Some("Disabled".to_owned());
    assert_eq!(read(named, false), (None, off.clone()));
    assert_eq!(read(named, true), (off, None));
    let sentence = Some("Pause, shortcut Disabled".to_owned());
    assert_eq!(read(|tree| tree, false), (None, sentence));

    for passes_value in [false, true] {
        let action = |tree: TreeNode| tree.with_shortcut_action(TextRef::verbatim("Set shortcut"));
        assert_eq!(read(action, passes_value), (None, None));
        let recording = |tree: TreeNode| tree.with_recording(true);
        assert_eq!(read(recording, passes_value), (None, None));
    }
}
