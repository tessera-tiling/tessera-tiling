// SPDX-License-Identifier: GPL-3.0-or-later
//! What a screen reader hears of the pages while the reader works with the keyboard. Native keys
//! go into the window as the platform types them, and the answers come from the accessible
//! interface.

use crate::support;
use crate::support::fixtures::{
    ALT, CONTROL, KEY_A, KEY_DOWN, KEY_RETURN, KEY_SPACE, KEY_UP, OpenWindow, Probe,
};
use tessera_i18n::Localizer;
use tessera_ui::preferences::pages::{rule_editor, rules};
use tessera_ui::preferences::{PreferencesChange, RuleFields};
use tessera_ui::toolkit::component::{NodeKind, NodeState, Tree, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::{Platform, SectionId};
use tessera_ui_qt::platform::shim::{self, Exposed};
use tessera_ui_test_support::conformance::{
    KeyedReader, ReadValue, area_rules, assert_changed_values_are_read, assert_moved_rule_is_heard,
    assert_rule_result_is_heard, model_value,
};
use tessera_ui_test_support::test_support::keeping_session::KeepingSession;

const KEY_LEFT: i32 = 0x0100_0012;
const KEY_RIGHT: i32 = 0x0100_0014;

/// The roles of `QAccessible` a reader hears again when their words change.
const ALERT: i32 = 0x08;
const STATUS_BAR: i32 = 0x17;

/// The window over a session that saves its changes. Its announcements are recorded while it lives.
struct Reader {
    open: OpenWindow,
    words: Localizer,
}

impl Drop for Reader {
    fn drop(&mut self) {
        shim::record_announcements(false);
    }
}

impl Reader {
    fn new(session: KeepingSession) -> Self {
        let (saves, reads) = (session.clone(), session.clone());
        let open = OpenWindow::builder()
            .locale("en")
            .model(session.model())
            .windows(session.windows())
            .judge(move |change, _| saves.save(change.clone()))
            .live(move |model| *model = reads.model())
            .open();
        assert!(
            support::until(|| open.root.is_active() == Some(true)),
            "the window takes the keys"
        );
        shim::record_announcements(true);
        Self {
            open,
            words: Localizer::with_locale("en"),
        }
    }

    /// The items that can stand for `node`, the one that takes the keys first.
    fn names(&self, node: &TreeNode) -> Vec<String> {
        let window = NodeId::root(Surface::Preferences).child("window");
        let content = window.child("content");
        let (switch, threshold) = rules::small_windows_controls(&content);
        let fixed = [
            (
                rules::page_id(&content).child("test").child("window"),
                "rules-test",
            ),
            (
                rule_editor::dialog_id(&window)
                    .child("when")
                    .child("app")
                    .child("entry"),
                "rules-app",
            ),
            (switch, "rules-small-windows-switch"),
            (threshold, "rules-small-windows-threshold"),
        ];
        if let Some((_, name)) = fixed.iter().find(|(id, _)| *id == node.id) {
            return vec![(*name).to_owned()];
        }
        let tree = self.tree();
        if let Some(at) = area_rules(&tree)
            .iter()
            .position(|row| row.nodes().any(|part| part.id == node.id))
        {
            let part = if node.kind == NodeKind::ListRow {
                Some("row")
            } else {
                node.id.name()
            };
            return part
                .map(|part| format!("rules-areas-{part}-{at}"))
                .into_iter()
                .collect();
        }
        let Some(key) = node.id.key("row") else {
            return Vec::new();
        };
        let row = format!("settings-row-{key}");
        match node.kind {
            NodeKind::Choice => vec![format!("{row}-box")],
            NodeKind::Number => vec![format!("{row}-slider"), format!("{row}-field")],
            NodeKind::Color | NodeKind::Entry => vec![format!("{row}-field")],
            _ => vec![row],
        }
    }

    /// The parts of the window a reader meets at `node`, each with what stands below it.
    fn read(&self, node: &TreeNode) -> Vec<Vec<Exposed>> {
        let parts = self.open.root.exposed();
        self.names(node)
            .into_iter()
            .filter_map(|name| {
                let at = parts.iter().position(|part| part.object == name)?;
                let below = parts[at + 1..]
                    .iter()
                    .take_while(|part| part.depth > parts[at].depth);
                Some(std::iter::once(&parts[at]).chain(below).cloned().collect())
            })
            .collect()
    }

    /// Gives the first item of `node` the keyboard; its name.
    fn focus(&self, node: &TreeNode) -> String {
        let shown =
            |name: &String| self.open.root.text_of(name, "visible").as_deref() == Some("true");
        let name = self
            .names(node)
            .into_iter()
            .find(shown)
            .unwrap_or_else(|| panic!("{} has no control", node.id));
        self.open.root.scroll_to_item(&name);
        assert!(self.open.root.emit(&name, "forceActiveFocus"));
        assert!(
            support::until(|| self.open.text(&name, "activeFocus") == "true"),
            "{name} takes no focus"
        );
        name
    }

    fn press(&self, key: i32, modifiers: i32, text: &str) {
        assert!(
            self.open.root.type_key(key, modifiers, text),
            "the window lost the keys"
        );
        self.open.root.release_key(key, modifiers);
        support::settle();
    }

    fn write(&self, text: &str) {
        self.press(KEY_A, CONTROL, "");
        for letter in text.chars() {
            self.press(letter.to_ascii_uppercase() as i32, 0, &letter.to_string());
        }
    }
}

impl KeyedReader for Reader {
    fn show(&mut self, section: SectionId) {
        self.open.show(section);
    }

    fn add_rule(&mut self) {
        self.open.click("rules-new", "add a rule");
        assert!(support::until(
            || self.open.text("rules-editor", "visible") == "true"
        ));
    }

    fn tree(&self) -> Tree {
        let app = self.open.app();
        let controller = app.controller();
        let page = controller.page().expect("the window shows a page");
        // The editor is a tree of its own, and it takes the keys from the page while it is open.
        page.dialog().unwrap_or(page.tree()).clone()
    }

    fn change(&mut self, node: &TreeNode, typed: &str) {
        let before = model_value(node, &self.words);
        let name = self.focus(node);
        match (node.kind, &node.state) {
            (NodeKind::Switch, _) => self.press(KEY_SPACE, 0, " "),
            (NodeKind::Choice, _) => {
                let last = node.selected.is_some_and(|at| at + 1 == node.options.len());
                self.press(if last { KEY_UP } else { KEY_DOWN }, 0, "");
            }
            (_, NodeState::Number(number)) => {
                let (less, more) = if name.ends_with("-slider") {
                    (KEY_LEFT, KEY_RIGHT)
                } else {
                    (KEY_DOWN, KEY_UP)
                };
                self.press(
                    if number.value < number.high {
                        more
                    } else {
                        less
                    },
                    0,
                    "",
                );
            }
            (NodeKind::Color, _) => {
                self.write(typed);
                self.press(KEY_RETURN, 0, "\r");
            }
            _ => self.write(typed),
        }
        let now = || model_value(self.tree().get(&node.id)?, &self.words);
        assert!(
            support::until(|| now().is_some() && now() != before),
            "the keys do not change {}: {:?}",
            node.id,
            now()
        );
        support::settle();
    }

    fn move_later(&mut self, node: &TreeNode) {
        self.focus(node);
        self.press(KEY_DOWN, ALT, "");
    }

    fn value(&self, id: &NodeId) -> Option<ReadValue> {
        let tree = self.tree();
        let node = tree.get(id)?;
        let read = self.read(node).into_iter().next()?;
        let (control, below) = read.split_first()?;
        if node.kind == NodeKind::Choice {
            return node
                .options
                .iter()
                .map(|option| option.resolve(&self.words))
                .filter(|text| !text.is_empty() && control.description.starts_with(text.as_str()))
                .max_by_key(String::len)
                .map(ReadValue::Text);
        }
        match node.state {
            NodeState::Checked(_) => control.checked.map(ReadValue::On),
            NodeState::Number(_) => {
                let number: f64 = control.value.parse().ok()?;
                Some(ReadValue::Number(number.round() as u32))
            }
            _ => std::iter::once(&control.value)
                .chain(below.iter().flat_map(|part| [&part.value, &part.name]))
                .find(|text| !text.is_empty())
                .map(|text| ReadValue::Text(text.clone())),
        }
    }

    fn heard(&mut self) -> Vec<String> {
        support::settle();
        let parts = self.open.root.exposed();
        let statuses = parts.iter().enumerate().filter_map(|(at, part)| {
            let below = parts[at + 1..]
                .iter()
                .take_while(|below| below.depth > part.depth);
            [ALERT, STATUS_BAR].contains(&part.role).then(|| {
                let words = std::iter::once(part)
                    .chain(below)
                    .map(|part| part.name.as_str());
                words.collect::<Vec<_>>().join("\n")
            })
        });
        shim::take_announcements()
            .into_iter()
            .map(|(_, text)| text)
            .chain(statuses)
            .collect()
    }

    fn focused(&self) -> Option<NodeId> {
        let has_keys =
            |name: &String| self.open.root.text_of(name, "activeFocus").as_deref() == Some("true");
        self.tree()
            .nodes()
            .filter(|node| self.names(node).iter().any(has_keys))
            .last()
            .map(|node| node.id.clone())
    }
}

fn check(suite: fn(&mut Reader, &Localizer)) {
    suite(
        &mut Reader::new(KeepingSession::new(Platform::Linux)),
        &Localizer::with_locale("en"),
    );
}

crate::support::qt_tests! {
    /// Red when a control keeps its old value for a reader after the keys changed it, or gives none.
    fn a_reader_hears_the_new_value_of_a_control() {
        check(assert_changed_values_are_read);
    }

    /// Red when the result of the rule tester is neither a status nor announced.
    fn a_reader_hears_the_result_of_the_rule_tester() {
        check(assert_rule_result_is_heard);
    }

    /// Red when Alt and Down do not move the rule, when its new place is not told, and when the
    /// keyboard leaves the rule.
    fn a_reader_hears_the_new_place_of_a_moved_rule() {
        check(assert_moved_rule_is_heard);
    }

    /// Red when a control the core turns off is told as available, or when a reader who reaches it
    /// hears its reason twice or never.
    fn a_reader_hears_the_reason_of_each_control_that_is_off_once() {
        let session = KeepingSession::new(Platform::Linux);
        for change in [
            PreferencesChange::SetWindowMargins(false),
            PreferencesChange::SetRules(RuleFields::default()),
        ] {
            session.save(change).expect("the session saves");
        }
        let mut reader = Reader::new(session);
        let mut wrong = Vec::new();
        for (section, least) in [(SectionId::Spacing, 2), (SectionId::Rules, 1)] {
            reader.show(section);
            let tree = reader.tree();
            let off: Vec<_> = tree
                .nodes()
                .filter(|node| !node.enabled)
                .filter_map(|node| Some((node, node.disabled_reason.as_ref()?.resolve(&reader.words))))
                .collect();
            assert!(off.len() >= least, "{section:?} has {} controls that say why", off.len());
            for (node, reason) in off {
                let read = reader.read(node);
                if read.is_empty() {
                    wrong.push(format!("{} is not told", node.id));
                }
                for control in read.iter().map(|parts| &parts[0]) {
                    let told = [&control.name, &control.value, &control.description];
                    let times: usize = told.iter().map(|text| text.matches(&reason).count()).sum();
                    if !control.disabled || times != 1 {
                        wrong.push(format!("{}: {reason:?} {times} times in {control:?}", node.id));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
