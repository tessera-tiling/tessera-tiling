// SPDX-License-Identifier: GPL-3.0-or-later
//! What a screen reader hears of a control that the reader changes with the keyboard: the value
//! before and after, the result of a rule test and the new place of an area rule. The provider
//! presses the native keys and reads its accessibility interface ([`KeyedReader`]); which
//! controls, which values and which words are the core's.

use tessera_i18n::Localizer;

use crate::preferences::edit::ControlId;
use crate::preferences::navigation::{SECTIONS, SectionId};
use crate::preferences::pages::{rule_editor, rules};
use crate::toolkit::component::{NodeKind, NodeState, Tree, TreeNode};
use crate::toolkit::id::{NodeId, Surface};

/// The value of a control as the accessibility interface tells it.
#[derive(Clone, Debug, PartialEq)]
pub enum ReadValue {
    /// A switch: on or off.
    On(bool),
    /// A number.
    Number(u32),
    /// The option of a choice, a text or a colour.
    Text(String),
}

/// A Preferences window under its production controller, driven by native keys and read through
/// the accessibility interface of the system.
pub trait KeyedReader {
    /// Opens the page of `section` in the one window. The Rules page has two open windows in its
    /// tester and two area rules.
    fn show(&mut self, section: SectionId);
    /// Opens the editor of a new rule from the Rules page; [`Self::tree`] then holds it too.
    fn add_rule(&mut self);
    /// The tree the window shows now, as its controller holds it.
    fn tree(&self) -> Tree;
    /// Gives `node` the keyboard and presses the keys its native control takes to go to another
    /// value; a text or a colour gets `typed`. Returns when the window has taken the change.
    fn change(&mut self, node: &TreeNode, typed: &str);
    /// Gives the row `node` of an area rule the keyboard and presses Alt+Down.
    fn move_later(&mut self, node: &TreeNode);
    /// The value read for `id`; `None` when the interface gives none.
    fn value(&self, id: &NodeId) -> Option<ReadValue>;
    /// The texts announced since the last call, once nothing more comes.
    fn heard(&mut self) -> Vec<String>;
    /// The node whose native control has the keyboard.
    fn focused(&self) -> Option<NodeId>;
}

/// The controls of the pages whose old and new value are read, each with what is typed into it.
const CHANGED: [(NodeKind, &str); 4] = [
    (NodeKind::Switch, ""),
    (NodeKind::Choice, ""),
    (NodeKind::Number, ""),
    (NodeKind::Color, "#c2410c"),
];

/// The value the core gives `node`.
#[must_use]
pub fn model_value(node: &TreeNode, words: &Localizer) -> Option<ReadValue> {
    if node.kind == NodeKind::Choice {
        let chosen = node.options.get(node.selected?)?;
        return Some(ReadValue::Text(chosen.text.resolve(words)));
    }
    match &node.state {
        NodeState::Checked(on) => Some(ReadValue::On(*on)),
        NodeState::Number(number) => Some(ReadValue::Number(number.value)),
        NodeState::Text(text) => Some(ReadValue::Text(text.clone())),
        NodeState::None => None,
    }
}

/// The first control of `kind` that `tree` lets the reader change.
#[must_use]
pub fn changeable(tree: &Tree, kind: NodeKind) -> Option<&TreeNode> {
    tree.nodes()
        .find(|node| node.kind == kind && node.enabled && node.id.key("row").is_some())
}

/// The value read for `id`, which is the one of the model.
fn read_as_the_model(
    host: &impl KeyedReader,
    id: &NodeId,
    words: &Localizer,
    when: &str,
) -> Option<ReadValue> {
    let tree = host.tree();
    let node = tree.get(id).unwrap_or_else(|| panic!("{id} left the page"));
    let expected = model_value(node, words);
    assert!(expected.is_some(), "{id} has a value in the model");
    crate::assert_eq!(host.value(id), expected, "{id} {when}");
    expected
}

/// Changes the control `id` with native keys: the value read before and after is the model's, and
/// the two differ.
fn assert_change_is_read(host: &mut impl KeyedReader, id: &NodeId, typed: &str, words: &Localizer) {
    let before = read_as_the_model(host, id, words, "before the change");
    let tree = host.tree();
    host.change(tree.get(id).expect("the control read above"), typed);
    let after = read_as_the_model(host, id, words, "after the change");
    assert_ne!(before, after, "{id}: the keys changed nothing");
}

/// Turns off the switch that keeps the colour of the accent from being chosen.
fn stop_following_the_accent(host: &mut impl KeyedReader) {
    host.show(SectionId::Application);
    let tree = host.tree();
    let follow = tree
        .nodes()
        .find(|node| {
            node.kind == NodeKind::Switch
                && node.id.key("row") == Some(ControlId::AccentFollow.id())
        })
        .expect("the Application page has the switch of the accent");
    if follow.state == NodeState::Checked(true) {
        host.change(follow, "");
    }
}

/// Changes one switch, choice, number and colour of the pages and the text of a new rule.
pub fn assert_changed_values_are_read<H: KeyedReader>(host: &mut H, words: &Localizer) {
    for (kind, typed) in CHANGED {
        if kind == NodeKind::Color {
            stop_following_the_accent(host);
        }
        let id = SECTIONS
            .iter()
            .find_map(|section| {
                host.show(section.id);
                changeable(&host.tree(), kind).map(|node| node.id.clone())
            })
            .unwrap_or_else(|| panic!("no page has a {kind:?} that can change"));
        assert_change_is_read(host, &id, typed, words);
    }
    host.show(SectionId::Rules);
    host.add_rule();
    let application = rule_editor::dialog_id(&NodeId::root(Surface::Preferences).child("window"))
        .child("when")
        .child("app")
        .child("entry");
    assert_change_is_read(host, &application, "Reader", words);
}

/// The Rules page under the content column of the window.
fn rules_page() -> NodeId {
    rules::page_id(
        &NodeId::root(Surface::Preferences)
            .child("window")
            .child("content"),
    )
}

/// The rows of the area rules in `tree`, in order.
#[must_use]
pub fn area_rules(tree: &Tree) -> Vec<&TreeNode> {
    tree.get(&rules_page().child("areas").child("list"))
        .map(|list| {
            list.children
                .iter()
                .filter(|row| row.kind == NodeKind::ListRow)
                .collect()
        })
        .unwrap_or_default()
}

/// The texts `node` draws, in tree order.
fn drawn_words(node: &TreeNode, words: &Localizer) -> Vec<String> {
    let own = node.text.as_ref().map(|text| text.resolve(words));
    own.into_iter()
        .filter(|text| !text.trim().is_empty())
        .chain(
            node.children
                .iter()
                .flat_map(|child| drawn_words(child, words)),
        )
        .collect()
}

/// Chooses the other window in the tester of the Rules page with native keys: the result is
/// heard as a status, in the words of the model.
pub fn assert_rule_result_is_heard<H: KeyedReader>(host: &mut H, words: &Localizer) {
    host.show(SectionId::Rules);
    let test = rules_page().child("test");
    let tree = host.tree();
    let window = tree
        .get(&test.child("window"))
        .expect("the tester offers its windows");
    host.heard();
    host.change(window, "");
    let tree = host.tree();
    let verdict = tree
        .get(&test.child("verdict").child("lines"))
        .expect("the tester shows its result");
    let result: Vec<String> = verdict
        .children
        .iter()
        .filter(|line| line.id.name() != Some("chain"))
        .flat_map(|line| drawn_words(line, words))
        .collect();
    assert!(!result.is_empty(), "the result has words");
    let heard = host.heard();
    let said = heard
        .iter()
        .filter(|text| result.iter().all(|line| text.contains(line.as_str())));
    crate::assert_eq!(
        said.count(),
        1,
        "the result {result:?} is not once in {heard:?}"
    );
}

/// Moves the first area rule down with native keys: its new position is heard and the keyboard
/// stays with the rule. The last rule stays, and the reason is heard.
pub fn assert_moved_rule_is_heard<H: KeyedReader>(host: &mut H, words: &Localizer) {
    host.show(SectionId::Rules);
    let tree = host.tree();
    let rules = area_rules(&tree);
    assert!(rules.len() > 1, "the page has two area rules");
    let application = |row: &TreeNode| {
        let id = row
            .id
            .child("copy")
            .child("words")
            .child("when")
            .child("app");
        row.nodes()
            .find(|node| node.id == id)
            .and_then(|node| node.text.as_ref())
            .map(|text| text.resolve(words))
            .expect("a rule names its application")
    };
    let moved = application(rules[0]);
    host.heard();
    host.move_later(rules[0]);
    let tree = host.tree();
    let second = area_rules(&tree)[1];
    crate::assert_eq!(application(second), moved, "the rule moved down");
    crate::assert_eq!(host.focused().as_ref(), Some(&second.id));
    // A system that sends no window to a workspace names the list and its rules after the monitor.
    let monitors = tree
        .get(&rules_page().child("areas").child("heading"))
        .and_then(|heading| heading.text.as_ref())
        .is_some_and(|title| title.id == "ui-rules-monitor-title");
    let place = words.text_with_pairs(
        if monitors {
            "ui-rules-order-moved-monitor"
        } else {
            "ui-rules-order-moved"
        },
        &[("rule", String::new()), ("position", "2".to_owned())],
    );
    let heard = host.heard();
    let said = heard
        .iter()
        .filter(|text| text.ends_with(place.trim_start()));
    crate::assert_eq!(said.count(), 1, "{place:?} is not once in {heard:?}");

    let last = area_rules(&tree).pop().expect("the page has rules");
    host.move_later(last);
    crate::assert_eq!(host.focused().as_ref(), Some(&last.id));
    let reason = words.text("ui-rules-already-last");
    let heard = host.heard();
    assert!(heard.contains(&reason), "{reason:?} is not in {heard:?}");
}
