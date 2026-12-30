// SPDX-License-Identifier: GPL-3.0-or-later
//! What stays of a tree with refused nodes. Each case checks the work itself, without the log and
//! the debug assertion, so every run tests the behaviour that a person meets.

use super::*;

fn page() -> NodeId {
    NodeId::root(Surface::Preferences).child("page")
}

fn node(id: &NodeId, kind: NodeKind) -> TreeNode {
    TreeNode::new(id.clone(), kind)
}

/// A text that hangs from another place, so every parent refuses it.
fn stray() -> TreeNode {
    node(&page().child("elsewhere").child("lost"), NodeKind::Note)
}

/// A row `name` of `list` that holds a switch.
fn row(list: &NodeId, name: &'static str) -> TreeNode {
    let id = list.child(name);
    node(&id, NodeKind::ListRow).with_child(node(&id.child("switch"), NodeKind::Switch))
}

fn left(root: TreeNode) -> Vec<String> {
    let (tree, refused) = Tree::without_refused(root);
    assert!(!refused.is_empty(), "nothing was refused");
    tree.nodes()
        .map(|node| node.id.to_string().replace("preferences/page", "."))
        .collect()
}

/// What a press on each button of `tree` runs, in the order the keyboard reaches the buttons.
fn pressed(tree: &Tree, bound: &HashMap<NodeId, &'static str>) -> Vec<&'static str> {
    tree.nodes()
        .filter(|node| node.kind == NodeKind::Button)
        .map(|node| {
            let focused = tree.root().focus_target(&node.id).expect("a button");
            bound[&focused]
        })
        .collect()
}

#[test]
fn relative_sibling_ids_preserve_duplicate_and_dialog_outcomes() {
    let (first, second) = (page().child("first"), page().child("second"));
    let bound = HashMap::from([
        (first.child("press"), "first"),
        (second.child("press"), "second"),
        (second.keyed("press", "a"), "second a"),
        (second.keyed("press", "b"), "second b"),
    ]);
    let button = |id: NodeId| node(&id, NodeKind::Button);
    let whole = node(&second, NodeKind::Group).with_children([
        button(second.child("press")),
        button(second.keyed("press", "a")),
        button(second.keyed("press", "b")),
    ]);
    let page_with = |second: TreeNode| {
        let first = node(&first, NodeKind::Group).with_child(button(first.child("press")));
        node(&page(), NodeKind::Page).with_children([first, second])
    };

    let root = page_with(whole.clone());
    let strict = Tree::new(root.clone()).unwrap();
    let (tree, refused) = Tree::without_refused(root);
    assert!(refused.is_empty(), "{refused:?}");
    assert_eq!(tree, strict);
    assert_eq!(
        pressed(&tree, &bound),
        ["first", "second", "second a", "second b"]
    );

    let twin = second.keyed("press", "a");
    let root = page_with(whole.with_child(button(twin.clone())));
    assert_eq!(
        Tree::new(root.clone()),
        Err(TreeError::DuplicateId(twin.clone()))
    );
    let (tree, refused) = Tree::without_refused(root);
    assert_eq!(refused, [twin.clone(), twin]);
    assert_eq!(pressed(&tree, &bound), ["first", "second", "second b"]);

    for kind in [NodeKind::Question, NodeKind::Sheet, NodeKind::Dialog] {
        let ask = page().child("ask");
        let confirm = button(ask.child("confirm"));
        let whole = node(&ask, kind).with_child(confirm.clone());
        assert!(Tree::whole(whole.clone()).is_some(), "{kind:?}");
        assert_eq!(Tree::whole(whole.with_child(confirm)), None, "{kind:?}");
    }
}

/// The strict tree checks the last sibling, with all under it, before the ones ahead of it.
#[test]
fn of_two_faults_the_strict_tree_names_the_one_under_the_last_sibling() {
    let (twice, last) = (page().child("twice"), page().child("last"));
    let root = node(&page(), NodeKind::Page).with_children([
        node(&twice, NodeKind::Group),
        node(&twice, NodeKind::Group),
        node(&last, NodeKind::Group).with_child(stray()),
    ]);
    assert_eq!(
        Tree::new(root),
        Err(TreeError::Detached {
            parent: last,
            child: stray().id
        })
    );
}

#[test]
fn of_nodes_with_one_id_none_stays() {
    let list = page().child("list");
    let root = node(&list, NodeKind::List).with_children([
        row(&list, "first"),
        row(&list, "twice"),
        row(&list, "twice"),
        row(&list, "last"),
    ]);
    assert_eq!(
        left(root),
        [
            "./list",
            "./list/first",
            "./list/first/switch",
            "./list/last",
            "./list/last/switch"
        ]
    );
}

#[test]
fn a_row_goes_with_its_warning() {
    let list = page().child("list");
    let warning = node(&list.child("risky").child("warning"), NodeKind::Note);
    let root = node(&list, NodeKind::Group).with_children([
        row(&list, "good"),
        row(&list, "risky")
            .with_child(warning.clone())
            .with_child(warning),
    ]);
    assert_eq!(left(root), ["./list", "./list/good", "./list/good/switch"]);
}

#[test]
fn a_control_goes_with_a_label_two_levels_below_its_row() {
    let list = page().child("list");
    let words = list.child("labelled").child("words");
    let root =
        node(&page(), NodeKind::Page).with_child(node(&list, NodeKind::Group).with_children([
            row(&list, "good"),
            row(&list, "labelled").with_child(node(&words, NodeKind::Group).with_child(stray())),
        ]));
    assert_eq!(
        left(root),
        [".", "./list", "./list/good", "./list/good/switch"]
    );
}

#[test]
fn a_control_goes_with_the_line_that_describes_it() {
    let (group, line) = (page().child("group"), page().child("notes").child("line"));
    let delete = node(&group.child("delete"), NodeKind::Button).with_described_by([line.clone()]);
    let root = node(&page(), NodeKind::Page).with_children([
        node(&page().child("notes"), NodeKind::Group)
            .with_child(node(&line, NodeKind::Note))
            .with_child(node(&line, NodeKind::Note)),
        node(&group, NodeKind::Group)
            .with_child(delete)
            .with_child(node(&group.child("other"), NodeKind::Button)),
    ]);
    assert_eq!(left(root), [".", "./notes", "./group", "./group/other"]);
}

#[test]
fn a_refused_control_goes_alone() {
    let group = page().child("group");
    let twice = node(&group.child("twice"), NodeKind::Button);
    let root = node(&page(), NodeKind::Page).with_child(
        node(&group, NodeKind::Group)
            .with_child(node(&group.child("words"), NodeKind::Note))
            .with_child(twice.clone())
            .with_child(twice),
    );
    assert_eq!(left(root), [".", "./group", "./group/words"]);
}

#[test]
fn a_question_with_a_part_missing_never_opens() {
    for kind in [NodeKind::Question, NodeKind::Sheet, NodeKind::Dialog] {
        let ask = page().child("delete");
        let question = node(&ask, kind)
            .with_child(stray())
            .with_child(node(&ask.child("confirm"), NodeKind::Button));
        assert_eq!(Tree::whole(question.clone()), None, "{kind:?}");
        let root = node(&page(), NodeKind::Page).with_child(question);
        assert_eq!(left(root), ["."], "{kind:?}");
    }
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "wrong ids")]
fn a_debug_build_stops_at_a_refused_node() {
    let _ = Tree::of(node(&page(), NodeKind::Page).with_child(stray()));
}

#[test]
fn a_pressable_card_cannot_lose_its_text() {
    let card = node(&page().child("card"), NodeKind::Card).with_child(stray());
    assert_eq!(left(node(&page(), NodeKind::Page).with_child(card)), ["."]);
}

#[test]
fn a_text_row_goes_without_taking_its_neighbours() {
    let card = page().child("card");
    let root = node(&page(), NodeKind::Page).with_child(
        node(&card, NodeKind::Card)
            .with_child(node(&card.child("lost"), NodeKind::ListRow).with_child(stray()))
            .with_child(row(&card, "good")),
    );
    assert_eq!(
        left(root),
        [".", "./card", "./card/good", "./card/good/switch"]
    );
}

#[test]
fn two_questions_with_the_same_stray_button_both_go() {
    let root = node(&page(), NodeKind::Page).with_children(["first", "second"].map(|name| {
        let id = page().child(name);
        node(&id, NodeKind::Question)
            .with_child(node(
                &page().child("elsewhere").child("lost"),
                NodeKind::Button,
            ))
            .with_child(node(&id.child("confirm"), NodeKind::Button))
    }));
    assert_eq!(left(root), ["."]);
}

#[test]
fn a_search_result_cannot_open_without_its_section_label() {
    let result = node(&page().child("hit"), NodeKind::ListRow)
        .with_opens(crate::preferences::navigation::SectionId::Rules)
        .with_child(stray());
    assert_eq!(
        left(node(&page(), NodeKind::Page).with_child(result)),
        ["."]
    );
}
