// SPDX-License-Identifier: GPL-3.0-or-later
//! The help line under a row's title describes the row's control: the tree declares the
//! relation once (`described_by`), after the note it points at, and the factory is handed it.

use super::*;
use tessera_ui::preferences::pages::rows::rows;
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::PreferencesDraft;

struct Flat;

impl Profile for Flat {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = 3;

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

/// Every `ListRow` under `node`.
fn list_rows<'a>(node: &'a TreeNode, found: &mut Vec<&'a TreeNode>) {
    if node.kind == NodeKind::ListRow {
        found.push(node);
    }
    for child in &node.children {
        list_rows(child, found);
    }
}

#[test]
fn a_row_with_help_describes_its_control_by_the_note_built_before_it() {
    let parent = window().child("content");
    let mut described = 0;
    for page in PreferencesDraft::for_locale("en").pages(&english()) {
        let Ok(nodes) = rows::<Flat>(&parent, &page) else {
            continue;
        };
        let mut found = Vec::new();
        nodes.iter().for_each(|node| list_rows(node, &mut found));
        for row in found {
            let position = |id: NodeId| row.children.iter().position(|child| child.id == id);
            let note = row.id.child("description");
            let control = row
                .children
                .iter()
                .find(|child| child.id == row.id.child("control"))
                .expect("a row has its control");
            // A column of radios carries its note inside the control, under the title.
            let inside = control.id.child("description");
            match (position(note.clone()), control.described_by.first()) {
                (Some(at), _) => {
                    assert!(at < position(control.id.clone()).unwrap(), "{}", row.id);
                    // A text entry shows its unit on the title's line, as the note under
                    // the title: the entry is described by exactly that note.
                    let unit = row.id.child("unit");
                    if control.kind == NodeKind::Entry && position(unit.clone()).is_some() {
                        assert_eq!(control.described_by, [unit], "{}", row.id);
                    } else {
                        assert_eq!(control.described_by, [note], "{}", row.id);
                    }
                    described += 1;
                }
                (None, Some(_)) => {
                    assert_eq!(
                        control.described_by,
                        std::slice::from_ref(&inside),
                        "{}",
                        row.id
                    );
                    assert!(
                        control.children.iter().any(|child| child.id == inside),
                        "{}",
                        row.id
                    );
                    described += 1;
                }
                (None, None) => {}
            }
        }
    }
    assert!(described > 0, "some page row has help");
}

#[test]
fn the_description_reaches_the_resolved_node() {
    let with = shaped_tree(|node| node.with_described_by([row("note")]));
    assert_eq!(handed_row(&with).described_by, [row("note")]);
    assert_eq!(
        handed_row(&with).description,
        None,
        "the note is not in this tree"
    );
    assert!(
        handed_row(&shaped_tree(|node| node))
            .described_by
            .is_empty()
    );
    assert_change_updates_the_row(&shaped_tree(|node| node), &with);
}

/// The rule editor's dialog tree: its helps sit after their controls.
fn rule_editor() -> TreeNode {
    use std::rc::Rc;
    use tessera_ui::preferences::pages::rule_editor::{EditorView, dialog};
    use tessera_ui::preferences::rule_form::{RuleForm, RuleMatch};
    use tessera_ui::preferences::{OpenWindows, PreferencesModel, RulesState};

    let localizer = Rc::new(english());
    let state = RulesState::new(
        PreferencesModel::new(&localizer),
        localizer,
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
    );
    let form = RuleForm {
        match_by: RuleMatch::TitleExact,
        ..Default::default()
    };
    dialog(&window(), &form, &state, &EditorView::default())
}

/// The (control, note) ids of every control the editor gives a help line, the note after it.
fn helped(root: &TreeNode) -> Vec<(NodeId, NodeId)> {
    let mut found = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        stack.extend(&node.children);
        let note = node.id.child("help");
        if node.children.iter().any(|child| child.id == note) {
            let control = node.children.iter().find(|child| child.id != note);
            found.push((
                control.expect("a helped node has its control").id.clone(),
                note,
            ));
        }
    }
    found
}

#[test]
fn a_rule_editor_control_with_help_is_described_by_its_note() {
    let root = rule_editor();
    let tree = Tree::new(root.clone()).expect("unique ids");
    let helped = helped(&root);
    for (control, note) in &helped {
        assert_eq!(
            tree.get(control).unwrap().described_by,
            std::slice::from_ref(note),
            "{control}"
        );
    }
    assert!(!helped.is_empty(), "the editor has helped controls");
}

fn realize_in(realizer: &mut Realizer<Capturing>, tree: &Tree, localizer: &Localizer) {
    realizer
        .realize(
            tree,
            &DrawnValues::DEFAULT,
            localizer,
            Placement::Containers,
        )
        .expect("a tree realizes with container placement");
}

fn capturing() -> (Realizer<Capturing>, Rc<RefCell<Vec<ResolvedNode>>>) {
    let created = Rc::new(RefCell::new(Vec::new()));
    let realizer = Realizer::new(Capturing {
        inner: RecordingFactory::default(),
        created: Rc::clone(&created),
    });
    (realizer, created)
}

#[test]
fn a_control_is_handed_the_text_of_a_note_that_comes_after_it_and_follows_the_language() {
    let tree = Tree::new(rule_editor()).expect("unique ids");
    let helped = helped(&rule_editor());
    let (mut realizer, created) = capturing();
    let english = english();
    realize_in(&mut realizer, &tree, &english);
    for (control, note) in &helped {
        let text = tree
            .get(note)
            .unwrap()
            .text
            .as_ref()
            .unwrap()
            .resolve(&english);
        let handed = created
            .borrow()
            .iter()
            .find(|node| node.id == *control)
            .cloned();
        assert_eq!(handed.unwrap().description, Some(text), "{control}");
    }
    let seen = realizer.factory().inner.calls().len();
    realize_in(&mut realizer, &tree, &Localizer::with_locale("pt-BR"));
    let calls = realizer.factory().inner.calls()[seen..].to_vec();
    for (control, _) in &helped {
        assert!(
            calls
                .iter()
                .any(|call| matches!(call, Call::Update { id, .. } if id == control)),
            "{control} follows the language"
        );
    }
}

#[test]
fn a_change_of_the_note_text_updates_the_described_control() {
    let described = |count: i64| {
        let note = TreeNode::new(row("note"), NodeKind::Note)
            .with_text(TextRef::new(COUNT).arg("count", TextArg::Count(count)));
        let button = TreeNode::new(row("a"), NodeKind::Button)
            .with_text(TextRef::new(TITLE))
            .with_described_by([row("note")]);
        let page =
            TreeNode::new(window().child("page"), NodeKind::Page).with_children([button, note]);
        Tree::new(TreeNode::new(window(), NodeKind::Window).with_child(page))
            .expect("the ids are unique and nested")
    };
    let (mut realizer, created) = capturing();
    realize_in(&mut realizer, &described(1), &english());
    let first = created
        .borrow()
        .iter()
        .find(|n| n.id == row("a"))
        .cloned()
        .unwrap();
    assert!(first.description.is_some(), "a forward note is resolved");
    let seen = realizer.factory().inner.calls().len();
    realize_in(&mut realizer, &described(2), &english());
    let calls = realizer.factory().inner.calls()[seen..].to_vec();
    assert!(
        calls
            .iter()
            .any(|call| matches!(call, Call::Update { id, .. } if *id == row("a"))),
        "{calls:?}"
    );
}
