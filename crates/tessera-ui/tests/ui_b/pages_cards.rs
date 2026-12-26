// SPDX-License-Identifier: GPL-3.0-or-later
//! The card of the Preferences window, declared once: the structure every page's card has
//! (title, lines, then what the page puts in it) and the semantic spacing it asks for.

use std::fmt::Write as _;

use tessera_i18n::Localizer;
use tessera_ui::preferences::pages::areas;
use tessera_ui::preferences::pages::cards::{card, card_id};
use tessera_ui::preferences::{AreasState, OpenWindowRow, PreferencesModel, WindowPlacement};
use tessera_ui::toolkit::component::{NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Direction, Frame, LayoutSpec, Rect, Size, SizeRule, Viewport, solve,
};
use tessera_ui::toolkit::names::{Measure, Spacing};

const RELATED: u32 = tessera_ui::toolkit::design_values::DesignValues::spacing(
    tessera_ui::toolkit::names::Spacing::Related,
);
const LINE_HEIGHT: u32 =
    tessera_ui::toolkit::design_values::DesignValues::text(tessera_ui::toolkit::names::Text::Body);

use tessera_ui_test_support::test_support::TestTable as Table;

fn window() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

fn content() -> NodeId {
    window().child("content")
}

fn text(id: tessera_i18n::Message) -> TextRef {
    TextRef::new(id)
}

fn sample(parent: &NodeId) -> TreeNode {
    card(
        parent,
        "session",
        text(tessera_i18n::ids::UI_AREAS_CARD_LABEL),
        text(tessera_i18n::ids::UI_AREAS_GROUP),
        [
            text(tessera_i18n::ids::UI_AREAS_COUNT),
            text(tessera_i18n::ids::UI_AREAS_CARD_FLOATING),
        ],
        [
            TreeNode::new(card_id(parent, "session").child("here"), NodeKind::Info)
                .with_text(text(tessera_i18n::ids::UI_AREAS_HERE)),
        ],
    )
}

fn outline(node: &TreeNode, depth: usize, out: &mut String) {
    let text = node.text.as_ref().map_or("", |text| text.id.as_str());
    writeln!(
        out,
        "{}{} {:?} {:?} {text}",
        "  ".repeat(depth),
        node.id,
        node.kind,
        node.role,
    )
    .unwrap();
    for child in &node.children {
        outline(child, depth + 1, out);
    }
}

fn tree_of(in_page: TreeNode) -> Tree {
    let page = TreeNode::new(content(), NodeKind::Page).with_child(in_page);
    let root = TreeNode::new(window(), NodeKind::Window).with_child(page);
    Tree::new(root).expect("the ids are unique and nested")
}

fn frames_of(tree: &Tree) -> Vec<Frame> {
    let viewport = Viewport {
        size: Size {
            width: 700,
            height: 500,
        },
        compact: false,
    };
    solve(
        tree,
        &Table,
        viewport,
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, limit| Size {
            width: 160.min(limit),
            height: LINE_HEIGHT,
        },
    )
}

fn rect_of(frames: &[Frame], id: &NodeId) -> Rect {
    frames
        .iter()
        .find(|frame| &frame.id == id)
        .unwrap_or_else(|| panic!("{id} has a frame"))
        .rect
}

fn window_row(app: &str, window: u64, area: u32) -> OpenWindowRow {
    OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        app: app.to_owned(),
        instance: String::new(),
        title: None,
        placement: Some(WindowPlacement {
            output: None,
            state: tessera_ui::preferences::PlacementState::Tiled,
            ..WindowPlacement::new(tessera_core::layout::WindowId::new(window), area)
        }),
        workspace: Some(area),
    }
}

#[test]
fn a_card_is_a_titled_box_with_one_note_per_line_and_then_what_its_page_puts_in_it() {
    let card = sample(&content());

    let mut golden = String::new();
    outline(&card, 0, &mut golden);
    insta::assert_snapshot!("card", golden);
}

#[test]
fn a_card_asks_for_the_related_name_between_its_parts_and_around_them() {
    let card = sample(&content());
    let ids: Vec<NodeId> = card.children.iter().map(|child| child.id.clone()).collect();
    let tree = tree_of(card.clone());

    let frames = frames_of(&tree);

    let outer = rect_of(&frames, &card.id);
    let parts: Vec<Rect> = ids.iter().map(|id| rect_of(&frames, id)).collect();
    let drawn = tessera_ui::toolkit::drawn::DrawnValues::DEFAULT.card;
    assert_eq!(
        parts[0].y,
        outer.y + drawn.padding_block,
        "the block padding is the drawn one"
    );
    assert_eq!(
        parts[0].x,
        outer.x + drawn.padding_inline,
        "the inline padding is the drawn one"
    );
    for pair in parts.windows(2) {
        assert_eq!(
            pair[1].y,
            pair[0].y + pair[0].height + RELATED,
            "the gap between parts is Related: {pair:?}"
        );
    }
    assert!(ids.len() > 2, "title, lines and the page's own child");
}

#[test]
fn an_area_card_puts_its_caption_under_the_name_and_its_choice_under_that() {
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let rows = [window_row("Firefox", 10, 5), window_row("Editor", 11, 2)];
    let areas_list = vec![(5, "Work".to_owned()), (2, "Dev".to_owned())];
    let state = AreasState::new(areas_list, &rows, 5);

    let page = areas::page(
        &content(),
        &state,
        &model,
        &areas::MonitorTabs::default(),
        None,
        None,
    );
    let board = page
        .children
        .iter()
        .find(|node| node.kind == NodeKind::AreaBoard)
        .expect("the page declares its board");
    let card = &board.children[0];

    let frames = frames_of(&tree_of(page.clone()));
    let picture = rect_of(&frames, &card.children[0].id);
    let name = rect_of(&frames, &card.children[1].id);
    let caption = rect_of(&frames, &card.children[2].id);
    let choice = rect_of(&frames, &card.children[3].id);
    assert_eq!(
        name.y,
        picture.y + picture.height + RELATED,
        "the name stands a Related gap under the picture (`.nm {{ margin-top: 8px }}`)"
    );
    assert_eq!(
        caption.y,
        name.y + name.height,
        "the caption hangs under the name (`.area-pick small`, no margin)"
    );
    assert_eq!(
        choice.y,
        caption.y + caption.height + RELATED,
        "the layout choice stands a Related gap under the caption"
    );
}

#[test]
fn a_window_row_puts_its_title_under_its_name_with_no_gap() {
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let mut row = window_row("Firefox", 10, 5);
    row.title = Some("Documentation".to_owned());
    let rows = [row];
    let areas_list = vec![(5, "Work".to_owned())];
    let state = AreasState::new(areas_list, &rows, 5);

    let page = areas::page(
        &content(),
        &state,
        &model,
        &areas::MonitorTabs::default(),
        None,
        None,
    );
    let names = copy_of(&page).expect("the window row keeps its copy");
    assert_eq!(names.children.len(), 2, "the app name and the window title");

    let frames = frames_of(&tree_of(page.clone()));
    let name = rect_of(&frames, &names.children[0].id);
    let title = rect_of(&frames, &names.children[1].id);
    assert_eq!(
        title.y,
        name.y + name.height,
        "the window title hangs under the app name (`.win-row .copy small`, no margin)"
    );
}

/// The copy of the first window row: the group the row keeps its two lines in.
fn copy_of(node: &TreeNode) -> Option<TreeNode> {
    if node.id.to_string().ends_with("copy") {
        return Some(node.clone());
    }
    node.children.iter().find_map(copy_of)
}

#[test]
fn the_cards_of_the_areas_page_are_this_one_card_with_the_areas_own_children_after_it() {
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let rows = [window_row("Firefox", 10, 5), window_row("Editor", 11, 2)];
    let areas_list = vec![(5, "Work".to_owned()), (2, "Dev".to_owned())];
    let state = AreasState::new(areas_list, &rows, 5);

    let page = areas::page(
        &content(),
        &state,
        &model,
        &areas::MonitorTabs::default(),
        None,
        None,
    );

    let board = page
        .children
        .iter()
        .find(|node| node.kind == NodeKind::AreaBoard)
        .expect("the page declares its board");
    let ids: Vec<NodeId> = board.children.iter().map(|card| card.id.clone()).collect();
    assert_eq!(
        ids,
        [card_id(&board.id, "5"), card_id(&board.id, "2")],
        "a card is named by its area, in the order of the areas, never by a position"
    );
    let generic = sample(&board.id);
    for area_card in &board.children {
        assert_eq!(area_card.kind, NodeKind::Card);
        assert_eq!(
            area_card.layout,
            LayoutSpec {
                size: SizeRule::AtLeast(Measure::AreaCardMinWidth),
                pad: Some(Spacing::PanelInset),
                // The parts of the card set their own lead: the caption takes none.
                gap: None,
                flush: true,
                ..generic.layout
            },
            "the page adds only the least width of a card of its board"
        );
        let picture = &area_card.children[0];
        assert_eq!(picture.id, area_card.id.child("thumbnail"));
        let kinds: Vec<NodeKind> = area_card.children.iter().map(|child| child.kind).collect();
        assert_eq!(
            kinds,
            [
                NodeKind::Preview,
                NodeKind::Group,
                NodeKind::Note,
                NodeKind::Choice
            ],
            "the picture, the name with its mark, the caption, the layout"
        );
    }
}
