// SPDX-License-Identifier: GPL-3.0-or-later
//! What the core hints on a node so no library decides it: the page step and the
//! widths of a slider, the gaps, the widths and the insets of the rows, the fill of a chip that is
//! on, the alignment of a capped picture and the space of a board of cards.

use std::rc::Rc;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::settings_state::SettingsState;
use tessera_ui::preferences::pages::{notices, previews};
use tessera_ui::toolkit::component::{Level, NodeKind, NodeState, NumberState, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Align, Axis, Direction, LayoutSpec, Size, SizeRule, Viewport, board_space, solve,
};
use tessera_ui::toolkit::names::{Color, Measure, Spacing, Tint};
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

/// Every single choice a pop-up: the pop-up with help lines is built.
struct Popups;

impl Profile for Popups {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = 0;

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

fn page<P: Profile>(section: SectionId) -> Option<Tree> {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut ui = UiModel::for_locale("en");
    ui.preferences = PreferencesModel::new(&localizer);
    let snapshot = PreferencesDraft::from_model(ui);
    SettingsState::<P>::new(
        NodeId::root(Surface::Preferences)
            .child("window")
            .child("content"),
        section,
        localizer,
        Box::new(move || snapshot.clone()),
    )
    .ok()
    .map(|state| state.tree().clone())
}

#[test]
fn a_row_says_its_title_once_the_group_of_its_control_never_repeats_it() {
    let localizer = Localizer::with_locale("en");
    let shown = |node: &TreeNode| node.text.as_ref().map(|text| text.resolve(&localizer));
    let trees = SectionId::all()
        .iter()
        .copied()
        .flat_map(|section| [page::<Page>(section), page::<Popups>(section)])
        .flatten()
        .chain(reference_trees());
    let mut groups = 0;
    for tree in trees {
        for row in tree.nodes().filter(|node| node.kind == NodeKind::ListRow) {
            for group in row.children.iter().filter(|c| c.kind == NodeKind::Group) {
                groups += 1;
                let heading = shown(group);
                assert!(
                    heading.is_none() || heading != shown(row),
                    "{} repeats the title of its row",
                    group.id
                );
            }
        }
    }
    assert!(groups > 0, "a row holds a group");
}

#[test]
fn the_number_node_of_a_slider_setting_carries_the_page_step_of_the_core() {
    let mut numbers = 0;
    for section in SectionId::all().iter().copied() {
        let Some(tree) = page::<Page>(section) else {
            continue;
        };
        for node in tree.nodes() {
            if let NodeState::Number(number) = &node.state {
                assert_eq!(number.page_steps(), NumberState::PAGE_STEPS, "{}", node.id);
                numbers += 1;
            }
        }
    }
    assert!(numbers > 0, "a page has a slider");
}

/// Every node of `kind` the pages, the notices and the reference trees build.
fn built(kind: NodeKind) -> Vec<TreeNode> {
    let parent = NodeId::root(Surface::Preferences).child("window");
    let notices = [
        notices::toast(
            &parent,
            "t",
            Level::Info,
            tessera_ui_test_support::adapters::unchecked_text("t"),
            None,
        ),
        notices::banner(
            &parent,
            "b",
            Level::Info,
            [tessera_ui_test_support::adapters::unchecked_text("b")],
            None,
        ),
    ];
    let trees = SectionId::all()
        .iter()
        .copied()
        .filter_map(page::<Page>)
        .chain(reference_trees());
    let mut found: Vec<TreeNode> =
        trees
            .flat_map(|tree| tree.nodes().cloned().collect::<Vec<_>>())
            .chain(notices.iter().flat_map(|node| {
                std::iter::once(node.clone()).chain(node.children.iter().cloned())
            }))
            .filter(|node| node.kind == kind)
            .collect();
    assert!(!found.is_empty(), "something builds a {kind:?}");
    found.sort_by_key(|node| node.id.to_string());
    found
}

#[test]
fn a_control_that_has_a_caption_declares_the_gap_between_them() {
    for kind in [
        NodeKind::Switch,
        NodeKind::Number,
        NodeKind::Chip,
        NodeKind::ShortcutRecorder,
    ] {
        for node in built(kind) {
            assert_eq!(node.layout.gap, Some(Spacing::Related), "{}", node.id);
        }
    }
}

#[test]
fn a_node_that_draws_text_among_controls_declares_the_least_width_of_the_text() {
    for kind in [
        NodeKind::ListRow,
        NodeKind::Group,
        NodeKind::Note,
        NodeKind::Banner,
        NodeKind::Toast,
    ] {
        for node in built(kind) {
            assert_eq!(
                node.layout.min_width,
                Some(Measure::MinTextWidth),
                "{}",
                node.id
            );
        }
    }
}

#[test]
fn a_group_declares_how_far_its_title_stands_in() {
    for node in built(NodeKind::Group) {
        assert_eq!(
            node.layout.title_inset,
            Some(Spacing::HeadingIndent),
            "{}",
            node.id
        );
    }
}

#[test]
fn a_radio_declares_how_far_the_line_under_its_title_stands_in() {
    for node in built(NodeKind::Radio) {
        assert_eq!(
            node.layout.note_inset,
            Some(Measure::RadioTitleInset),
            "{}",
            node.id
        );
    }
}

#[test]
fn the_window_declares_its_sidebar_width_and_the_gap_under_its_header() {
    for node in built(NodeKind::Window) {
        assert_eq!(
            node.layout.sidebar_width,
            Some(Measure::SidebarWidth),
            "{}",
            node.id
        );
        assert_eq!(
            node.layout.header_gap,
            Some(Measure::HeaderGap),
            "{}",
            node.id
        );
    }
}

#[test]
fn a_chip_declares_the_accent_at_a_quarter_as_its_fill_while_it_is_on() {
    let accent = Tint {
        color: Color::Accent,
        percent: 25,
    };
    for node in built(NodeKind::Chip) {
        assert_eq!(node.layout.selected_fill, Some(accent), "{}", node.id);
    }
    for node in built(NodeKind::Switch) {
        assert_eq!(node.layout.selected_fill, None, "{}", node.id);
    }
}

#[test]
fn the_number_node_of_a_slider_setting_declares_its_widths_and_priorities() {
    let mut numbers = 0;
    for node in built(NodeKind::Number) {
        let NodeState::Number(number) = &node.state else {
            continue;
        };
        assert_eq!(
            number.knob_width(false),
            Measure::SliderWidth,
            "{}",
            node.id
        );
        assert_eq!(number.knob_width(true), Measure::SliderNarrowWidth);
        assert_eq!(number.value_width(), SizeRule::AtLeast(Measure::ValueWidth));
        numbers += 1;
    }
    assert!(numbers > 0, "a page has a slider");
}

#[test]
fn a_capped_picture_declares_where_it_sits_in_its_area() {
    let parent = NodeId::root(Surface::Preferences).child("window");
    let drawn = DrawnValues::DEFAULT;
    let localizer = Rc::new(Localizer::with_locale("en"));
    let spacing = previews::spacing_preview(
        &parent,
        previews::spacing_of(&PreferencesModel::new(&localizer)),
        &drawn,
    );
    let single = previews::layout_preview(&parent, "tall", LayoutId::Tall, &drawn);
    // A capped picture narrower than its area sits in the middle of the wide form,
    // whether it shows the spacing or one layout alone (a portrait card picture is a
    // capped layout picture), and stretches in the compact one.
    for node in [&spacing, &single] {
        let frame = node.preview.expect("a preview carries its frame");
        assert!(frame.cap_width.is_some(), "{}", node.id);
        assert_eq!(frame.cap_align_in(false), Align::Center, "{}", node.id);
        assert_eq!(frame.cap_align_in(true), Align::Stretch, "{}", node.id);
    }
}

use tessera_ui_test_support::test_support::TestTable as Table;

#[test]
fn a_board_of_cards_declares_the_space_the_resolver_leaves_between_its_frames() {
    let id = NodeId::root(Surface::Preferences).child("window");
    let page_id = id.child("page");
    let board_id = page_id.child("board");
    let card = |key: &str| {
        let id = board_id.keyed("card", key);
        TreeNode::new(id.clone(), NodeKind::Card)
            .with_child(TreeNode::new(id.child("text"), NodeKind::Note))
    };
    let board = TreeNode::new(board_id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            gap: Some(Spacing::Related),
            wrap: true,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children([card("a"), card("b")]);
    let tree = Tree::new(
        TreeNode::new(id, NodeKind::Window)
            .with_child(TreeNode::new(page_id, NodeKind::Page).with_child(board)),
    )
    .expect("the ids are unique and nested");
    let board = tree
        .nodes()
        .find(|node| node.layout.wrap)
        .expect("the tree has a board");
    let drawn = DrawnValues::DEFAULT;
    let space = board_space(board, &Table, &drawn);
    assert!(space.inset > 0, "the drawn card has a margin");

    let frames = solve(
        &tree,
        &Table,
        Viewport {
            size: Size {
                width: 3000,
                height: 6000,
            },
            compact: false,
        },
        Direction::Ltr,
        &drawn,
        |_, limit| Size {
            width: 100.min(limit),
            height: 20,
        },
    );
    let rect = |id: &NodeId| {
        frames
            .iter()
            .find(|frame| &frame.id == id)
            .expect("a laid out node has a frame")
            .rect
    };
    let (first, second) = (rect(&board.children[0].id), rect(&board.children[1].id));
    assert_eq!(first.y, second.y, "the two cards share a line");
    assert_eq!(space.between, second.x - (first.x + first.width));
}
