// SPDX-License-Identifier: GPL-3.0-or-later
//! What the node hands a peer: the form it is realized in, the
//! automation id of a control, the section and symbol of a nav item, the group of a radio,
//! the mark of a page title, the text a number shows and the state of a recorder. A library
//! reads these fields; it parses no node id and keeps no copy of the state.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::SectionId;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::nav::{self, NavState};
use tessera_ui::preferences::pages::shell::{page_head_id, shell};
use tessera_ui::preferences::pages::shortcuts::{ShortcutsPageState, page_id};
use tessera_ui::toolkit::component::{
    Look, NodeKind, NodeState, NumberState, Symbol, TagTone, TextRef, Tree, TreeNode,
};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Ground, ResolvedNode, ToolkitFactory};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_test_support::test_support::{RecordingFactory, RecordingPeer};

/// A [`RecordingFactory`] that also keeps each node it is asked to create.
struct Capturing {
    inner: RecordingFactory,
    created: Rc<RefCell<Vec<ResolvedNode>>>,
}

macro_rules! capturing_methods {
    ($($method:ident => $peer:ident),* $(,)?) => {
        $(fn $method(&mut self, node: &ResolvedNode) -> Self::$peer {
            self.created.borrow_mut().push(node.clone());
            self.inner.$method(node)
        })*
    };
}

impl ToolkitFactory for Capturing {
    type Control = RecordingPeer;
    type Window = RecordingPeer;
    type List = RecordingPeer;
    type Card = RecordingPeer;
    type Board = RecordingPeer;
    type Dialog = RecordingPeer;
    type Toast = RecordingPeer;
    type ShortcutRecorder = RecordingPeer;
    type Search = RecordingPeer;
    type Diagram = RecordingPeer;
    type Hud = RecordingPeer;
    type Tray = RecordingPeer;
    type Notifier = RecordingPeer;

    capturing_methods! {
        window => Window,
        header => Control,
        footer => Control,
        sidebar => Control,
        nav_item => Control,
        search => Search,
        page => Control,
        group => Control,
        fold => Control,
        card => Card,
        list => List,
        list_row => Control,
        chip => Control,
        diagram => Diagram,
        preview => Diagram,
        switch => Control,
        choice => Control,
        radio => Control,
        entry => Control,
        number => Control,
        color => Control,
        button => Control,
        menu_button => Control,
        link => Control,
        note => Control,
        field_button => Control,
        feedback => Control,
        info => Control,
        banner => Control,
        table => Control,
        dialog => Dialog,
        question => Dialog,
        sheet => Dialog,
        toast => Toast,
        secondary_surface => Dialog,
        hud => Hud,
        tray_menu => Tray,
        menu_item => Control,
        notification => Notifier,
        shortcut_recorder => ShortcutRecorder,
        area_board => Board,
        search_popup => Search,
        text_field => Control,
        separator => Control,
    }
}

fn english() -> Rc<Localizer> {
    Rc::new(Localizer::with_locale("en"))
}

fn root() -> NodeId {
    NodeId::root(Surface::Preferences)
}

fn content() -> NodeId {
    root().child("window").child("content")
}

/// The nodes a library is handed for `tree`, in the form asked for.
fn realized(tree: &Tree, compact: bool) -> Vec<ResolvedNode> {
    let created = Rc::new(RefCell::new(Vec::new()));
    let mut realizer = Realizer::new(Capturing {
        inner: RecordingFactory::default(),
        created: Rc::clone(&created),
    });
    realizer.set_compact(compact);
    realizer
        .realize(
            tree,
            &DrawnValues::DEFAULT,
            &english(),
            Placement::Containers,
        )
        .expect("the tree realizes");
    created.borrow().clone()
}

fn at<'a>(nodes: &'a [ResolvedNode], id: &NodeId) -> &'a ResolvedNode {
    nodes
        .iter()
        .find(|node| node.id == *id)
        .unwrap_or_else(|| panic!("{id} is realized"))
}

fn window_of(children: impl IntoIterator<Item = TreeNode>) -> Tree {
    Tree::new(TreeNode::new(root().child("window"), NodeKind::Window).with_children(children))
        .expect("the ids are unique and nested")
}

#[test]
fn a_node_says_the_form_it_is_realized_in() {
    let tree = window_of([TreeNode::new(
        root().child("window").child("note"),
        NodeKind::Note,
    )]);
    let note = root().child("window").child("note");
    assert!(!at(&realized(&tree, false), &note).compact);
    assert!(at(&realized(&tree, true), &note).compact);
}

#[test]
fn a_control_of_a_row_carries_its_automation_id() {
    let list = root().child("window").child("list");
    let row = list.keyed("row", "focus-main");
    let number = row.child("number");
    let tree = window_of([TreeNode::new(list.clone(), NodeKind::Group).with_child(
        TreeNode::new(row.clone(), NodeKind::ListRow)
            .with_text(TextRef::new(tessera_i18n::ids::UI_NAV_BRAND))
            .with_child(TreeNode::new(row.child("switch"), NodeKind::Switch))
            .with_child(TreeNode::new(number.clone(), NodeKind::Number))
            .with_child(TreeNode::new(row.child("help"), NodeKind::Note)),
    )]);
    let nodes = realized(&tree, false);

    let switch = at(&nodes, &row.child("switch"));
    assert_eq!(switch.automation_id.as_deref(), Some("focus-main"));
    assert_eq!(switch.value_automation_id, None);
    let number = at(&nodes, &number);
    assert_eq!(number.automation_id.as_deref(), Some("focus-main"));
    assert_eq!(
        number.value_automation_id.as_deref(),
        Some("focus-main.value"),
        "the box of a number is named by the core"
    );
    assert_eq!(at(&nodes, &row.child("help")).automation_id, None);
    assert_eq!(at(&nodes, &row).automation_id, None, "a row is no control");
    let loose = window_of([TreeNode::new(
        root().child("window").child("go"),
        NodeKind::Button,
    )]);
    assert_eq!(
        at(
            &realized(&loose, false),
            &root().child("window").child("go")
        )
        .automation_id,
        None,
        "a control outside a row has no id"
    );
}

#[test]
fn a_nav_item_carries_its_section_and_symbol() {
    let tree = shell(|_| true, SectionId::Session, None);
    let nodes = realized(&tree, false);
    let items: Vec<&ResolvedNode> = nodes
        .iter()
        .filter(|node| node.kind == NodeKind::NavItem)
        .collect();
    assert_eq!(items.len(), SectionId::all().len());
    for (item, &section) in items.iter().zip(SectionId::all()) {
        assert_eq!(item.section, Some(section), "{}", item.id);
        assert_eq!(item.symbol, Some(Symbol::Section(section)), "{}", item.id);
        assert_eq!(item.text, Some(section.message_id().text(&english())));
        assert_eq!(item.id, nav::item_id(section));
        assert_eq!(nav::section_of(&item.id), Some(section));
    }
    assert!(
        nodes
            .iter()
            .filter(|node| node.kind != NodeKind::NavItem)
            .all(|node| node.section.is_none()),
        "only a nav item names a section"
    );
}

#[test]
fn a_number_carries_the_text_it_shows() {
    let number = |value, draft: Option<&str>| NumberState {
        value,
        low: 2,
        high: 10,
        step: 1,
        draft: draft.map(str::to_owned),
    };
    assert_eq!(number(7, None).knob_value(), 7);
    assert_eq!(
        number(99, None).knob_value(),
        10,
        "the knob rests at the end"
    );
    assert_eq!(number(0, None).knob_value(), 2);
    assert_eq!(
        number(99, None).shown_text(),
        "99",
        "the box shows the value as it is"
    );
    assert_eq!(number(7, Some("1x")).shown_text(), "1x", "the draft wins");

    let id = root().child("window").child("size");
    let tree = window_of([
        TreeNode::new(id.clone(), NodeKind::Number)
            .with_state(NodeState::Number(number(7, Some("1x")))),
        TreeNode::new(root().child("window").child("plain"), NodeKind::Number)
            .with_state(NodeState::Number(number(7, None))),
        TreeNode::new(root().child("window").child("note"), NodeKind::Note),
    ]);
    let nodes = realized(&tree, false);
    assert_eq!(at(&nodes, &id).shown_text.as_deref(), Some("1x"));
    assert_eq!(
        at(&nodes, &root().child("window").child("plain"))
            .shown_text
            .as_deref(),
        Some("7")
    );
    assert_eq!(
        at(&nodes, &root().child("window").child("note")).shown_text,
        None
    );
}

#[test]
fn a_radio_carries_the_node_that_groups_it() {
    let window = root().child("window");
    let plain = window.child("plain");
    let wrapped = window.child("wrapped");
    let option = wrapped.keyed("option", "tile");
    let tree = window_of([
        TreeNode::new(plain.clone(), NodeKind::Group)
            .with_child(TreeNode::new(plain.child("radio"), NodeKind::Radio)),
        TreeNode::new(wrapped.clone(), NodeKind::Group).with_child(
            TreeNode::new(option.clone(), NodeKind::Group)
                .with_child(TreeNode::new(option.child("radio"), NodeKind::Radio))
                .with_child(TreeNode::new(option.child("hint"), NodeKind::Note)),
        ),
    ]);
    let nodes = realized(&tree, false);
    assert_eq!(at(&nodes, &plain.child("radio")).radio_group, Some(plain));
    assert_eq!(
        at(&nodes, &option.child("radio")).radio_group,
        Some(wrapped)
    );
    assert_eq!(at(&nodes, &option.child("hint")).radio_group, None);
}

#[test]
fn the_title_that_opens_a_page_is_marked() {
    let window = root().child("window");
    let section = window.child("content").keyed("page", SectionId::Rules.id());
    let card = section.child("card");
    let head = page_head_id(&section);
    let tree = window_of([
        TreeNode::new(window.child("content"), NodeKind::Page).with_child(
            TreeNode::new(section.clone(), NodeKind::Group)
                .with_child(
                    TreeNode::new(head.clone(), NodeKind::Group)
                        .with_child(TreeNode::new(head.child("title"), NodeKind::Info)),
                )
                .with_child(
                    TreeNode::new(card.clone(), NodeKind::Card)
                        .with_child(TreeNode::new(card.child("title"), NodeKind::Info)),
                ),
        ),
    ]);
    let nodes = realized(&tree, false);
    assert!(at(&nodes, &head.child("title")).page_title);
    assert!(
        !at(&nodes, &card.child("title")).page_title,
        "a card's title is drawn"
    );
    assert!(!at(&nodes, &section).page_title);
}

#[test]
fn an_empty_action_recorder_names_its_subject_and_shows_its_action() {
    let id = root().child("window").child("recorder");
    let action = TreeNode::new(id.clone(), NodeKind::ShortcutRecorder)
        .with_shortcut_action(TextRef::verbatim("Set shortcut"))
        .with_subject(TextRef::verbatim("writing"))
        .with_state(NodeState::Text(String::new()));
    let nodes = realized(&window_of([action]), false);
    let recorder = at(&nodes, &id);
    assert_eq!(recorder.off_text.as_deref(), Some("Set shortcut"));
    let spoken = recorder.spoken_label.as_deref().unwrap();
    assert!(spoken.contains("writing") && spoken.contains("Set shortcut"));
}

#[test]
fn an_empty_shortcuts_command_keeps_its_disabled_caption() {
    let mut model = PreferencesModel::new(&english());
    model
        .shortcuts
        .command_accelerators
        .insert("focus-main".into(), String::new());
    let state = ShortcutsPageState::new(content(), english(), Box::new(move || model.clone()));
    let id = page_id(&content())
        .child("list")
        .keyed("row", "focus-main")
        .child("controls")
        .child("recorder");
    let nodes = realized(state.tree(), false);
    let recorder = at(&nodes, &id);
    assert!(recorder.keycaps.is_empty());
    assert_eq!(
        recorder.off_text,
        Some(english().text("ui-shortcut-disabled"))
    );
}

#[test]
fn a_recorder_carries_whether_the_core_has_it_recording() {
    let model = PreferencesModel::new(&english());
    let mut state = ShortcutsPageState::new(content(), english(), Box::new(move || model.clone()));
    let focus = page_id(&content())
        .child("list")
        .keyed("row", "focus-main")
        .child("controls")
        .child("recorder");
    let other = state.recorder("cycle-layout").expect("the page lists it");
    let recording =
        |state: &ShortcutsPageState, id: &NodeId| at(&realized(state.tree(), false), id).recording;

    assert!(!recording(&state, &focus));
    let nodes = realized(state.tree(), false);
    let head_title = page_head_id(&page_id(&content())).child("title");
    assert!(
        nodes
            .iter()
            .all(|node| node.page_title == (node.id == head_title)),
        "the head of the page holds the only title the window draws once"
    );
    state.on_event(&focus, Edit::Toggle(true));
    assert!(recording(&state, &focus), "the core holds it and says it");
    assert!(!recording(&state, &other), "one recorder listens");
    state.on_event(&focus, Edit::Toggle(false));
    assert!(!recording(&state, &focus));
}

#[test]
fn a_press_on_a_nav_item_opens_its_section_in_the_core() {
    let sections = vec![SectionId::Session, SectionId::Layouts, SectionId::About];
    let mut state = NavState::new(sections, SectionId::Session);
    assert_eq!(state.shown(), SectionId::Session);

    assert_eq!(
        state.on_event(&nav::item_id(SectionId::About), Edit::Press),
        Some(SectionId::About)
    );
    assert_eq!(state.shown(), SectionId::About);
    assert_eq!(
        state.on_event(&nav::item_id(SectionId::About), Edit::Press),
        None,
        "the page is open already"
    );
    assert_eq!(
        state.on_event(&nav::item_id(SectionId::Mouse), Edit::Press),
        None,
        "a section the window does not offer opens nothing"
    );
    assert_eq!(state.shown(), SectionId::About);

    // The compact selector lists the same sections, in the same order.
    assert_eq!(
        state.on_event(&nav::selector_id(), Edit::Choice(1)),
        Some(SectionId::Layouts)
    );
    assert_eq!(state.on_event(&nav::selector_id(), Edit::Choice(9)), None);
    assert_eq!(state.on_event(&nav::selector_id(), Edit::Press), None);
    assert_eq!(state.shown(), SectionId::Layouts);
}

#[test]
fn a_fold_declares_its_disclosure_symbol() {
    let fold = root().child("window").child("more");
    let tree = window_of([
        TreeNode::new(fold.clone(), NodeKind::Fold),
        TreeNode::new(root().child("window").child("note"), NodeKind::Note),
    ]);
    let nodes = realized(&tree, false);
    assert_eq!(at(&nodes, &fold).symbol, Some(Symbol::Disclosure));
    assert_eq!(
        at(&nodes, &root().child("window").child("note")).symbol,
        None
    );
}

#[test]
fn a_row_control_says_whether_its_row_draws_the_caption() {
    let window = root().child("window");
    let row = window.child("row");
    let tree = window_of([
        TreeNode::new(row.clone(), NodeKind::ListRow)
            .with_child(TreeNode::new(row.child("switch"), NodeKind::Switch))
            .with_child(TreeNode::new(row.child("number"), NodeKind::Number))
            .with_child(TreeNode::new(row.child("choice"), NodeKind::Choice))
            .with_child(TreeNode::new(row.child("color"), NodeKind::Color))
            .with_child(TreeNode::new(row.child("entry"), NodeKind::Entry)),
        TreeNode::new(window.child("alone"), NodeKind::Switch),
    ]);
    let nodes = realized(&tree, false);
    for control in ["switch", "number", "choice", "color", "entry"] {
        assert!(at(&nodes, &row.child(control)).row_captions, "{control}");
    }
    assert!(!at(&nodes, &window.child("alone")).row_captions);
    assert!(!at(&nodes, &row).row_captions);
}

#[test]
fn an_info_with_a_value_carries_the_drawn_text_in_text() {
    let window = root().child("window");
    let fact = window.child("fact");
    let tree = window_of([
        TreeNode::new(fact.clone(), NodeKind::Info)
            .with_text(TextRef::new(tessera_i18n::ids::UI_NAV_BRAND))
            .with_state(NodeState::Text("1.2.3".to_owned())),
        TreeNode::new(window.child("plain"), NodeKind::Info)
            .with_text(TextRef::new(tessera_i18n::ids::UI_NAV_BRAND)),
    ]);
    let nodes = realized(&tree, false);
    let fact = at(&nodes, &fact);
    assert_eq!(fact.text.as_deref(), Some("1.2.3"));
    assert_eq!(
        fact.accessible_name.as_deref(),
        Some(english().text("ui-nav-brand").as_str()),
        "the label names the fact for a reader"
    );
    let plain = at(&nodes, &window.child("plain"));
    assert_eq!(plain.accessible_name, None);
}

#[test]
fn a_status_note_with_a_reported_failure_draws_and_names_the_reason() {
    use tessera_ui::preferences::pages::about::{Action, status_node};
    use tessera_ui::preferences::pages::about_state::{AboutStatus, Outcome};
    let window = root().child("window");
    let mut status = AboutStatus::default();
    status.copied(Action::Copy, Outcome::Failed("denied".to_owned()));
    let note = status_node(&window, &status).unwrap();
    let id = note.id.clone();
    let nodes = realized(&window_of([note]), false);
    let note = at(&nodes, &id);
    assert_eq!(note.text.as_deref(), Some("denied"));
    assert_eq!(note.accessible_name.as_deref(), Some("denied"));
}

#[test]
fn a_recorder_carries_keycaps_off_text_and_spoken_label() {
    let disabled_text = english().text("ui-shortcut-disabled");
    let model = PreferencesModel::new(&english());
    let state = ShortcutsPageState::new(content(), english(), Box::new(move || model.clone()));
    let focus = page_id(&content())
        .child("list")
        .keyed("row", "focus-main")
        .child("controls")
        .child("recorder");
    let nodes = realized(state.tree(), false);
    let recorder = at(&nodes, &focus);
    let accelerator = match &recorder.state {
        NodeState::Text(text) => text.clone(),
        other => panic!("{other:?}"),
    };
    if accelerator.is_empty() {
        assert!(recorder.keycaps.is_empty());
        assert_eq!(recorder.off_text.as_deref(), Some(disabled_text.as_str()));
    } else {
        assert!(!recorder.keycaps.is_empty());
        assert_eq!(recorder.off_text, None);
        let spoken = recorder.spoken_label.as_deref().expect("spoken");
        assert!(spoken.contains(&recorder.keycaps.concat()), "{spoken}");
    }
    assert!(recorder.spoken_label.is_some());
    assert_eq!(
        at(
            &nodes,
            &page_id(&content()).child("filter-row").child("search")
        )
        .keycaps,
        Vec::<String>::new()
    );
}

#[test]
fn keycaps_split_a_combination_the_way_the_mac_draws_it() {
    use tessera_ui::preferences::ModifierNames::Glyphs;
    use tessera_ui::preferences::pages::shortcuts::keycap_titles_on;
    let en = english();
    assert_eq!(
        keycap_titles_on(Glyphs, "<Alt><Shift>space", &en).concat(),
        "\u{2325}\u{21e7}Space"
    );
    assert!(keycap_titles_on(Glyphs, "", &en).is_empty());
    assert_eq!(keycap_titles_on(Glyphs, "<Hyper>j", &en), ["<Hyper>j"]);
    assert_eq!(
        keycap_titles_on(Glyphs, "<Control>Escape", &en),
        ["\u{2303}", "\u{238b}"]
    );
}

#[test]
fn a_text_says_whether_it_lies_on_a_tinted_surface() {
    let window = root().child("window");
    let verdict = window.child("verdict");
    let tree = window_of([
        TreeNode::new(verdict.clone(), NodeKind::Group)
            .with_look(Look::Verdict)
            .with_child(TreeNode::new(verdict.child("line"), NodeKind::Info)),
        TreeNode::new(window.child("tag"), NodeKind::Info).with_look(Look::Tag(TagTone::Muted)),
        TreeNode::new(window.child("plain"), NodeKind::Info),
    ]);
    let nodes = realized(&tree, false);
    assert_eq!(at(&nodes, &verdict.child("line")).ground, Ground::Tinted);
    assert_eq!(at(&nodes, &window.child("tag")).ground, Ground::Tinted);
    assert_eq!(at(&nodes, &window.child("plain")).ground, Ground::Plain);
}
