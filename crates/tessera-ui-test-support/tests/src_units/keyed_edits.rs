// SPDX-License-Identifier: GPL-3.0-or-later
//! The rules for a control changed by keys and for the ring of a row pass a window that follows
//! the core and refuse one with the fault they are for.

use std::cell::RefCell;

use rstest::rstest;
use tessera_i18n::Localizer;
use tessera_ui::Platform;
use tessera_ui::plugin::notify_accent;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::preferences::navigation::{SECTIONS, SectionId};
use tessera_ui::toolkit::component::{NodeKind, NodeState, Tree, TreeNode};
use tessera_ui::toolkit::focus_ring::color;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui_test_support::conformance::{
    KeyedReader, ReadValue, RowRing, SessionState, area_rules, assert_changed_values_are_read,
    assert_moved_rule_is_heard, assert_row_ring_conforms, assert_rule_result_is_heard, model_value,
    sweep,
};
use tessera_ui_test_support::expect_refusal;

use super::behavior::Kinds;

/// What the accessibility side of the fake window does wrong.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Fault {
    None,
    /// It keeps the value of the first drawing.
    Stale,
    /// It says nothing when the page changes.
    Mute,
    /// It says each change twice.
    Twice,
}

struct Window {
    platform: Platform,
    pages: Vec<(SectionId, Tree)>,
    editor: Tree,
    shown: usize,
    first: Option<Tree>,
    fault: Fault,
    heard: Vec<String>,
    focus: Option<NodeId>,
    words: Localizer,
}

impl Window {
    fn new(fault: Fault) -> Self {
        Self::on(Platform::Linux, fault)
    }

    fn on(platform: Platform, fault: Fault) -> Self {
        let page = |section: SectionId, state: SessionState| {
            sweep::<Kinds>(platform)
                .find(|page| page.section == section && page.state == state)
                .expect("every section is swept")
                .tree
        };
        let pages = SECTIONS
            .iter()
            .map(|section| {
                let state = if section.id == SectionId::Rules {
                    SessionState::Populated
                } else {
                    SessionState::Fresh
                };
                (section.id, page(section.id, state))
            })
            .collect();
        Self {
            platform,
            pages,
            editor: page(SectionId::Rules, SessionState::RuleEditor),
            shown: 0,
            first: None,
            fault,
            heard: Vec::new(),
            focus: None,
            words: Localizer::with_locale("en"),
        }
    }

    fn edit(&mut self, id: &NodeId, edit: impl FnOnce(&mut TreeNode)) {
        fn find<'a>(node: &'a mut TreeNode, id: &NodeId) -> Option<&'a mut TreeNode> {
            if node.id == *id {
                return Some(node);
            }
            node.children.iter_mut().find_map(|child| find(child, id))
        }
        let mut root = self.pages[self.shown].1.root().clone();
        edit(find(&mut root, id).expect("the node stands on the page"));
        self.pages[self.shown].1 = Tree::new(root).expect("the ids stay");
    }

    fn say(&mut self, text: String) {
        let times = match self.fault {
            Fault::Mute => 0,
            Fault::Twice => 2,
            Fault::None | Fault::Stale => 1,
        };
        self.heard.extend(std::iter::repeat_n(text, times));
    }
}

/// The control of the row `id`, whether it can change or not.
fn control_of(tree: &Tree, id: ControlId) -> NodeId {
    tree.nodes()
        .find(|node| node.id.key("row") == Some(id.id()) && node.id.name() == Some("control"))
        .expect("the page has the row")
        .id
        .clone()
}

impl KeyedReader for Window {
    fn show(&mut self, section: SectionId) {
        self.shown = self
            .pages
            .iter()
            .position(|(page, _)| *page == section)
            .expect("a known section");
        self.first = Some(self.tree());
    }

    fn add_rule(&mut self) {
        self.pages[self.shown].1 = self.editor.clone();
        self.first = Some(self.tree());
    }

    fn tree(&self) -> Tree {
        self.pages[self.shown].1.clone()
    }

    fn change(&mut self, node: &TreeNode, typed: &str) {
        self.edit(&node.id, |node| match (node.kind, &mut node.state) {
            (NodeKind::Choice, _) => {
                node.selected = node.selected.map(|at| (at + 1) % node.options.len());
            }
            (_, NodeState::Checked(on)) => *on = !*on,
            (_, NodeState::Number(number)) => number.value += number.step,
            (_, NodeState::Text(text)) => typed.clone_into(text),
            (_, NodeState::None) => panic!("a control has a value"),
        });
        let id = node.id.clone();
        // The core frees the colour once the accent no longer follows the system.
        if id.key("row") == Some(ControlId::AccentFollow.id()) {
            let color = control_of(&self.tree(), ControlId::AccentColor);
            self.edit(&color, |node| node.enabled = true);
        }
        let tree = self.tree();
        // The core draws the result of another window; the words of this one stay the same.
        if let Some(verdict) = tree
            .nodes()
            .find(|node| node.id.name() == Some("verdict") && id.name() == Some("window"))
        {
            let words = &self.words;
            let text = verdict
                .nodes()
                .filter_map(|node| node.text.as_ref())
                .map(|text| text.resolve(words))
                .collect::<Vec<_>>()
                .join(" ");
            self.say(text);
        }
        self.focus = Some(id);
    }

    fn move_later(&mut self, row: &TreeNode) {
        let tree = self.tree();
        let [first, second] = [0, 1].map(|at| area_rules(&tree)[at].id.clone());
        if row.id != first {
            self.focus = Some(row.id.clone());
            self.say(self.words.text("ui-rules-already-last"));
            return;
        }
        let app = |row: &NodeId| row.child("copy").child("words").child("when").child("app");
        let texts =
            [&second, &first].map(|row| tree.get(&app(row)).expect("the name").text.clone());
        for (row, text) in [&first, &second].into_iter().zip(texts) {
            self.edit(&app(row), |node| node.text = text);
        }
        self.focus = Some(second);
        let list = match self.platform {
            Platform::Linux => "workspace",
            _ => "monitor",
        };
        self.say(format!("Slack is now {list} rule 2."));
    }

    fn value(&self, id: &NodeId) -> Option<ReadValue> {
        let now = self.tree();
        let tree = match self.fault {
            Fault::Stale => self.first.as_ref()?,
            Fault::None | Fault::Mute | Fault::Twice => &now,
        };
        model_value(tree.get(id)?, &self.words)
    }

    fn heard(&mut self) -> Vec<String> {
        std::mem::take(&mut self.heard)
    }

    fn focused(&self) -> Option<NodeId> {
        self.focus.clone()
    }
}

#[test]
fn a_window_that_follows_the_core_is_read_after_each_change() {
    let words = Localizer::with_locale("en");
    assert_changed_values_are_read(&mut Window::new(Fault::None), &words);
    let mut window = Window::new(Fault::None);
    assert_rule_result_is_heard(&mut window, &words);
}

#[rstest]
fn a_moved_rule_is_heard_as_a_rule_of_its_list(
    #[values(Platform::Linux, Platform::MacOs, Platform::Windows)] platform: Platform,
) {
    assert_moved_rule_is_heard(
        &mut Window::on(platform, Fault::None),
        &Localizer::with_locale("en"),
    );
}

#[test]
fn a_value_that_stays_old_for_the_reader_is_refused() {
    let words = Localizer::with_locale("en");
    expect_refusal("after the change", || {
        assert_changed_values_are_read(&mut Window::new(Fault::Stale), &words);
    });
}

#[rstest]
#[case::the_result_of_a_rule(assert_rule_result_is_heard::<Window>, "the result")]
#[case::the_place_of_a_rule(assert_moved_rule_is_heard::<Window>, "is not once in")]
fn a_window_that_says_nothing_or_says_it_twice_is_refused(
    #[case] check: fn(&mut Window, &Localizer),
    #[case] refusal: &str,
    #[values(Fault::Mute, Fault::Twice)] fault: Fault,
) {
    expect_refusal(refusal, || {
        check(&mut Window::new(fault), &Localizer::with_locale("en"));
    });
}

/// How the fake list paints the ring of the row with the keyboard.
#[derive(Clone, Copy, Debug)]
enum Ring {
    Whole,
    /// The next row covers the lower side.
    Cut,
    /// It stands after a click too.
    AfterAClick,
}

struct List {
    ring: Ring,
    dark: bool,
    drawn: RefCell<Option<usize>>,
}

impl RowRing for List {
    fn show(&mut self, dark: bool) {
        self.dark = dark;
    }
    fn rows(&self) -> usize {
        3
    }
    fn click(&mut self, row: usize) {
        *self.drawn.borrow_mut() = matches!(self.ring, Ring::AfterAClick).then_some(row);
    }
    fn key(&mut self, row: usize) {
        *self.drawn.borrow_mut() = Some(row);
    }
    fn size(&self, _: usize) -> (f64, f64) {
        (200.0, 40.0)
    }
    fn pixel(&self, row: usize, x: f64, y: f64) -> [u8; 3] {
        let (width, height) = self.size(row);
        let below = height - 2.0;
        let edge =
            x < 2.0 || y < 2.0 || x > width - 2.0 || (y > below && !matches!(self.ring, Ring::Cut));
        if edge && *self.drawn.borrow() == Some(row) {
            color(self.dark)
        } else {
            [128; 3]
        }
    }
}

fn list(ring: Ring) -> List {
    List {
        ring,
        dark: false,
        drawn: RefCell::new(None),
    }
}

#[test]
fn a_whole_ring_after_a_key_alone_conforms() {
    assert_row_ring_conforms(&mut list(Ring::Whole));
    notify_accent(None);
}

#[rstest]
#[case::the_next_row_covers_a_side(Ring::Cut)]
#[case::a_click_draws_it(Ring::AfterAClick)]
fn a_ring_that_is_cut_or_follows_a_click_is_refused(#[case] ring: Ring) {
    expect_refusal("top, right, bottom, left", || {
        assert_row_ring_conforms(&mut list(ring));
    });
    notify_accent(None);
}
