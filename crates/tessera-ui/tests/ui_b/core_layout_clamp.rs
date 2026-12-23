// SPDX-License-Identifier: GPL-3.0-or-later
//! A titled row never lays the column of its description over its trailing parts, every
//! question, sheet and dialog the core builds tells a library how it acts as a window, and the
//! core gives the origin of an anchored overlay: centred on its owner and kept inside the work
//! area, or centred across and a drawn gap above the bottom edge of its owner.

use std::rc::Rc;

use tessera_core::geometry::{Point, Rect as ScreenRect};
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::integration::{
    IntegrationAction, IntegrationKind, IntegrationState, IntegrationStatus,
};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::dialogs::{
    DialogRequest, DialogsState, add_to_cycle, consent, reset_layouts, window_id,
};
use tessera_ui::preferences::pages::rule_editor::{self, EditorView};
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::preferences::rule_form::RuleForm;
use tessera_ui::preferences::{OpenWindows, PreferencesModel, RulesState};
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Anchor, Direction, EdgeGap, Frame, LayoutSpec, Rect, Size, SizeRule, Viewport, anchored_origin,
    solve,
};
use tessera_ui::toolkit::names::{Measure, Spacing, Text};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::toolkit::reference::reference_trees;
use tessera_ui::view_model::{PreferencesDraft, UiModel};
use tessera_ui_test_support::test_support::FlatTable;

/// Row and related spacing 8, a body line 19, the least width of a title 40 and a pop-up 400 wide; the rest is zero.
fn table() -> FlatTable {
    FlatTable::new(0, 32, 0, 0)
        .with_spacing(Spacing::Row, 8)
        .with_spacing(Spacing::Related, 8)
        .with_text(Text::Body, 19)
        .with_metric(Measure::MinTextWidth, 40)
        .with_metric(Measure::PopupMaxWidth, 400)
}

const ROW_WIDTH: u32 = 300;

fn rect<'a>(frames: &'a [Frame], id: &NodeId) -> &'a Rect {
    &frames
        .iter()
        .find(|frame| &frame.id == id)
        .unwrap_or_else(|| panic!("no frame for {id}"))
        .rect
}

fn overlap(a: &Rect, b: &Rect) -> bool {
    a.x < b.x + b.width && b.x < a.x + a.width
}

/// A row with a title, an 80 wide description and `parts` after it, in a 300 wide window.
fn solved(row: LayoutSpec, parts: Vec<TreeNode>) -> (Vec<Frame>, NodeId) {
    let window = NodeId::root(Surface::Preferences).child("window");
    let id = window.child("row");
    let mut children = vec![TreeNode::new(id.child("description"), NodeKind::Note)];
    children.extend(parts);
    let titled = TreeNode::new(id.clone(), NodeKind::ListRow)
        .with_layout(row)
        .with_text(tessera_ui_test_support::adapters::unchecked_text(
            "ui-test-row-title",
        ))
        .with_children(children);
    let tree =
        Tree::new(TreeNode::new(window, NodeKind::Window).with_child(titled)).expect("ids nest");
    let frames = solve(
        &tree,
        &table(),
        Viewport {
            size: Size {
                width: ROW_WIDTH,
                height: 300,
            },
            compact: false,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |node, limit| Size {
            width: if node.kind == NodeKind::Note { 80 } else { 60 }.min(limit),
            height: 20,
        },
    );
    (frames, id)
}

fn button(id: NodeId, size: SizeRule) -> TreeNode {
    TreeNode::new(id, NodeKind::Button).with_layout(LayoutSpec {
        size,
        ..LayoutSpec::of(NodeKind::Button)
    })
}

fn assert_clear(frames: &[Frame], row: &NodeId, parts: &[&'static str]) {
    let description = rect(frames, &row.child("description"));
    for part in parts {
        let part = rect(frames, &row.child(part));
        assert!(!overlap(description, part), "{description:?} over {part:?}");
    }
}

#[test]
fn a_wrapped_row_whose_parts_fit_beside_its_title_trails_them_like_any_row() {
    let row = NodeId::root(Surface::Preferences)
        .child("window")
        .child("row");
    let (frames, row) = solved(
        LayoutSpec {
            wrap: true,
            ..LayoutSpec::of(NodeKind::ListRow)
        },
        ["first", "second"]
            .map(|name| button(row.child(name), SizeRule::Intrinsic))
            .to_vec(),
    );
    assert_clear(&frames, &row, &["first", "second"]);
    let (description, first, second) = (
        rect(&frames, &row.child("description")),
        rect(&frames, &row.child("first")),
        rect(&frames, &row.child("second")),
    );
    assert_eq!(
        second.x + second.width,
        ROW_WIDTH - DrawnValues::list_row().padding.inline,
        "the parts end the row inside its side pad"
    );
    assert_eq!(
        description.x + description.width + 8,
        first.x,
        "the description keeps the room they leave"
    );
    let row_rect = rect(&frames, &row);
    assert_eq!(
        first.y + first.height / 2,
        row_rect.y + row_rect.height / 2,
        "the parts are centred on the row"
    );
}

#[test]
fn the_description_of_a_row_stops_before_a_part_wider_than_the_room() {
    let row = NodeId::root(Surface::Preferences)
        .child("window")
        .child("row");
    let (frames, row) = solved(
        LayoutSpec::of(NodeKind::ListRow),
        vec![button(
            row.child("wide"),
            SizeRule::Metric(Measure::PopupMaxWidth),
        )],
    );
    assert_clear(&frames, &row, &["wide"]);
}

#[test]
fn the_description_keeps_the_room_the_parts_leave() {
    let row = NodeId::root(Surface::Preferences)
        .child("window")
        .child("row");
    let (frames, row) = solved(
        LayoutSpec::of(NodeKind::ListRow),
        vec![button(row.child("only"), SizeRule::Intrinsic)],
    );
    let (description, only) = (
        rect(&frames, &row.child("description")),
        rect(&frames, &row.child("only")),
    );
    assert_eq!(description.x + description.width + 8, only.x);
    assert_eq!(
        only.x + only.width,
        ROW_WIDTH - DrawnValues::list_row().padding.inline
    );
}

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

fn dialog_trees(localizer: &Rc<Localizer>) -> Vec<Tree> {
    let window = window_id();
    let status = |state| IntegrationStatus {
        kind: IntegrationKind::new(
            tessera_i18n::ids::UI_INTEGRATION_GNOME_TITLE,
            tessera_i18n::ids::UI_INTEGRATION_GNOME_DESCRIPTION,
            tessera_i18n::ids::UI_SECTION_INTEGRATION,
        ),
        state,
        location: "/tmp/tessera".to_owned(),
    };
    let mut trees: Vec<Tree> = [
        reset_layouts(&window),
        consent(
            &window,
            IntegrationAction::Install,
            &status(IntegrationState::Absent),
        ),
        consent(
            &window,
            IntegrationAction::Remove,
            &status(IntegrationState::Connected),
        ),
        add_to_cycle(&window, &[LayoutId::Grid], &DrawnValues::DEFAULT),
    ]
    .into_iter()
    .map(|node| Tree::new(node).expect("a tree"))
    .collect();
    for request in [
        DialogRequest::ResetLayouts,
        DialogRequest::AddToCycle {
            custom: false,
            outside: vec![LayoutId::Grid, LayoutId::Bsp],
            drawn: Box::new(DrawnValues::DEFAULT),
        },
    ] {
        let mut state = DialogsState::new();
        state.open(request).expect("nothing is open");
        trees.push(state.tree().expect("open").clone());
    }
    let state = RulesState::new(
        PreferencesModel::new(localizer),
        Rc::clone(localizer),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
    );
    let editor = rule_editor::dialog(
        &window,
        &RuleForm::default(),
        &state,
        &EditorView::default(),
    );
    trees.push(
        Tree::new(TreeNode::new(window, NodeKind::Window).with_child(editor)).expect("a tree"),
    );
    trees
}

/// A library that got no behaviour would open a plain window: no node of these kinds, on any
/// page or surface, reaches it without one.
#[test]
fn every_question_sheet_and_dialog_reaches_a_library_with_a_behavior() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut trees = reference_trees();
    trees.extend(
        SectionId::all()
            .iter()
            .map(|&section| page(section, &localizer)),
    );
    trees.extend(dialog_trees(&localizer));

    let mut seen = Vec::new();
    for tree in &trees {
        for node in tree.nodes().filter(|node| {
            matches!(
                node.kind,
                NodeKind::Question | NodeKind::Sheet | NodeKind::Dialog
            )
        }) {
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
            assert!(resolved.dialog.is_some(), "{} has no behavior", node.id);
            seen.push(node.kind);
        }
    }
    for kind in [NodeKind::Question, NodeKind::Sheet, NodeKind::Dialog] {
        assert!(seen.contains(&kind), "{kind:?} was not checked");
    }
}

fn screen(x: i32, y: i32, width: u32, height: u32) -> ScreenRect {
    ScreenRect::new(x, y, width, height).expect("not empty")
}

const WORK: (i32, i32, u32, u32) = (0, 0, 1000, 800);

fn centred(owner: ScreenRect, size: Size) -> Point {
    let (x, y, width, height) = WORK;
    anchored_origin(
        Anchor::Center,
        owner,
        Some(screen(x, y, width, height)),
        size,
        &DrawnValues::DEFAULT,
    )
}

const DIALOG: Size = Size {
    width: 300,
    height: 200,
};

#[test]
fn a_centred_overlay_is_centred_on_its_owner_without_a_work_area() {
    let origin = anchored_origin(
        Anchor::Center,
        screen(-200, 100, 400, 300),
        None,
        DIALOG,
        &DrawnValues::DEFAULT,
    );
    assert_eq!(origin, Point::new(-150, 150));
}

#[test]
fn a_centred_overlay_inside_the_work_area_stays_where_it_is_centred() {
    assert_eq!(
        centred(screen(100, 100, 400, 300), DIALOG),
        Point::new(150, 150)
    );
}

#[test]
fn a_centred_overlay_is_kept_inside_each_edge_of_the_work_area() {
    // Left, right, top and bottom: the owner hangs over that edge, the overlay does not.
    assert_eq!(centred(screen(-200, 100, 400, 300), DIALOG).x, 0);
    assert_eq!(centred(screen(800, 100, 400, 300), DIALOG).x, 700);
    assert_eq!(centred(screen(100, -300, 400, 300), DIALOG).y, 0);
    assert_eq!(centred(screen(100, 700, 400, 300), DIALOG).y, 600);
}

#[test]
fn a_centred_overlay_bigger_than_the_work_area_sits_at_its_top_left() {
    let size = Size {
        width: 1200,
        height: 900,
    };
    assert_eq!(centred(screen(300, 200, 400, 300), size), Point::new(0, 0));
    let (_, _, width, height) = WORK;
    let work = screen(40, 30, width, height);
    let origin = anchored_origin(
        Anchor::Center,
        screen(300, 200, 400, 300),
        Some(work),
        size,
        &DrawnValues::DEFAULT,
    );
    assert_eq!(origin, Point::new(40, 30));
}

#[test]
fn a_bottom_centred_overlay_is_centred_across_and_a_gap_above_the_bottom_edge() {
    let drawn = DrawnValues::DEFAULT;
    let toast = Size {
        width: 80,
        height: 30,
    };
    let owner = screen(100, 100, 400, 300);
    let origin = anchored_origin(
        Anchor::BottomCenter(EdgeGap::Toast),
        owner,
        None,
        toast,
        &drawn,
    );
    assert_eq!(origin.x, 100 + (400 - 80) / 2);
    assert_eq!(origin.y, 100 + 300 - 30 - 18);
    assert_eq!(EdgeGap::Toast.distance(&drawn), 18);
}
