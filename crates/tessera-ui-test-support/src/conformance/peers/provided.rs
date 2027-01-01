// SPDX-License-Identifier: GPL-3.0-or-later
//! Checks that a provider repeats no value the core already decides: the trees a provider
//! builds for them and the comparison of what it reports against the tree.

use std::collections::{HashMap, HashSet};
use std::fmt::Debug;

use tessera_i18n::Localizer;

use crate::toolkit::component::{NodeKind, NodeState, Tree, TreeNode};
use crate::toolkit::id::NodeId;

/// What a provider kept of one node it realized, in the provider's own words: the values the
/// core decides (kind, default button, row body, key, shown text) and a provider
/// must carry over, never state again.
#[derive(Clone, Debug)]
pub struct ProvidedNode {
    /// The whole node id, as the provider recorded it.
    pub id: String,
    /// The node kind the provider realized, as `format!("{:?}", NodeKind)`.
    pub kind: String,
    /// The default button of a question, sheet or dialog.
    pub default_button: Option<String>,
    /// The row body the provider draws: [`RowBody::as_str`](crate::preferences::edit::RowBody::as_str).
    pub row_body: String,
    /// The key of the node's last id segment.
    pub key: Option<String>,
    /// The text the node shows, localized.
    pub text: String,
    /// The option the control shows as chosen: its index, for a choice row.
    pub selected: Option<usize>,
}

/// A tree with one row per [`ControlId`](crate::preferences::edit::ControlId), keyed by the
/// control's own id, named by its label and drawn in the look its row declares
/// ([`row_look`](crate::preferences::pages::rows::row_look)), and one note per rule-editor text: the rows and
/// words the reference trees do not hold, for [`assert_provider_repeats_no_core_value`].
pub fn control_and_rule_form_tree() -> Tree {
    use crate::preferences::edit::ControlId;
    use crate::preferences::pages::rows::row_look;
    use crate::toolkit::component::TextRef;
    use crate::toolkit::id::Surface;

    let group = NodeId::root(Surface::Preferences)
        .child("window")
        .keyed("page", "controls")
        .keyed("group", "controls");
    let mut children: Vec<TreeNode> = ControlId::ALL
        .iter()
        .map(|control| {
            let row = TreeNode::new(group.keyed("row", control.id()), NodeKind::ListRow)
                .with_text(TextRef::new(control.label_id()));
            match row_look(control.id()) {
                Some(look) => row.with_look(look),
                None => row,
            }
        })
        .collect();
    for key in RULE_FORM_TEXTS {
        children.push(
            TreeNode::new(group.keyed("note", key.as_str()), NodeKind::Note)
                .with_text(TextRef::new(key)),
        );
    }
    // The colour control has no row of its own in the reference trees: one pick of the picker.
    children.push(
        TreeNode::new(group.keyed("color", "accent"), NodeKind::Color)
            .with_text(TextRef::new(tessera_i18n::ids::UI_LABEL_ACCENT_COLOR))
            .with_state(NodeState::Text(CONFORMANCE_COLOR.to_owned())),
    );
    children.extend(rule_monitor_choices(&group));
    let root = TreeNode::new(group, NodeKind::Group).with_children(children);
    Tree::new(root).expect("the control ids are unique")
}

fn rule_monitor_choices(group: &NodeId) -> Vec<TreeNode> {
    use std::rc::Rc;
    use tessera_core::{RuleDestination, StableMonitor};
    use tessera_ui::PreferencesModel;
    use tessera_ui::preferences::edit::Edit;
    use tessera_ui::preferences::pages::rules::RulesPageState;
    use tessera_ui::preferences::{OpenWindows, RulesState, WorkspaceAssignmentRow};
    use tessera_ui::toolkit::id::Surface;

    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut nodes = Vec::new();
    for (key, count, saved, expected) in [
        ("single", 1, false, None),
        ("connected", 2, false, Some(0)),
        ("disconnected", 1, true, Some(2)),
    ] {
        let mut model = PreferencesModel::new(&localizer);
        model.rule_monitor_choices = [("port-a", "Studio"), ("port-b", "Portrait")]
            .into_iter()
            .take(count)
            .map(|(key, name)| StableMonitor::new(key, name).unwrap())
            .collect();
        if saved {
            model
                .workspace_assignment_rows
                .push(WorkspaceAssignmentRow {
                    id: "Example".into(),
                    window_titles: Vec::new(),
                    enabled: true,
                    destination: RuleDestination::current_on(
                        StableMonitor::new("port-absent", "Travel monitor").unwrap(),
                    ),
                });
        }
        let state = RulesState::new(
            model.clone(),
            Rc::clone(&localizer),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
        );
        let mut page = RulesPageState::new(
            NodeId::root(Surface::Preferences).child("window"),
            state,
            Box::new(move || model.clone()),
        );
        if saved {
            let edit = page
                .tree()
                .nodes()
                .find(|node| node.id.to_string().ends_with("/controls/edit"))
                .expect("saved monitor rule has an edit button")
                .id
                .clone();
            page.on_event(&edit, Edit::Press);
        } else {
            page.open_new_rule(Some("Example"), None);
        }
        let choice = page
            .dialog()
            .expect("rule editor")
            .nodes()
            .find(|node| node.id.to_string().ends_with("/then/monitor/choice"));
        assert_eq!(choice.and_then(|node| node.selected), expected);
        if let Some(choice) = choice {
            let mut choice = choice.clone();
            choice.id = group.keyed("rule-monitor", key);
            nodes.push(choice);
        } else {
            assert!(expected.is_none());
        }
    }
    nodes
}

/// The colour the conformance tree's picker shows.
pub const CONFORMANCE_COLOR: &str = "#336699";

/// The fake contributed page with every node it can show: a refused text kept in its entry,
/// the refusal under it, the running listener's line and the core's restore footer.
pub fn contributed_page_tree() -> Tree {
    use crate::SectionId;
    use crate::extension::SectionContribution;
    use crate::preferences::edit::ControlId;
    use crate::preferences::pages::{
        driver::PreferencesPage, notices::state::NoticesState, rows::RowsError,
    };
    use crate::preferences::window_controller::{PageOpener, WindowController, WindowInput};
    use crate::preferences::{McpListenerState, PreferencesModel, SessionTerms};
    use crate::test_support::extension::{FAKE_SECTION, FakeSection, fake_page};
    use crate::toolkit::component::{Level, Look, TextRef};
    use crate::toolkit::id::Surface;
    use std::rc::Rc;

    struct Pages(PreferencesModel, NodeId);
    impl PageOpener for Pages {
        fn snapshot(&self) -> Option<PreferencesModel> {
            Some(self.0.clone())
        }

        fn restorable_controls(&self, section: SectionId) -> &'static [ControlId] {
            if section == FAKE_SECTION {
                &[ControlId::McpEnabled]
            } else {
                &[]
            }
        }

        fn open(&self, _: SectionId) -> Result<Box<dyn PreferencesPage>, RowsError> {
            let model = self.0.clone();
            FakeSection.open(self.1.clone(), Rc::new(move || model.clone()))
        }

        fn set_localizer(&self, _: Rc<Localizer>) {}
    }

    let window = NodeId::root(Surface::Preferences).child("window");
    let content = window.child("content");
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    model.general.mcp_listener = McpListenerState::Running;
    let mut page = fake_page(&content, &model, "draft", Some("refused"), "selected");
    let mut controller = WindowController::new(
        NoticesState::new(window, content.clone(), true, false),
        SessionTerms::default(),
        localizer,
    )
    .with_pages(Box::new(Pages(model, content)));
    let mut host = Vec::new();
    controller.handle(WindowInput::Open { page: None }, &mut host);
    controller.handle(WindowInput::SectionPicked(FAKE_SECTION), &mut host);
    let finished = controller
        .finished_page()
        .expect("the contributed page opens");
    let levels = page.id.child("level");
    let mut group = TreeNode::new(levels.clone(), NodeKind::Group).with_look(Look::Levels);
    for (key, title) in [("none", "Nothing"), ("see", "See"), ("change", "Change")] {
        let mut chip = TreeNode::new(levels.keyed("level", key), NodeKind::Chip)
            .with_text(TextRef::verbatim(title))
            .with_state(NodeState::Checked(key == "see"));
        if key == "see" {
            chip = chip.with_prominent();
        }
        group.children.push(chip);
    }
    let badge = TreeNode::new(page.id.child("active-badge"), NodeKind::Info)
        .with_look(Look::NavBadge(Level::Success))
        .with_text(TextRef::verbatim("Active"));
    let shortcut = TreeNode::new(page.id.child("shortcut"), NodeKind::ShortcutRecorder)
        .with_shortcut_action(TextRef::verbatim("Set shortcut"))
        .with_subject(TextRef::verbatim("writing"))
        .with_state(NodeState::Text(String::new()));
    page.children.extend([group, badge, shortcut]);
    let foot = crate::preferences::window_controller::restore_foot(&page.id);
    page.children.push(
        finished
            .get(&foot)
            .expect("the core restore footer")
            .clone(),
    );
    Tree::new(page).expect("the fake page ids are unique")
}

/// The Layouts page as the core builds it with [`profile`](crate::toolkit::profile::Profile)
/// `P` for a session with a standard output and a portrait one waiting for its suggestion:
/// the notice with Apply and Dismiss and one suggestion row per output, on the way from the
/// page root and without the rest of the page, for [`assert_provider_repeats_no_core_value`]
/// (the reference trees hold none of them; the opt-out switch is in
/// [`control_and_rule_form_tree`]).
pub fn layout_suggestion_page_tree<P: crate::toolkit::profile::Profile + 'static>() -> Tree {
    use std::cell::RefCell;
    use std::rc::Rc;

    use crate::SectionId;
    use crate::preferences::pages::notices::state::NoticesState;
    use crate::preferences::pages::page_set::PageSet;
    use crate::preferences::window_controller::{WindowCommand, WindowController, WindowInput};
    use crate::preferences::{LayoutSuggestionRow, PreferencesModel, SessionTerms, WindowSession};
    use crate::toolkit::id::Surface;
    use tessera_core::layout::{LayoutId, OutputClass};

    let window = NodeId::root(Surface::Preferences).child("window");
    let rows = vec![
        LayoutSuggestionRow {
            output: "DP-1".to_owned(),
            name: "DP-1".to_owned(),
            class: OutputClass::Standard,
            width_mm: 600,
            measured: true,
            layout: None,
        },
        LayoutSuggestionRow {
            output: "DP-2".to_owned(),
            name: "DP-2".to_owned(),
            class: OutputClass::Portrait,
            width_mm: 340,
            measured: false,
            layout: Some(LayoutId::Row),
        },
    ];
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    let held = Rc::new(RefCell::new(model));
    let read = Rc::clone(&held);
    let words = Rc::new(Localizer::with_locale("en"));
    let content = window.child("content");
    let session = WindowSession::new(
        Rc::clone(&words),
        Rc::new(|_| Ok(())),
        Rc::new(move || read.borrow().clone()),
        NoticesState::new(window.clone(), content.clone(), true, false),
    );
    let mut controller =
        WindowController::sharing(session.shared_notices(), SessionTerms::default(), words)
            .with_pages(Box::new(PageSet::<P>::new(session, window, content)));
    let mut commands = Vec::new();
    controller.handle(
        WindowInput::Open {
            page: Some(SectionId::Layouts.id().to_owned()),
        },
        &mut commands,
    );
    assert!(
        !controller
            .finished_page()
            .unwrap()
            .nodes()
            .any(|node| node.id.key("banner") == Some("layout-suggestion"))
    );
    commands.clear();
    held.borrow_mut().layout_suggestions = rows;
    controller.handle(WindowInput::ModelChanged, &mut commands);
    assert!(
        commands
            .iter()
            .any(|command| matches!(command, WindowCommand::Render))
    );
    let tree = controller
        .finished_page()
        .expect("the layouts page stays open");
    let mut kept: Vec<NodeId> = Vec::new();
    for node in tree.nodes() {
        let shown = node.anchor.as_deref() == Some("layouts.suggestion")
            || node.id.key("banner") == Some("layout-suggestion");
        if shown && !kept.iter().any(|id| node.id.is_under(id)) {
            kept.push(node.id.clone());
        }
    }
    assert_eq!(
        kept.len(),
        2,
        "the page shows the suggestion rows and the band"
    );
    let mut root = tree.root().clone();
    prune(&mut root, &kept);
    Tree::new(root).expect("a pruned tree keeps unique ids")
}

/// The two bands of a swap on the Layouts page: the offer for one that does not fit, with Apply
/// and Dismiss, and the Undo of the one before it.
pub fn swap_bands_tree() -> Tree {
    use crate::preferences::pages::notices::state::NoticesState;
    let window = NodeId::root(crate::toolkit::id::Surface::Preferences).child("window");
    let root = window.keyed("page", "swap");
    let mut notices = NoticesState::new(window.clone(), window.child("content"), true, false);
    let (offer, undo) = crate::conformance::sweep::swap_rows();
    notices.offer_swap(&Some(offer), &Some(undo));
    let bands = notices.swap_bands_under(&root);
    Tree::new(TreeNode::new(root, NodeKind::Group).with_children(bands))
        .expect("each band has its own id")
}

/// The band of a configuration file that Tessera cannot use.
pub fn broken_configuration_tree() -> Tree {
    use crate::preferences::{PreferencesModel, pages::notices::state::NoticesState};
    let window = NodeId::root(crate::toolkit::id::Surface::Preferences).child("window");
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.configuration_fault = Some(tessera_ui::preferences::ConfigurationFault {
        title: "The configuration file has an error on line 14".into(),
        code: Some("14  window-margin-size: 8px".into()),
        reason: "Use a whole number.".into(),
    });
    let mut notices = NoticesState::new(window.clone(), window.child("content"), false, false);
    notices.follow_configuration(&model);
    let band = notices.band().unwrap();
    assert_configuration_band(&band, &Localizer::with_locale("en"));
    Tree::new(band).expect("one configuration band")
}

fn assert_configuration_band(band: &TreeNode, localizer: &Localizer) {
    use crate::toolkit::component::Look;
    let [body, open, retry] = band.children.as_slice() else {
        panic!("the configuration band needs its text and both recovery actions");
    };
    let lines: Vec<_> = body
        .children
        .iter()
        .map(|line| line.text.as_ref().unwrap().resolve(localizer))
        .collect();
    assert_eq!(lines.len(), 6);
    assert_eq!(body.children[3].look, Look::Command);
    assert_eq!(lines[3], "14  window-margin-size: 8px");
    assert_eq!(
        band.accessible_name.as_ref().unwrap().resolve(localizer),
        lines.join("\n")
    );
    for (button, label) in [(open, "ui-config-open"), (retry, "ui-feedback-retry")] {
        assert_eq!(button.kind, NodeKind::Button);
        let name = button.accessible_name.as_ref().or(button.text.as_ref());
        assert_eq!(name.unwrap().resolve(localizer), localizer.text(label));
    }
}

/// The texts and the buttons an interface has to draw one by one: a part it leaves out is a
/// failure that the user cannot see or cannot end. The sheet itself is not one of them: the check
/// of WinUI paints it inside the page, where it is no dialog.
#[cfg(test)]
fn drawn_in_full() -> std::collections::HashSet<String> {
    failure_parts()
        .iter()
        .flat_map(Tree::nodes)
        .filter(|node| node.kind != NodeKind::Sheet)
        .filter(|node| node.text.is_some() || node.kind == NodeKind::Button)
        .map(|node| node.id.to_string())
        .collect()
}

/// "Issues" with its four problems, the sheet of the ignored settings and the band of the file.
#[cfg(test)]
fn failure_parts() -> [Tree; 3] {
    let [page, sheet] = crate::conformance::problem_trees();
    let issues = page
        .nodes()
        .find(|node| node.id.key("group") == Some("warnings"))
        .expect("the page has a group of issues");
    let issues = Tree::new(issues.clone()).expect("a part of a tree keeps unique ids");
    [issues, sheet, broken_configuration_tree()]
}

/// Drops from `node` every child that is neither on the way to nor under a `kept` node.
fn prune(node: &mut TreeNode, kept: &[NodeId]) {
    node.children.retain(|child| {
        kept.iter()
            .any(|id| id.is_under(&child.id) || child.id.is_under(id))
    });
    for child in &mut node.children {
        if !kept.iter().any(|id| child.id.is_under(id)) {
            prune(child, kept);
        }
    }
}

/// The catalog ids [`RuleEditorTexts`](crate::preferences::rule_form::RuleEditorTexts) reads.
pub(super) const RULE_FORM_TEXTS: [tessera_i18n::Message; 7] = [
    tessera_i18n::ids::UI_RULE_EDITOR_WHEN,
    tessera_i18n::ids::UI_RULE_EDITOR_THEN,
    tessera_i18n::ids::UI_RULE_EDITOR_EFFECT_AREA,
    tessera_i18n::ids::UI_RULE_EDITOR_NEEDS_APP,
    tessera_i18n::ids::UI_RULE_EDITOR_REGEX_NOTE,
    tessera_i18n::ids::UI_RULE_EDITOR_APP_HELP,
    tessera_i18n::ids::UI_RULE_EDITOR_APP_PLACEHOLDER,
];

/// Panics when a provider states a value again that the core decides. `provided` holds what
/// the provider kept of the nodes of `trees` (from [`control_and_rule_form_tree`] too); every
/// one must equal the core's decision: the node kind, the default button
/// ([`dialogs::default_button`](crate::preferences::pages::dialogs::default_button)), the
/// row body and link of its key
/// ([`row_body`](crate::preferences::edit::row_body)),
/// the label of a control id ([`ControlId::label_id`](crate::preferences::edit::ControlId)),
/// the rule-editor words ([`RuleEditorTexts`](crate::preferences::rule_form::RuleEditorTexts))
/// and the text of every `tessera-i18n` key. A value hard-coded in the provider that the core
/// words differently fails here; a tree the provider left empty fails too. `without_peer` names
/// the nodes for which the toolkit has no peer that the test can read; any other node that is
/// realized and was not provided fails.
pub fn assert_provider_repeats_no_core_value(
    trees: &[Tree],
    localizer: &Localizer,
    provided: &[ProvidedNode],
    without_peer: &dyn Fn(&TreeNode) -> bool,
) {
    assert_provider_values_match(trees, localizer, provided, without_peer);

    let mut corrupted = provided.to_vec();
    corrupted[0].kind = "Corrupted".to_owned();
    tessera_backend_test_support::expected_panic::expect_refusal("kind of", || {
        assert_provider_values_match(trees, localizer, &corrupted, without_peer);
    });
    let mut corrupted = provided.to_vec();
    let chosen = corrupted
        .iter_mut()
        .find(|node| node.selected.is_some())
        .expect("a choice row shows a chosen option");
    chosen.selected = chosen.selected.map(|at| at + 1);
    tessera_backend_test_support::expected_panic::expect_refusal("chosen option of", || {
        assert_provider_values_match(trees, localizer, &corrupted, without_peer);
    });
}

pub(super) fn assert_provider_values_match(
    trees: &[Tree],
    localizer: &Localizer,
    provided: &[ProvidedNode],
    without_peer: &dyn Fn(&TreeNode) -> bool,
) {
    use crate::preferences::edit::{ControlId, row_body};
    use crate::preferences::pages::dialogs;
    use crate::preferences::rule_form::RuleEditorTexts;

    // Two trees may share an id (the Free and Licensed Pro pages): each node of `trees` takes the
    // next node the provider kept under its id, in the order of `trees`.
    let mut by_id: HashMap<&str, std::collections::VecDeque<&ProvidedNode>> = HashMap::new();
    for node in provided {
        by_id.entry(node.id.as_str()).or_default().push_back(node);
    }
    let rule_texts = RuleEditorTexts::new(localizer);
    let rule_words = [
        &rule_texts.when,
        &rule_texts.then,
        &rule_texts.effect_area,
        &rule_texts.needs_app,
        &rule_texts.regex_note,
        &rule_texts.app_help,
        &rule_texts.app_placeholder,
    ];
    for tree in trees {
        for node in tree.nodes() {
            if let Some(button) = dialogs::default_button(node) {
                assert!(
                    tree.get(&button).is_some(),
                    "{} names the default button {button}, which is not in the tree",
                    node.id
                );
            }
        }
    }
    let mut missing = Vec::new();
    let (mut checked, mut rule_checked, mut texts) = (0, 0, 0);
    let mut controls = std::collections::HashSet::new();
    let expected = trees.iter().flat_map(|tree| {
        let realized: HashSet<_> = tree.realized_nodes(false).map(|node| &node.id).collect();
        tree.nodes()
            .map(move |node| (node, realized.contains(&node.id)))
    });
    for (node, realized) in expected {
        let id = node.id.to_string();
        let Some(got) = by_id.get_mut(id.as_str()).and_then(|kept| kept.pop_front()) else {
            // The body of a closed fold has no peer.
            if realized && !without_peer(node) {
                missing.push(id);
            }
            continue;
        };
        checked += 1;
        assert_eq!(got.kind, format!("{:?}", node.kind), "kind of {id}");
        assert_eq!(got.selected, node.selected, "chosen option of {id}");
        assert_eq!(
            got.default_button,
            dialogs::default_button(node).map(|button| button.to_string()),
            "default button of {id}"
        );
        let last = id.rsplit('/').next().unwrap_or_default();
        let key = last.split_once(':').map(|(_, key)| key);
        assert_eq!(got.key.as_deref(), key, "key of {id}");
        assert_eq!(
            got.row_body,
            row_body(key.unwrap_or_default()).as_str(),
            "row body of {id}"
        );
        if let Some(control) = key.and_then(ControlId::parse) {
            controls.insert(control.id());
            assert_eq!(got.key.as_deref(), Some(control.id()), "control id of {id}");
            assert_eq!(
                got.text,
                control.label_id().text(localizer),
                "label of {id}"
            );
        }
        if let Some(text) = &node.text {
            texts += 1;
            assert_eq!(got.text, text.resolve(localizer), "text of {id}");
            if let Some(index) = RULE_FORM_TEXTS
                .iter()
                .position(|word| word.as_str() == text.id)
            {
                rule_checked += 1;
                assert_eq!(&got.text, rule_words[index], "rule-editor text of {id}");
            }
        }
    }
    assert!(checked > 0, "the provider kept no node of the trees");
    assert!(missing.is_empty(), "no native peer for {missing:#?}");
    assert_eq!(
        controls.len(),
        ControlId::ALL.len(),
        "every control id is realized"
    );
    assert_eq!(
        rule_checked,
        RULE_FORM_TEXTS.len(),
        "every rule-editor text is realized"
    );
    assert!(texts > 0, "no node shows a text");
}

#[cfg(test)]
mod tests;

/// First page with the consent action available.
pub fn integration_page_tree() -> Tree {
    use crate::preferences::pages::areas_state::AreasPageState;
    let mut model = crate::view_model::UiModel::for_locale("en").preferences;
    crate::preferences::capture::missing_integration(&mut model);
    AreasPageState::new(
        NodeId::root(crate::toolkit::id::Surface::Preferences).child("content"),
        Box::new(move || (model.clone(), crate::preferences::OpenWindows::Unsupported)),
    )
    .tree()
    .clone()
}
