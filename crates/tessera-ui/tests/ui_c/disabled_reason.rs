// SPDX-License-Identifier: GPL-3.0-or-later
//! A disabled control says why: the core declares the reason on the node, the realizer hands the
//! resolved sentence to the factory, and a library never reads it back from its widget. The tray
//! and notifier peers a factory creates need not be `Send` or `Sync`.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::edit::MARGIN_STORED_ID;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::layouts_state::LayoutsPageState;
use tessera_ui::preferences::pages::{mouse, rules, spacing};
use tessera_ui::preferences::{
    BackendFacts, Margins, OpenWindows, PreferencesModel, RulesState, WorkspaceAssignmentRow,
    WorkspaceLayoutRow,
};
use tessera_ui::toolkit::component::{NodeKind, PreviewSpacing, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{ResolvedNode, ToolkitFactory, described_text};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::peers::Peer;
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui::tray::{TrayActionCallback, TrayAvailability, TrayError, TrayIcon};
use tessera_ui::view_model::{PreferencesDraft, UiModel, is_workspace_row};
use tessera_ui::{NativeNotificationBackend, NativeTrayBackend};
use tessera_ui_test_support::test_support::{RecordingFactory, RecordingPeer};

struct Plain;

impl Profile for Plain {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = usize::MAX;

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

/// A tray and notifier peer that holds an `Rc`: it is neither `Send` nor `Sync`, as a peer bound
/// to the thread of its window is.
struct ThreadBound(Rc<Cell<usize>>);

impl NativeTrayBackend for ThreadBound {
    fn availability(&self) -> TrayAvailability {
        TrayAvailability::Available
    }

    fn set_action_sink(&self, _on_action: TrayActionCallback) {}

    fn publish(
        &self,
        _icon: TrayIcon,
        _tree: &Tree,
        _localizer: &Localizer,
    ) -> Result<(), TrayError> {
        self.0.set(self.0.get() + 1);
        Ok(())
    }

    fn remove(&self) -> Result<(), TrayError> {
        Ok(())
    }
}

impl NativeNotificationBackend for ThreadBound {
    fn availability(&self) -> tessera_ui::NotificationAvailability {
        tessera_ui::NotificationAvailability::Available
    }

    fn post(
        &self,
        _tree: &Tree,
        _localizer: &Localizer,
        _callback: tessera_ui::tray::TrayActionCallback,
    ) -> Result<(), tessera_ui::NotificationError> {
        Ok(())
    }
}

impl Peer for ThreadBound {
    fn update(&mut self, _node: &ResolvedNode) {}

    fn move_to(&mut self, _index: usize) {}

    fn remove(&mut self) {}
}

/// The peer of a control: it keeps each node it is told to show.
struct Spy(Rc<RefCell<Vec<ResolvedNode>>>);

impl Peer for Spy {
    fn update(&mut self, node: &ResolvedNode) {
        self.0.borrow_mut().push(node.clone());
    }

    fn move_to(&mut self, _index: usize) {}

    fn remove(&mut self) {}
}

/// A recording factory that keeps each node it is asked to create and each node a control peer
/// is told to show, and realizes the tray and the notifier as [`ThreadBound`] peers.
struct Factory {
    inner: RecordingFactory,
    created: Rc<RefCell<Vec<ResolvedNode>>>,
    updates: Rc<RefCell<Vec<ResolvedNode>>>,
    thread_bound: Rc<Cell<usize>>,
}

impl Factory {
    fn new() -> Self {
        Self {
            inner: RecordingFactory::default(),
            created: Rc::default(),
            updates: Rc::default(),
            thread_bound: Rc::default(),
        }
    }
}

macro_rules! delegated {
    ($($method:ident => $peer:ident),* $(,)?) => {
        $(fn $method(&mut self, node: &ResolvedNode) -> Self::$peer {
            self.created.borrow_mut().push(node.clone());
            self.inner.$method(node)
        })*
    };
}

macro_rules! spied {
    ($($method:ident),* $(,)?) => {
        $(fn $method(&mut self, node: &ResolvedNode) -> Self::Control {
            self.created.borrow_mut().push(node.clone());
            Spy(Rc::clone(&self.updates))
        })*
    };
}

impl ToolkitFactory for Factory {
    type Control = Spy;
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
    type Tray = ThreadBound;
    type Notifier = ThreadBound;

    spied! {
        header,
        footer,
        sidebar,
        nav_item,
        page,
        group,
        fold,
        list_row,
        chip,
        switch,
        choice,
        radio,
        entry,
        number,
        color,
        button,
        menu_button,
        link,
        note,
        field_button,
        feedback,
        info,
        banner,
        table,
        menu_item,
        text_field,
        separator,
    }

    delegated! {
        window => Window,
        search => Search,
        card => Card,
        list => List,
        diagram => Diagram,
        preview => Diagram,
        dialog => Dialog,
        question => Dialog,
        sheet => Dialog,
        toast => Toast,
        secondary_surface => Dialog,
        hud => Hud,
        shortcut_recorder => ShortcutRecorder,
        area_board => Board,
        search_popup => Search,
    }

    fn tray_menu(&mut self, node: &ResolvedNode) -> Self::Tray {
        self.created.borrow_mut().push(node.clone());
        ThreadBound(Rc::clone(&self.thread_bound))
    }

    fn notification(&mut self, node: &ResolvedNode) -> Self::Notifier {
        self.created.borrow_mut().push(node.clone());
        ThreadBound(Rc::clone(&self.thread_bound))
    }
}

fn english() -> Localizer {
    Localizer::with_locale("en")
}

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

fn descendants(node: &TreeNode) -> Vec<&TreeNode> {
    let mut all = vec![node];
    for child in &node.children {
        all.extend(descendants(child));
    }
    all
}

/// The ids of the reasons the nodes under `nodes` declare.
fn reasons<'a>(nodes: impl IntoIterator<Item = &'a TreeNode>) -> Vec<String> {
    nodes
        .into_iter()
        .flat_map(|node| descendants(node))
        .filter_map(|node| {
            node.disabled_reason
                .as_ref()
                .map(|reason| reason.id.clone())
        })
        .collect()
}

fn page_of(
    model: &PreferencesModel,
    section: SectionId,
) -> tessera_ui::view_model::PreferencesPage {
    let ui = UiModel {
        preferences: model.clone(),
        ..UiModel::for_locale("en")
    };
    PreferencesDraft::from_model(ui)
        .pages(&english())
        .into_iter()
        .find(|page| page.section == section)
        .expect("the section is offered")
}

fn appearance_reasons(model: &PreferencesModel) -> Vec<String> {
    let page = page_of(model, SectionId::Spacing);
    let node = spacing::page::<Plain>(
        &content(),
        &page,
        true,
        PreviewSpacing::default(),
        &DrawnValues::DEFAULT,
    )
    .expect("the page builds");
    reasons([&node])
}

#[test]
fn the_margin_size_and_the_smart_margins_say_why_while_the_margins_are_off() {
    let mut model = PreferencesModel::new(&english());
    model.general.window_margins = false;
    model.general.window_margin_size = 10;
    let off = appearance_reasons(&model);
    assert!(off.contains(&"ui-disabled-smart-window-margins".to_owned()));
    assert!(
        off.contains(&MARGIN_STORED_ID.as_str().to_owned()),
        "the margin size keeps the line that says what it keeps"
    );

    model.general.window_margins = true;
    let on = appearance_reasons(&model);
    assert!(!on.contains(&"ui-disabled-smart-window-margins".to_owned()));
    assert!(!on.contains(&MARGIN_STORED_ID.as_str().to_owned()));
}

#[test]
fn the_uneven_screen_edges_say_why_until_the_sides_agree() {
    let mut model = PreferencesModel::new(&english());
    model.general.screen_padding = Margins {
        top: 1,
        right: 2,
        bottom: 3,
        left: 4,
    };
    // The one distance only shows while the page is not on the field per side.
    let page = page_of(&model, SectionId::Spacing);
    let uneven = spacing::page::<Plain>(
        &content(),
        &page,
        false,
        PreviewSpacing::default(),
        &DrawnValues::DEFAULT,
    )
    .expect("the page builds");
    assert!(reasons([&uneven]).contains(&"ui-disabled-padding-uneven".to_owned()));

    model.general.screen_padding = Margins {
        top: 4,
        right: 4,
        bottom: 4,
        left: 4,
    };
    let page = page_of(&model, SectionId::Spacing);
    let even = spacing::page::<Plain>(
        &content(),
        &page,
        false,
        PreviewSpacing::default(),
        &DrawnValues::DEFAULT,
    )
    .expect("the page builds");
    assert!(!reasons([&even]).contains(&"ui-disabled-padding-uneven".to_owned()));
}

/// The Layouts page draws its "Where to use" card itself and shows an area row only while each
/// area keeps its own layout, so the reason of a disabled area row sits on the descriptor the
/// native tabs read.
#[test]
fn the_workspace_rows_say_why_while_one_layout_per_workspace_is_off() {
    let row_reason = |per_workspace_layouts: bool| {
        let mut model = UiModel::for_locale("en");
        model.preferences.workspace_layout_rows = vec![WorkspaceLayoutRow {
            workspace: 0,
            name: "Work".to_owned(),
            layout: LayoutId::Tall,
        }];
        model.preferences.per_workspace_layouts = per_workspace_layouts;
        let controls = PreferencesDraft::from_model(model).section_controls(SectionId::Layouts);
        let row = controls
            .iter()
            .find(|control| is_workspace_row(&control.id))
            .expect("the area row is listed");
        (row.enabled, row.disabled_reason.clone())
    };
    assert_eq!(
        row_reason(false),
        (
            false,
            Some(TextRef::new(
                tessera_i18n::ids::UI_DISABLED_PER_WORKSPACE_LAYOUTS
            ))
        )
    );
    assert_eq!(row_reason(true), (true, None));
}

fn threshold_reasons(float_small_windows: bool) -> Vec<String> {
    let localizer = Rc::new(english());
    let mut model = PreferencesModel::new(&localizer);
    model.floating.float_small_windows = float_small_windows;
    let state = RulesState::new(
        model.clone(),
        localizer,
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
    );
    reasons([&rules::page(&content(), &state, &model, None, None)])
}

#[test]
fn the_small_window_limit_says_why_while_small_windows_are_not_floated() {
    assert!(threshold_reasons(false).contains(&"ui-disabled-small-window-threshold".to_owned()));
    assert!(!threshold_reasons(true).contains(&"ui-disabled-small-window-threshold".to_owned()));
}

fn mouse_reasons(backend: Option<BackendFacts>) -> Vec<String> {
    let mut model = PreferencesModel::new(&english());
    model.debug.backend = backend;
    let node = mouse::page::<Plain>(&content(), &page_of(&model, SectionId::Mouse), &model)
        .expect("the page builds");
    reasons([&node])
}

#[test]
fn the_mouse_controls_say_why_while_the_window_manager_is_out_of_reach() {
    let unreachable = BackendFacts {
        id: "gnome_wayland".to_owned(),
        experimental: true,
        capabilities: Vec::new(),
    };
    let off = mouse_reasons(Some(unreachable));
    assert!(!off.is_empty());
    assert!(
        off.iter()
            .all(|id| id == "ui-control-unavailable-unreachable")
    );
    assert!(
        mouse_reasons(None).is_empty(),
        "a session that reports no backend is not judged"
    );
}

fn switch_tree(enabled: bool, reason: Option<TextRef>) -> Tree {
    let id = NodeId::root(Surface::Preferences).child("window");
    let root = TreeNode::new(id.clone(), NodeKind::Window).with_child(
        TreeNode::new(id.child("row"), NodeKind::Switch)
            .with_enabled(enabled)
            .with_disabled_reason(reason),
    );
    Tree::new(root).expect("the ids are unique and nested")
}

#[test]
fn the_peer_is_told_the_reason_and_then_that_there_is_none() {
    let sentence = english().text("ui-disabled-smart-window-margins");
    let mut factory = Factory::new();
    let created = Rc::clone(&factory.created);
    let updates = Rc::clone(&factory.updates);
    factory.thread_bound = Rc::default();
    let mut realizer = Realizer::new(factory);
    let mut realize = |tree: &Tree| {
        realizer
            .realize(
                tree,
                &DrawnValues::DEFAULT,
                &english(),
                Placement::Containers,
            )
            .expect("a tree realizes with container placement");
    };
    realize(&switch_tree(true, None));
    let first = updates.borrow().len();
    realize(&switch_tree(
        false,
        Some(TextRef::new(
            tessera_i18n::ids::UI_DISABLED_SMART_WINDOW_MARGINS,
        )),
    ));
    realize(&switch_tree(true, None));

    let created = created.borrow();
    let switch = created
        .iter()
        .find(|node| node.kind == NodeKind::Switch)
        .expect("the switch was created");
    assert!(switch.enabled);
    assert_eq!(switch.disabled_reason, None);
    let window = created
        .iter()
        .find(|node| node.kind == NodeKind::Window)
        .expect("the window was created");
    assert_eq!(window.disabled_reason, None);

    let updates = updates.borrow();
    let shown: Vec<(bool, Option<&str>)> = updates[first..]
        .iter()
        .map(|node| (node.enabled, node.disabled_reason.as_deref()))
        .collect();
    assert_eq!(shown, [(false, Some(sentence.as_str())), (true, None)]);
}

/// The text of the node `id` of `tree` in English; `None` when the node is not there.
fn text_of(tree: &Tree, id: &NodeId) -> Option<String> {
    Some(tree.get(id)?.text.as_ref()?.resolve(&english()))
}

/// The one node of `tree` whose id ends with `tail`.
fn ending<'a>(tree: &'a Tree, tail: &str) -> &'a TreeNode {
    tree.nodes()
        .find(|node| node.id.to_string().ends_with(tail))
        .unwrap_or_else(|| panic!("the page has {tail}"))
}

/// What a reader hears after the name of `node`.
fn heard(tree: &Tree, node: &TreeNode) -> String {
    described_text(tree, node, &english()).unwrap_or_default()
}

/// The controls of `tree` that are off with a reason say it once, and no other node says it.
fn assert_each_reason_is_heard_once(tree: &Tree) -> usize {
    let mut said = 0;
    for node in tree.nodes().filter(|node| node.kind != NodeKind::Group) {
        let Some(reason) = node.disabled_reason.as_ref().filter(|_| !node.enabled) else {
            continue;
        };
        let reason = reason.resolve(&english());
        let heard = heard(tree, node);
        assert_eq!(heard.matches(&reason).count(), 1, "{}: {heard}", node.id);
        said += 1;
    }
    said
}

fn spacing_tree(model: &PreferencesModel) -> Tree {
    let page = page_of(model, SectionId::Spacing);
    Tree::new(
        spacing::page::<Plain>(
            &content(),
            &page,
            false,
            PreviewSpacing::default(),
            &DrawnValues::DEFAULT,
        )
        .expect("the page builds"),
    )
    .expect("the page is a tree")
}

fn rules_tree(model: &PreferencesModel) -> Tree {
    let state = RulesState::new(
        model.clone(),
        Rc::new(english()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
    );
    Tree::new(rules::page(&content(), &state, model, None, None)).expect("the page is a tree")
}

fn layouts_tree(edit: impl Fn(&mut PreferencesModel)) -> Tree {
    let mut ui = UiModel::for_locale("en");
    edit(&mut ui.preferences);
    LayoutsPageState::<Plain>::new(
        content(),
        Rc::new(english()),
        Box::new(move || PreferencesDraft::from_model(ui.clone())),
    )
    .expect("the page builds")
    .tree()
    .clone()
}

const UNEVEN: Margins = Margins {
    top: 1,
    right: 2,
    bottom: 3,
    left: 4,
};

#[rstest::rstest]
#[case::smart_margins(
    "/row:spacing.smart-margins",
    "ui-disabled-smart-window-margins",
    "ui-tooltip-smart-window-margins"
)]
#[case::uneven_edges(
    "/row:tiling.padding",
    "ui-disabled-padding-uneven",
    "ui-tooltip-padding"
)]
fn the_line_of_a_row_that_is_off_is_its_reason_and_the_help_comes_back(
    #[case] row: &str,
    #[case] reason: &str,
    #[case] help: &str,
) {
    let mut model = PreferencesModel::new(&english());
    model.general.window_margins = true;
    let line = |model: &PreferencesModel| {
        let tree = spacing_tree(model);
        let note = ending(&tree, &format!("{row}/description"));
        text_of(&tree, &note.id)
    };
    assert_eq!(line(&model), Some(english().text(help)));

    model.general.window_margins = false;
    model.general.screen_padding = UNEVEN;
    assert_eq!(line(&model), Some(english().text(reason)));
    assert!(assert_each_reason_is_heard_once(&spacing_tree(&model)) >= 2);
}

#[test]
fn the_reason_comes_after_the_unit() {
    let mut model = PreferencesModel::new(&english());
    model.general.screen_padding = UNEVEN;
    let tree = spacing_tree(&model);
    let entry = ending(&tree, "/row:tiling.padding/control");
    let unit = text_of(&tree, &ending(&tree, "/row:tiling.padding/unit").id)
        .expect("the entry shows its unit");
    assert_eq!(
        heard(&tree, entry),
        format!("{unit} {}", english().text("ui-disabled-padding-uneven"))
    );
}

#[test]
fn the_small_windows_row_keeps_its_help_and_adds_the_reason_of_its_limit() {
    let mut model = PreferencesModel::new(&english());
    let row = rules::page_id(&content())
        .child("others")
        .child("card")
        .child("small-windows");
    let help = english().text("ui-tooltip-float-small-windows");
    let reason = english().text("ui-disabled-small-window-threshold");
    let (_, limit) = rules::small_windows_controls(&content());

    model.floating.float_small_windows = false;
    let off = rules_tree(&model);
    assert_eq!(text_of(&off, &row.child("description")), Some(help.clone()));
    assert_eq!(text_of(&off, &row.child("reason")), Some(reason.clone()));
    assert_eq!(heard(&off, off.get(&limit).expect("the limit")), reason);

    model.floating.float_small_windows = true;
    let on = rules_tree(&model);
    assert_eq!(text_of(&on, &row.child("description")), Some(help));
    assert_eq!(text_of(&on, &row.child("reason")), None);
    assert_eq!(heard(&on, on.get(&limit).expect("the limit")), "");
}

/// A page that shows a problem once for many rows adds no line to them: only the reader hears
/// the reason with each one.
#[test]
fn a_locked_custom_layout_says_why_to_the_reader_and_gets_no_line() {
    let rows = |gate: tessera_ui::extension::FeatureGate| {
        let tree = layouts_tree(|model| {
            model.custom_layouts = gate;
            model.layouts.custom_layouts = vec![tessera_ui::preferences::CustomLayoutRow {
                id: "mine".to_owned(),
                name: "Mine".to_owned(),
                status: tessera_ui::preferences::CustomLayoutStatus::Loads,
            }];
        });
        let row = ending(&tree, "/script:mine").clone();
        let heard = heard(&tree, &row);
        (row.children.len(), heard)
    };
    let (open, silent) = rows(tessera_ui::extension::FeatureGate::Available);
    let (locked, reason) = rows(tessera_ui::extension::FeatureGate::Locked);
    assert_eq!(open, locked);
    assert_eq!(silent, "");
    assert_eq!(reason, english().text("ui-feature-gate-requires-pro"));
}

#[rstest::rstest]
#[case::at_the_minimum(1, Some("The minimum is 1."))]
#[case::between(2, None)]
#[case::at_the_maximum(32, Some("The maximum is 32."))]
fn a_stepped_number_says_its_limit_when_it_is_there(
    #[case] count: u32,
    #[case] line: Option<&str>,
) {
    let tree = layouts_tree(|model| {
        model.selected_layout = LayoutId::Tall;
        model.main_pane_count = count;
    });
    let number = ending(&tree, "/row:session.main-pane-count");
    let shown = tree
        .nodes()
        .find(|node| node.id.to_string().ends_with("/main-pane-count-limit"))
        .and_then(|note| text_of(&tree, &note.id));
    assert_eq!(shown.as_deref(), line);
    assert_eq!(heard(&tree, number), line.unwrap_or_default());
}

#[rstest::rstest]
#[case::two_rules(2, &[(true, false), (false, true)])]
#[case::three_rules(3, &[(true, false), (false, false), (false, true)])]
fn the_first_and_the_last_rule_say_why_they_do_not_move(
    #[case] count: u32,
    #[case] ends: &[(bool, bool)],
) {
    let mut model = PreferencesModel::new(&english());
    model.workspace_assignment_rows = (0..count)
        .map(|index| WorkspaceAssignmentRow {
            enabled: true,
            id: format!("app{index}"),
            window_titles: Vec::new(),
            workspace: 0,
        })
        .collect();
    let tree = rules_tree(&model);
    let rows = &ending(&tree, "/areas/list").children;
    let said: Vec<(bool, bool)> = rows
        .iter()
        .map(|row| {
            let says = |key, line, message: &str| {
                let button = tree
                    .get(&rules::control_id(&row.id, key))
                    .expect("the row moves");
                let line = row.id.child("copy").child("words").child(line);
                let text = english().text(message);
                let heard = heard(&tree, button);
                assert_eq!(heard, if button.enabled { "" } else { text.as_str() });
                let shown = text_of(&tree, &line);
                assert_eq!(shown, (!button.enabled).then_some(text));
                shown.is_some()
            };
            (
                says("move-earlier", "first", "ui-rules-already-first"),
                says("move-later", "last", "ui-rules-already-last"),
            )
        })
        .collect();
    assert_eq!(said, ends);
    assert_each_reason_is_heard_once(&tree);
}

/// One rule has nothing to change places with: one line says so, and both buttons speak it.
#[test]
fn the_only_rule_says_once_why_it_does_not_move() {
    let mut model = PreferencesModel::new(&english());
    model.workspace_assignment_rows = vec![WorkspaceAssignmentRow {
        enabled: true,
        id: "app".to_owned(),
        window_titles: Vec::new(),
        workspace: 0,
    }];
    let tree = rules_tree(&model);
    let row = &ending(&tree, "/areas/list").children[0];
    let words = row.id.child("copy").child("words");
    let lines: Vec<_> = ["only", "first", "last"]
        .into_iter()
        .filter_map(|line| text_of(&tree, &words.child(line)))
        .collect();
    assert_eq!(lines, ["This is the only rule."]);
    for key in ["move-earlier", "move-later"] {
        let button = tree
            .get(&rules::control_id(&row.id, key))
            .expect("the row keeps its buttons");
        assert!(!button.enabled);
        assert_eq!(heard(&tree, button), lines[0]);
    }
}

/// The peer hears the reason with its own description, once, and nothing once the control is on.
#[test]
fn the_peer_hears_the_reason_only_while_the_control_is_off() {
    let factory = Factory::new();
    let updates = Rc::clone(&factory.updates);
    let mut realizer = Realizer::new(factory);
    let reason = || {
        Some(TextRef::new(
            tessera_i18n::ids::UI_DISABLED_SMART_WINDOW_MARGINS,
        ))
    };
    for (enabled, reason) in [(true, None), (false, reason()), (true, reason())] {
        realizer
            .realize(
                &switch_tree(enabled, reason),
                &DrawnValues::DEFAULT,
                &english(),
                Placement::Containers,
            )
            .expect("a tree realizes with container placement");
    }
    let sentence = english().text("ui-disabled-smart-window-margins");
    let heard: Vec<(Option<String>, bool)> = updates
        .borrow()
        .iter()
        .map(|node| (node.description.clone(), node.own_description))
        .collect();
    assert_eq!(
        heard,
        [(None, false), (Some(sentence), true), (None, false)]
    );
}

#[test]
fn a_factory_realizes_the_tray_and_the_notifier_with_peers_that_are_not_send() {
    let tray = NodeId::root(Surface::Tray).child("menu");
    let tree = Tree::new(TreeNode::new(tray, NodeKind::TrayMenu)).expect("one node");
    let mut factory = Factory::new();
    let thread_bound = Rc::clone(&factory.thread_bound);
    factory.created = Rc::default();
    let mut realizer = Realizer::new(factory);
    realizer
        .realize(
            &tree,
            &DrawnValues::DEFAULT,
            &english(),
            Placement::Containers,
        )
        .expect("a tray menu realizes");
    assert_eq!(
        Rc::strong_count(&thread_bound),
        3,
        "the realizer holds the tray peer the factory created from the node"
    );
}
