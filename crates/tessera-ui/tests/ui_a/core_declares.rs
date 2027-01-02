// SPDX-License-Identifier: GPL-3.0-or-later
//! What the core declares so no library decides it: how a group is framed and
//! how a dialog acts as a window. The group rule is the one GTK applied (`GtkFactory::group`),
//! ported here as the oracle; the dialog rule is what GTK and Adwaita hard-coded.

use std::rc::Rc;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::integration::{
    IntegrationAction, IntegrationKind, IntegrationState, IntegrationStatus,
};
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::dialogs::{
    DialogHeight, DialogRequest, DialogResult, DialogsState, add_to_cycle, behavior, consent,
    default_button, reset_layouts, window_id,
};
use tessera_ui::preferences::pages::rule_editor::{self, EditorView};
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::preferences::rule_form::RuleForm;
use tessera_ui::preferences::{OpenWindows, PreferencesModel, RulesState};
use tessera_ui::toolkit::component::{GroupFrame, Look, NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{LayoutSpec, Rect, SizeRule};
use tessera_ui::toolkit::names::Measure;
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::toolkit::reference::reference_trees;
use tessera_ui::view_model::{PreferencesDraft, UiModel};

struct Page;

impl Profile for Page {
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

fn page(section: SectionId, localizer: &Rc<Localizer>) -> Tree {
    let mut ui = UiModel::for_locale("en");
    ui.preferences = PreferencesModel::new(localizer);
    let snapshot = PreferencesDraft::from_model(ui);
    SettingsState::<Page>::new(
        NodeId::root(Surface::Preferences)
            .child("window")
            .child("content"),
        section,
        Rc::clone(localizer),
        Box::new(move || snapshot.clone()),
    )
    .expect("the page builds")
    .tree()
    .clone()
}

/// The rule of `GtkFactory::group`, as it stood before the core declared it: a group is a bare
/// box when it wraps, shows no title, sits on the HUD, has no parent or sits under a list.
fn gtk_bare(node: &TreeNode, parent: Option<NodeKind>, localizer: &Localizer) -> bool {
    let titled = node
        .text
        .as_ref()
        .map(|text| text.resolve(localizer))
        .is_some_and(|text| !text.is_empty());
    node.layout.wrap
        || node.look == Look::Headed
        || !titled
        || node.id.surface() == Surface::Hud
        || parent.is_none_or(|kind| kind == NodeKind::List)
}

/// Every group of `tree` with the kind of the node above it.
fn groups(tree: &Tree) -> Vec<(&TreeNode, Option<NodeKind>)> {
    fn walk<'a>(
        node: &'a TreeNode,
        parent: Option<NodeKind>,
        found: &mut Vec<(&'a TreeNode, Option<NodeKind>)>,
    ) {
        if node.kind == NodeKind::Group {
            found.push((node, parent));
        }
        for child in &node.children {
            walk(child, Some(node.kind), found);
        }
    }
    let mut found = Vec::new();
    walk(tree.root(), None, &mut found);
    found
}

/// A group is framed exactly when GTK built it as a framed list.
#[test]
fn a_group_is_framed_as_gtk_framed_it() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut trees = reference_trees();
    trees.extend(
        SectionId::all()
            .iter()
            .map(|&section| page(section, &localizer)),
    );

    let (mut framed, mut bare) = (0, 0);
    for tree in &trees {
        for (group, parent) in groups(tree) {
            let expected = if gtk_bare(group, parent, &localizer) {
                bare += 1;
                GroupFrame::Bare
            } else {
                framed += 1;
                GroupFrame::Framed
            };
            assert_eq!(group.frame, expected, "{}", group.id);
        }
    }
    assert!(framed > 0 && bare > 0, "{framed} framed, {bare} bare");
}

/// The four reasons for a bare group, one tree each, and the one framed group.
#[test]
fn a_group_is_bare_for_each_reason_gtk_gave() {
    let window = NodeId::root(Surface::Preferences).child("window");
    let (page, list) = (window.child("page"), window.child("list"));
    let group = |parent: &NodeId, name: &'static str, title: Option<&str>, wrap: bool| {
        let node = TreeNode::new(parent.child(name), NodeKind::Group).with_layout(LayoutSpec {
            wrap,
            ..LayoutSpec::of(NodeKind::Group)
        });
        title.map_or(node.clone(), |title| {
            node.with_text(TextRef::verbatim(title))
        })
    };
    let tree = Tree::new(
        TreeNode::new(window.clone(), NodeKind::Window)
            .with_child(TreeNode::new(page.clone(), NodeKind::Page).with_children([
                group(&page, "framed", Some("Title"), false),
                group(&page, "untitled", None, false),
                group(&page, "blank", Some(""), false),
                group(&page, "flow", Some("Title"), true),
            ]))
            .with_child(
                TreeNode::new(list.clone(), NodeKind::List).with_child(group(
                    &list,
                    "in-list",
                    Some("Title"),
                    false,
                )),
            ),
    )
    .expect("a tree");
    let frame =
        |parent: &NodeId, name: &'static str| tree.get(&parent.child(name)).map(|node| node.frame);
    assert_eq!(frame(&page, "framed"), Some(GroupFrame::Framed));
    for (parent, name) in [
        (&page, "untitled"),
        (&page, "blank"),
        (&page, "flow"),
        (&list, "in-list"),
    ] {
        assert_eq!(frame(parent, name), Some(GroupFrame::Bare), "{name}");
    }

    // The HUD surface and a group with no parent are bare whatever the title.
    let hud = NodeId::root(Surface::Hud);
    let tree = Tree::new(TreeNode::new(hud.clone(), NodeKind::Window).with_child(
        TreeNode::new(hud.child("group"), NodeKind::Group).with_text(TextRef::verbatim("T")),
    ))
    .expect("a tree");
    assert_eq!(groups(&tree)[0].0.frame, GroupFrame::Bare);
    let alone = Tree::new(
        TreeNode::new(window.child("alone"), NodeKind::Group).with_text(TextRef::verbatim("T")),
    )
    .expect("a tree");
    assert_eq!(alone.root().frame, GroupFrame::Bare);
}

fn rule_editor_tree() -> Tree {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let model = PreferencesModel::new(&localizer);
    let state = RulesState::new(
        model,
        localizer,
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
    );
    let window = window_id();
    let dialog = rule_editor::dialog(
        &window,
        &RuleForm::default(),
        &state,
        &EditorView::default(),
    );
    Tree::new(TreeNode::new(window, NodeKind::Window).with_child(dialog)).expect("a tree")
}

fn surfaces() -> Vec<Tree> {
    let window = window_id();
    let status = IntegrationStatus {
        kind: IntegrationKind::new(
            tessera_i18n::ids::UI_INTEGRATION_GNOME_TITLE,
            tessera_i18n::ids::UI_INTEGRATION_GNOME_DESCRIPTION,
            tessera_i18n::ids::UI_SECTION_INTEGRATION,
        ),
        state: IntegrationState::Absent,
        location: "/tmp/tessera".to_owned(),
    };
    [
        reset_layouts(&window),
        consent(&window, IntegrationAction::Install, &status),
        add_to_cycle(&window, &[LayoutId::Grid], &DrawnValues::DEFAULT),
    ]
    .into_iter()
    .map(|node| Tree::new(node).expect("a tree"))
    .chain([rule_editor_tree()])
    .collect()
}

/// Every question, sheet and dialog the core builds declares how it acts as a window.
#[test]
fn every_dialog_declares_modal_escape_resizable_and_height() {
    let trees = surfaces();
    let mut seen = Vec::new();
    for tree in &trees {
        for node in tree.nodes().filter(|node| {
            matches!(
                node.kind,
                NodeKind::Question | NodeKind::Sheet | NodeKind::Dialog
            )
        }) {
            let declared = behavior(node).unwrap_or_else(|| panic!("{} declares nothing", node.id));
            assert!(declared.modal, "{}", node.id);
            assert!(
                declared.attached_to_owner,
                "{} attaches to its owner",
                node.id
            );
            assert!(!declared.resizable, "{}", node.id);
            let escape = declared
                .escape
                .unwrap_or_else(|| panic!("{} has no Escape", node.id));
            assert!(
                tree.get(&escape)
                    .is_some_and(|button| button.kind == NodeKind::Button),
                "{} sends Escape to a button of the surface",
                node.id
            );
            // A question and a sheet answer Escape as they answer Enter.
            if node.kind != NodeKind::Dialog {
                assert_eq!(Some(escape), default_button(node), "{}", node.id);
            }
            assert_eq!(
                declared.height,
                node.layout
                    .min_height
                    .map_or(DialogHeight::Content, DialogHeight::Least)
            );
            seen.push(node.kind);
        }
    }
    for kind in [NodeKind::Question, NodeKind::Sheet, NodeKind::Dialog] {
        assert!(seen.contains(&kind), "{kind:?} was not checked");
    }
}

/// The editor declares a least height; the gallery is as tall as its content (it scrolls past
/// the screen).
#[test]
fn the_height_rule_is_the_declared_least_height_or_the_content() {
    let editor = rule_editor_tree();
    let dialog = editor
        .nodes()
        .find(|node| node.kind == NodeKind::Dialog)
        .expect("the editor");
    assert_eq!(
        behavior(dialog).map(|declared| declared.height),
        Some(DialogHeight::Least(Measure::FormDialogMinHeight))
    );
    assert!(matches!(dialog.layout.size, SizeRule::Metric(_)));

    let sheet = add_to_cycle(&window_id(), &[LayoutId::Grid], &DrawnValues::DEFAULT);
    assert_eq!(
        behavior(&sheet).map(|declared| declared.height),
        Some(DialogHeight::Content)
    );
    assert!(sheet.layout.scrolls);

    let button = TreeNode::new(window_id().child("button"), NodeKind::Button);
    assert_eq!(behavior(&button), None);
}

/// The event Escape sends is one the state answers by closing the surface.
#[test]
fn the_declared_escape_closes_the_surface() {
    for request in [
        DialogRequest::ResetLayouts,
        DialogRequest::AddToCycle {
            custom: false,
            outside: vec![LayoutId::Grid],
            drawn: Box::new(DrawnValues::DEFAULT),
        },
    ] {
        let mut state = DialogsState::new();
        state.open(request).expect("nothing is open");
        let node = state.tree().expect("open").root().clone();
        let escape = behavior(&node)
            .and_then(|declared| declared.escape)
            .expect("an Escape");
        let result = state.on_event(&escape, Edit::Press);
        assert!(matches!(result, DialogResult::Closed), "{}", node.id);
        assert!(!state.is_open());
    }
}

/// The node a library is handed carries what the tree declared: the frame of a group and the
/// behaviour of a dialog.
#[test]
fn the_resolved_node_carries_the_declaration_of_the_tree_node() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut trees = reference_trees();
    trees.extend(
        SectionId::all()
            .iter()
            .map(|&section| page(section, &localizer)),
    );
    trees.extend(surfaces());

    let (mut framed, mut dialogs) = (0, 0);
    for tree in &trees {
        for node in tree.nodes() {
            let resolved = ResolvedNode::of(
                node,
                None,
                0,
                Position::Frame(Rect {
                    x: 0,
                    y: 0,
                    width: 100,
                    height: 20,
                }),
                &localizer,
                Rc::new(DrawnValues::DEFAULT),
            );
            assert_eq!(resolved.frame, node.frame, "{}", node.id);
            assert_eq!(resolved.dialog, behavior(node), "{}", node.id);
            framed += usize::from(resolved.frame == GroupFrame::Framed);
            dialogs += usize::from(resolved.dialog.is_some());
        }
    }
    assert!(
        framed > 0 && dialogs > 0,
        "{framed} framed, {dialogs} dialogs"
    );
}

#[test]
fn secondary_surfaces_use_the_page_background() {
    use tessera_ui::preferences::pages::dialogs::DialogBackground;
    let surface = reset_layouts(&window_id());
    assert_eq!(
        behavior(&surface).unwrap().background(),
        DialogBackground::Page
    );
}

#[test]
fn rule_editor_declares_the_application_field_as_initial_focus() {
    use tessera_ui::preferences::pages::dialogs::initial_focus;
    let editor = rule_editor::dialog_id(&window_id());
    assert_eq!(
        initial_focus(&editor),
        Some(editor.child("when").child("app").child("entry"))
    );
    assert_eq!(initial_focus(&reset_layouts(&window_id()).id), None);
}

#[test]
fn rule_editor_declares_its_foot_anchored_to_the_sheet() {
    use tessera_ui::preferences::pages::dialogs::anchored_footer;
    let editor = rule_editor::dialog_id(&window_id());
    assert_eq!(anchored_footer(&editor), Some(editor.child("footer")));
    assert_eq!(anchored_footer(&reset_layouts(&window_id()).id), None);
}

/// No page skips a heading level: a window title is level one, and each heading is at most one
/// deeper than the one before it.
#[test]
fn no_page_skips_a_heading_level() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    for section in SectionId::all().iter().copied() {
        let tree = page(section, &localizer);
        let mut previous = 1;
        for node in tree.nodes() {
            let Some(level) = node.heading else { continue };
            let level = level as u8 + 1;
            assert!(
                level <= previous + 1,
                "{section:?}: heading {:?} (level {level}) follows level {previous}",
                node.id.to_string()
            );
            previous = level;
        }
    }
}
