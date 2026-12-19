// SPDX-License-Identifier: GPL-3.0-or-later
//! The anchor of a search result names a node of the tree of its section: the core
//! answers which node the focus moves to, so no library keeps a table of its own.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{
    Presence, SECTIONS, SectionAnchors, SectionId, build_search_index,
};
use tessera_ui::preferences::pages::about;
use tessera_ui::preferences::pages::areas_state::AreasPageState;
use tessera_ui::preferences::pages::layouts_state::LayoutsPageState;
use tessera_ui::preferences::pages::rules::RulesPageState;
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::preferences::pages::shell;
use tessera_ui::preferences::pages::shortcuts::ShortcutsPageState;
use tessera_ui::preferences::{AboutState, Margins, OpenWindows, PreferencesModel, RulesState};
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::{PreferencesDraft, UiModel};

/// A profile that names every kind by itself: the test reads the tree, it does not realize it.
struct Plain;

impl Profile for Plain {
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

fn window() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

fn content() -> NodeId {
    window().child("content")
}

fn english() -> Rc<Localizer> {
    Rc::new(Localizer::with_locale("en"))
}

/// The model of a session that edits the margins one side at a time: the page shows the four
/// fields of the sides and the search offers them. It keeps saved window sessions and offers Pro,
/// so every section is offered.
fn model() -> PreferencesModel {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    // Every section is offered, so every page's anchors are checked.
    model.custom_layouts = tessera_ui::extension::FeatureGate::Locked;
    model.general.screen_padding = Margins {
        top: 10,
        right: 0,
        bottom: 0,
        left: 0,
    };
    model
}

/// The draft of the settings pages: the model of the session, as the state reads it.
fn draft() -> PreferencesDraft {
    let mut ui = UiModel::for_locale("en");
    ui.preferences = model();
    PreferencesDraft::from_model(ui)
}

/// The tree of the page of `section`, as the session's model has it.
fn page_tree(section: SectionId) -> Tree {
    let parent = content();
    let localizer = english();
    match section {
        SectionId::Application | SectionId::Spacing | SectionId::Mouse => {
            let state = SettingsState::<Plain>::new(parent, section, localizer, Box::new(draft))
                .expect("the page of the section is built");
            state.tree().clone()
        }
        SectionId::Session => {
            let state = AreasPageState::new(
                parent,
                Box::new(|| (model(), OpenWindows::Listed(Vec::new()))),
            );
            state.tree().clone()
        }
        SectionId::Layouts => {
            let state = LayoutsPageState::<Plain>::new(parent, localizer, Box::new(draft))
                .expect("the page of the section is built");
            state.tree().clone()
        }
        SectionId::Rules => {
            let state = RulesState::new(
                model(),
                localizer,
                Rc::new(|| OpenWindows::Listed(Vec::new())),
                None,
            );
            let page = RulesPageState::new(window(), state, Box::new(model));
            page.tree().clone()
        }
        SectionId::Shortcuts => {
            let state = ShortcutsPageState::new(parent, localizer, Box::new(model));
            state.tree().clone()
        }
        SectionId::About => {
            let page = about::page(&parent, &AboutState::new(model(), localizer), &model());
            let content = TreeNode::new(parent, NodeKind::Page).with_child(page);
            let root = TreeNode::new(window(), NodeKind::Window).with_child(content);
            Tree::new(root).expect("the ids of the page are unique and nested")
        }
        SectionId::Contributed(_) => unreachable!("no section is registered in this test"),
    }
}

/// The tree of the shell of the window: the header with the organization switch, the sidebar
/// and the band of the content.
fn shell_tree() -> Tree {
    shell::shell(|_| true, SectionId::Application, Some(true))
}

/// Every anchor the search offers, with the section it belongs to.
fn offered_anchors() -> Vec<(SectionId, String)> {
    build_search_index(&Localizer::with_locale("en"))
        .offered(&model())
        .entries()
        .iter()
        .map(|entry| (entry.section, entry.anchor.clone()))
        .collect()
}

/// The guard: every anchor of the search names a node: the tree of the section that offers it
/// answers where the focus goes. The switch of the header belongs to the shell, so the shell
/// answers it.
///
/// The anchors the search does not offer (the rows the Layouts page leaves out, because its
/// matrix lists every monitor) are no anchors of the search: they never reach a reader.
#[test]
fn every_anchor_the_search_offers_names_a_node() {
    let shell = shell_tree();
    let mut sections = std::collections::BTreeSet::new();
    for (section, anchor) in offered_anchors() {
        sections.insert(section);
        let page = page_tree(section);
        let found = page
            .node_of_anchor(&anchor)
            .or_else(|| shell.node_of_anchor(&anchor));
        assert!(
            found.is_some(),
            "{}: the anchor {} names no node",
            section.id(),
            anchor
        );
    }
    assert_eq!(
        sections.len(),
        SectionId::all().len(),
        "every section of the window offers an anchor"
    );
}

/// No anchor is an alias: the node of the section carries the very name the entry holds, and
/// the keys of the entries are unique.
#[test]
fn every_offered_anchor_is_the_drawn_node_name_itself() {
    let shell = shell_tree();
    let mut keys = std::collections::BTreeSet::new();
    let index = build_search_index(&Localizer::with_locale("en"));
    for entry in index.offered(&model()).entries() {
        assert!(keys.insert(entry.key.clone()), "{} repeats", entry.key);
        let page = page_tree(entry.section);
        let drawn = page
            .nodes()
            .chain(shell.nodes())
            .any(|node| node.anchor.as_deref() == Some(entry.anchor.as_str()));
        assert!(
            drawn,
            "{}: {} is not a drawn node name",
            entry.key, entry.anchor
        );
    }
}

/// A name no node answers to is answered with nothing.
#[test]
fn an_anchor_without_a_node_answers_none() {
    let page = page_tree(SectionId::Layouts);
    assert!(page.node_of_anchor("no.such.anchor").is_none());
    assert!(page.node_of_anchor("").is_none());
}

/// The anchor of a control names the row that edits it, also when the search names the
/// control by another name.
#[test]
fn the_anchor_of_a_control_names_its_row() {
    let page = page_tree(SectionId::Mouse);
    let node = page
        .node_of_anchor("general.pointer-warp")
        .expect("the row of the control");
    assert_eq!(node.id.key("row"), Some("general.pointer-warp"));
    assert!(node.id.to_string().ends_with("/control"));
}

/// The table of "Where to use" answers its own anchor: it is not a row of a control.
#[test]
fn the_table_of_the_layouts_page_answers_its_anchor() {
    let page = page_tree(SectionId::Layouts);
    let node = page
        .node_of_anchor("layouts.table")
        .expect("the table of the page");
    assert_eq!(node.kind, NodeKind::Table);
    assert!(node.id.to_string().ends_with("/where/table"));
}

/// The page and its gallery answer their own anchors: a library names their widgets by them.
#[test]
fn the_layouts_page_and_gallery_answer_their_anchors() {
    let page = page_tree(SectionId::Layouts);
    let gallery = page
        .node_of_anchor("layouts.gallery")
        .expect("the gallery of the page");
    assert!(gallery.id.to_string().ends_with("/gallery"));
    let root = page.node_of_anchor("layouts.page").expect("the page node");
    assert!(gallery.id.to_string().starts_with(&root.id.to_string()));
}

/// The rule is in the table: every anchor declared `Always` is drawn by the page of its section
/// (or by the shell) in every session, whatever the model offers.
#[test]
fn every_always_anchor_is_drawn_on_its_page() {
    let shell = shell_tree();
    for section in SECTIONS {
        let SectionAnchors::Controls(controls) = section.anchors else {
            continue;
        };
        let page = page_tree(section.id);
        for entry in controls.iter().filter(|e| e.presence == Presence::Always) {
            let drawn = page
                .node_of_anchor(entry.anchor)
                .or_else(|| shell.node_of_anchor(entry.anchor));
            assert!(
                drawn.is_some(),
                "{}: {} is not drawn",
                entry.key,
                entry.anchor
            );
        }
    }
}

#[test]
fn search_offers_the_areas_board_only_when_it_has_cards() {
    let mut areas = model();
    areas
        .workspace_layout_rows
        .push(tessera_ui::preferences::WorkspaceLayoutRow {
            workspace: 0,
            name: "Work".into(),
            layout: areas.selected_layout,
        });
    let mut view_only = model();
    view_only
        .general
        .unavailable
        .insert("workspaces.assignments".into(), "Unsupported".into());
    view_only.monitors.push((0, "Display".into()));
    let mut movable = view_only.clone();
    movable.monitor_move_targets = std::mem::take(&mut movable.monitors);

    for (model, expected) in [
        (model(), false),
        (areas, true),
        (view_only, true),
        (movable, true),
    ] {
        let index = build_search_index(&english()).offered(&model);
        let page = AreasPageState::new(
            content(),
            Box::new(move || (model.clone(), OpenWindows::Listed(Vec::new()))),
        );
        assert_eq!(
            page.tree().node_of_anchor("session.board").is_some(),
            expected
        );
        assert_eq!(
            index
                .entries()
                .iter()
                .any(|entry| entry.anchor == "session.board"),
            expected
        );
    }
}

/// A control in the closed "More options" fold of Spacing is shown only once the search opens
/// the fold: the reveal answers `true` once, and the fold is open afterwards.
#[test]
fn revealing_an_anchor_in_a_closed_fold_opens_the_fold() {
    use tessera_ui::toolkit::component::NodeState;
    let anchor = "spacing.disable-padding";
    let mut state =
        SettingsState::<Plain>::new(content(), SectionId::Spacing, english(), Box::new(draft))
            .expect("the Spacing page is built");
    let folds_open = |state: &SettingsState<Plain>| {
        state
            .tree()
            .nodes()
            .filter(|node| node.kind == NodeKind::Fold)
            .all(|fold| fold.state == NodeState::Checked(true))
    };
    assert!(!folds_open(&state), "the fold starts closed");
    assert!(state.reveal(anchor), "the fold above the row opens");
    assert!(folds_open(&state), "the fold is open");
    assert!(
        !state.reveal(anchor),
        "an open fold has nothing left to open"
    );
}
