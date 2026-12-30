// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui::toolkit::names::Spacing;

#[test]
fn the_areas_golden_covers_monitors_filters_selections_and_the_move() {
    let model = model();
    let mut empty_filter = AreasState::new(areas(), &rows(), 0);
    empty_filter.set_filter(AreaFilter::Area(1));
    empty_filter.set_query("zzz");
    let mut one = AreasState::new(areas(), &rows(), 0);
    one.toggle(tessera_core::layout::WindowId::new(10));
    let mut two = AreasState::new(areas(), &rows(), 0);
    two.set_filter(AreaFilter::Area(0));
    two.toggle(tessera_core::layout::WindowId::new(10));
    two.toggle(tessera_core::layout::WindowId::new(12));
    let (moved, outcome) = moved_with_undo();
    let (one_monitor, one_model) = one_monitor();
    let (two_monitors, two_model) = two_monitors();

    let scenes = [
        (
            "one monitor",
            page(&content(), &one_monitor, &one_model, None, None),
        ),
        (
            "two monitors",
            page(&content(), &two_monitors, &two_model, None, None),
        ),
        (
            "filter empty",
            page(&content(), &empty_filter, &model, None, None),
        ),
        (
            "one window selected",
            page(&content(), &one, &model, None, None),
        ),
        (
            "two selected, one outside the list",
            page(&content(), &two, &model, None, None),
        ),
        (
            "moved with undo",
            page(&content(), &moved, &model, None, Some(&outcome)),
        ),
    ];
    let mut golden = String::new();
    for (name, page) in &scenes {
        writeln!(golden, "# {name}").unwrap();
        outline(page, 0, &mut golden);
    }
    insta::assert_snapshot!("areas", golden);
}

#[test]
fn window_grip_is_decorative_and_available_only_when_the_window_can_move() {
    use tessera_ui::toolkit::component::Symbol;
    for (state, model) in [one_monitor(), two_monitors()] {
        let page = page(&content(), &state, &model, None, None);
        let row = page.id.child("windows").keyed("row", "10");
        let tree = tree_of(page);
        let move_id = row.child("controls").child("move");
        let grip_id = row.child("says").child("grip");
        let offered = tree.nodes().any(|node| node.id == move_id);
        let grip = tree.nodes().find(|node| node.id == grip_id);
        assert_eq!(grip.is_some(), offered);
        if let Some(grip) = grip {
            assert_eq!(grip.symbol, Some(Symbol::Grip));
            assert!(grip.decorative);
        }
    }
}

#[test]
fn a_card_and_a_row_are_named_by_their_area_and_window_never_by_a_position() {
    let areas = vec![(5, "Work".to_owned()), (2, "Dev".to_owned())];
    let rows = [
        row("Firefox", None, 40, 2, None),
        row("Editor", None, 30, 2, None),
    ];
    let mut state = AreasState::new(areas, &rows, 5);
    state.set_filter(AreaFilter::Area(2));

    let page = page(&content(), &state, &model(), None, None);

    let board = find(&page, &page.id.child("board"));
    let cards: Vec<String> = board
        .children
        .iter()
        .map(|card| card.id.to_string())
        .collect();
    assert_eq!(
        cards,
        [
            "preferences/window/content/page:session/board/card:5",
            "preferences/window/content/page:session/board/card:2"
        ]
    );
    let list = find(&page, &page.id.child("windows"));
    let ids: Vec<String> = list.children.iter().map(|row| row.id.to_string()).collect();
    assert_eq!(
        ids,
        [
            "preferences/window/content/page:session/windows/row:40",
            "preferences/window/content/page:session/windows/row:30"
        ],
        "the rows keep the order of the list and carry the window id"
    );
}

#[test]
fn only_the_windows_of_the_card_shown_are_listed() {
    let mut state = AreasState::new(areas(), &rows(), 0);
    state.set_filter(AreaFilter::Area(1));

    let page = page(&content(), &state, &model(), None, None);

    let list = find(&page, &page.id.child("windows"));
    assert_eq!(list.kind, NodeKind::List);
    let ids: Vec<NodeId> = list.children.iter().map(|row| row.id.clone()).collect();
    assert_eq!(
        ids,
        [list.id.keyed("row", "12")],
        "area 1 holds only window 12"
    );
}

#[test]
fn a_list_with_no_window_says_why_and_what_to_do() {
    let mut searching = AreasState::new(areas(), &rows(), 0);
    searching.set_filter(AreaFilter::Area(1));
    searching.set_query("zzz");
    let plain = AreasState::new(areas(), &[], 0);

    let searched = page(&content(), &searching, &model(), None, None);
    let bare = page(&content(), &plain, &model(), None, None);

    let ids = |page: &TreeNode| {
        let list = find(page, &page.id.child("windows"));
        let empty = &list.children[0];
        assert_eq!(list.children.len(), 1, "the empty state is the only child");
        empty
            .children
            .iter()
            .map(|node| node.text.as_ref().expect("text").id.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        ids(&searched),
        ["ui-areas-empty-search", "ui-areas-empty-search-hint"]
    );
    assert_eq!(ids(&bare), ["ui-areas-empty-area", "ui-areas-empty-hint"]);
}

#[test]
fn the_bar_of_the_selection_exists_only_while_a_window_is_selected() {
    let mut state = AreasState::new(areas(), &rows(), 0);
    let none = page(&content(), &state, &model(), None, None);
    state.toggle(tessera_core::layout::WindowId::new(10));
    state.toggle(tessera_core::layout::WindowId::new(13));
    let some = page(&content(), &state, &model(), None, None);

    let bar = some.id.child("selection");
    assert!(none.children.iter().all(|node| node.id != bar));
    let bar = find(&some, &bar);
    assert_eq!(
        kinds(bar),
        [NodeKind::Info, NodeKind::Choice, NodeKind::Button]
    );
    let summary = bar.children[0].text.as_ref().expect("a summary");
    assert_eq!(
        text_of(summary),
        "ui-areas-selected-hidden(count=2, hidden=1)"
    );
}

#[test]
fn the_bar_of_the_selection_hangs_over_the_bottom_of_its_page_by_the_declared_gaps() {
    let mut state = AreasState::new(areas(), &rows(), 0);
    state.toggle(tessera_core::layout::WindowId::new(10));
    let page = page(&content(), &state, &model(), None, None);
    let bar = find(&page, &page.id.child("selection"));
    assert_eq!(
        bar.layout.hang,
        Some(Hang::Bottom {
            gap: Spacing::Float,
            sides: Spacing::Page
        })
    );
}

#[test]
fn a_move_is_offered_only_where_the_session_can_move_windows() {
    let mut state = AreasState::new(areas(), &rows(), 0);
    let mut closed = model();
    closed
        .general
        .unavailable
        .insert("workspaces.assignments".to_owned(), "why".to_owned());
    state.toggle(tessera_core::layout::WindowId::new(10));

    let open = page(&content(), &state, &model(), None, None);
    let blocked = page(&content(), &state, &closed, None, None);

    let has_move = |page: TreeNode| {
        tree_of(page)
            .nodes()
            .any(|node| node.id.to_string().ends_with("/move"))
    };
    assert!(has_move(open));
    assert!(!has_move(blocked));
}

#[test]
fn a_session_that_lists_no_windows_gives_its_reason_instead_of_a_list() {
    let state = AreasState::new(areas(), &[], 0);
    let reason = unavailable(&OpenWindows::Failed("no portal".to_owned()));

    let page = page(&content(), &state, &model(), reason.clone(), None);

    let note = find(&page, &page.id.child("unavailable"));
    assert_eq!((note.kind, note.text.clone()), (NodeKind::Note, reason));
    // A search for the windows lands on the reason where the list would be.
    assert_eq!(note.anchor.as_deref(), Some("session.windows"));
    assert!(page.children.iter().all(|node| node.kind != NodeKind::List));
    assert_eq!(unavailable(&OpenWindows::Listed(Vec::new())), None);
    assert_eq!(
        unavailable(&OpenWindows::Unsupported),
        Some(TextRef::new(tessera_i18n::ids::UI_AREAS_UNSUPPORTED))
    );
}

#[test]
fn the_toast_of_a_move_offers_the_undo_only_while_there_is_one_to_offer() {
    let (mut state, outcome) = moved_with_undo();
    let with_undo = page(&content(), &state, &model(), None, Some(&outcome));
    state.forget_undo();
    let without = page(&content(), &state, &model(), None, Some(&outcome));
    let quiet = page(&content(), &state, &model(), None, None);

    let toast = |page: &TreeNode| {
        page.children
            .iter()
            .find(|node| node.kind == NodeKind::Toast)
            .cloned()
    };
    let with_undo = toast(&with_undo).expect("the move is announced");
    assert_eq!(with_undo.level, Level::Info);
    assert_eq!(kinds(&with_undo), [NodeKind::Button]);
    let action = with_undo.children[0].text.as_ref().expect("text");
    assert_eq!(action.id, "ui-areas-undo");
    assert_eq!(toast(&without).expect("announced").children, []);
    assert_eq!(toast(&quiet), None);
}

#[test]
fn a_move_that_failed_is_a_failure_toast() {
    let mut state = AreasState::new(areas(), &rows(), 0);
    state.toggle(tessera_core::layout::WindowId::new(10));
    state.set_destination(Some(2));
    let plan = state.plan_move();
    let outcome = state.record_move(&plan, &[tessera_core::layout::WindowId::new(10)]);

    let page = page(&content(), &state, &model(), None, Some(&outcome));

    let toast = page
        .children
        .iter()
        .find(|node| node.kind == NodeKind::Toast)
        .expect("the failure is announced");
    assert_eq!(toast.level, Level::Failure);
    assert_eq!(
        toast.text.as_ref().expect("text").id,
        "ui-areas-move-failed"
    );
}

#[test]
fn the_cards_sit_side_by_side_with_the_related_gap_and_the_page_stacks_its_parts() {
    let (state, model) = two_monitors();
    let page = page(&content(), &state, &model, None, None);
    let board = find(&page, &page.id.child("board")).clone();
    let parts: Vec<NodeId> = page.children.iter().map(|node| node.id.clone()).collect();
    let page_windows = page.id.child("windows");
    let page_head = page.id.child("page-head");
    let cards: Vec<NodeId> = board.children.iter().map(|card| card.id.clone()).collect();
    let tree = tree_of(page);

    let frames = frames_of(&tree);

    let first = rect_of(&frames, &cards[0]);
    let second = rect_of(&frames, &cards[1]);
    assert_eq!(
        second.x,
        first.x + first.width + RELATED,
        "side by side, flush cards a Related gap apart"
    );
    assert_eq!(second.y, first.y);
    assert!(
        first.width.abs_diff(second.width) <= 1,
        "cards share the board equally"
    );
    assert_eq!(
        second.x + second.width,
        rect_of(&frames, &board.id).x + rect_of(&frames, &board.id).width,
        "cards fill the board"
    );
    let stacked: Vec<Rect> = parts.iter().map(|id| rect_of(&frames, id)).collect();
    for (place, pair) in stacked.windows(2).enumerate() {
        // The flush list sits a heading gap under its heading, every other part a Section apart.
        let gap = if parts[place + 1] == page_windows {
            DesignValues::spacing(Spacing::Heading)
        } else if parts[place] == page_head {
            DesignValues::spacing(Spacing::Head)
        } else {
            DesignValues::spacing(Spacing::Section)
        };
        assert_eq!(
            pair[1].y,
            pair[0].y + pair[0].height + gap,
            "{gap} apart: {pair:?}"
        );
    }
}

#[test]
fn the_board_sits_below_the_monitor_card() {
    let (state, model) = two_monitors();
    let tabs = MonitorTabs {
        monitors: vec![(7, "Left".to_owned()), (9, "Right".to_owned())],
        current: Some(7),
    };
    let page = page_with(&content(), &state, &model, &tabs, None, None);
    let scope = page.id.child("monitors");
    let board = page.id.child("board");
    let frames = frames_of(&tree_of(page));
    let scope = rect_of(&frames, &scope);
    assert!(
        rect_of(&frames, &board).y >= scope.y + scope.height + RELATED,
        "the cards follow the monitors' card at least a Related gap apart"
    );
}

#[test]
fn current_area_chip_sits_at_the_right_edge_of_its_header() {
    let (state, model) = two_monitors();
    let page = page(&content(), &state, &model, None, None);
    let board = find(&page, &page.id.child("board"));
    let head = board
        .children
        .iter()
        .find_map(|card| {
            let id = card.id.child("head");
            find(card, &id)
                .children
                .iter()
                .any(|child| child.id == id.child("here"))
                .then_some(id)
        })
        .expect("current area");
    let frames = frames_of(&tree_of(page));
    let header = rect_of(&frames, &head);
    let chip = rect_of(&frames, &head.child("here"));
    assert_eq!(chip.x + chip.width, header.x + header.width);
}

#[test]
fn compact_board_keeps_two_equal_cards_on_a_line() {
    let (state, model) = two_monitors();
    let page = page(&content(), &state, &model, None, None);
    let board = find(&page, &page.id.child("board"));
    let cards: Vec<_> = board.children.iter().map(|card| card.id.clone()).collect();
    let tree = tree_of(page);
    let frames = solve(
        &tree,
        &Table,
        Viewport {
            size: Size {
                width: 430,
                height: 800,
            },
            compact: true,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, limit| Size {
            width: 90.min(limit),
            height: LINE_HEIGHT,
        },
    );
    let first = rect_of(&frames, &cards[0]);
    let second = rect_of(&frames, &cards[1]);
    assert_eq!(first.y, second.y);
    assert_eq!(first.height, second.height);
    assert!(first.width.abs_diff(second.width) <= 1);
}
#[test]
fn at_a_compact_width_the_head_and_row_controls_stack() {
    let (state, model) = two_monitors();
    let page = page(&content(), &state, &model, None, None);
    let head = page.id.child("head");
    let board = page.id.child("board");
    let row = page.id.child("windows").keyed("row", "10");
    let cards: Vec<NodeId> = find(&page, &board)
        .children
        .iter()
        .map(|card| card.id.clone())
        .collect();
    let tree = tree_of(page);

    let frames = solve(
        &tree,
        &Table,
        Viewport {
            size: Size {
                width: 360,
                height: 500,
            },
            compact: true,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, limit| Size {
            width: 117.min(limit),
            height: LINE_HEIGHT,
        },
    );

    let node = |id: &NodeId| tree.get(id).expect("the node is declared");
    let hint = |id: &NodeId| container_hints(node(id), true, &DrawnValues::DEFAULT);
    assert_eq!(hint(&head).axis, Axis::Vertical);
    assert_eq!(hint(&row).axis, Axis::Vertical);
    assert_eq!(hint(&board).axis, Axis::Horizontal);
    let (title, search) = (
        rect_of(&frames, &head.child("title")),
        rect_of(&frames, &head.child("search")),
    );
    assert!(search.y >= title.y + title.height, "search under the title");
    assert_eq!(
        search.width,
        rect_of(&frames, &head).width,
        "as wide as the head"
    );
    let (select, rule) = (
        rect_of(&frames, &row.child("says").child("select")),
        rect_of(&frames, &row.child("controls").child("rule")),
    );
    assert!(
        rule.x >= select.x,
        "the controls are not before the check box"
    );
    assert!(rule.y >= select.y + select.height, "the controls stack");
    let (first, second) = (rect_of(&frames, &cards[0]), rect_of(&frames, &cards[1]));
    assert_eq!(
        second.x, first.x,
        "cards wrap when their content needs more room"
    );
    assert!(second.y >= first.y + first.height);
}

#[test]
fn the_areas_page_text_is_in_every_shipped_catalog() {
    let mut ids = BTreeMap::new();
    for scene in every_scene() {
        texts(&scene, &mut ids);
    }
    assert!(
        ids.contains_key("ui-areas-card-label")
            && ids.contains_key("ui-areas-card-caption-2")
            && ids.contains_key("ui-areas-move-to")
            && ids.contains_key("ui-areas-search-placeholder")
    );

    tessera_ui_test_support::test_support::catalog::assert_every_text_is_in_every_shipped_catalog(
        &ids,
    );
}

#[test]
fn the_page_realizes_one_peer_per_node_in_every_language() {
    for scene in every_scene() {
        let tree = tree_of(scene);
        for locale in shipped_locales() {
            let mut realizer = Realizer::new(RecordingFactory::default());

            realizer
                .realize(
                    &tree,
                    &DrawnValues::DEFAULT,
                    &Localizer::with_locale(locale),
                    Placement::Containers,
                )
                .expect("the page realizes");

            let created: Vec<(NodeId, NodeKind)> = realizer
                .factory()
                .calls()
                .into_iter()
                .filter_map(|call| match call {
                    Call::Create { id, kind, .. } => Some((id, kind)),
                    _ => None,
                })
                .collect();
            let declared: Vec<(NodeId, NodeKind)> = tree
                .nodes()
                .map(|node| (node.id.clone(), node.kind))
                .collect();
            assert_eq!(created, declared);
        }
    }
}

#[test]
fn a_selected_row_is_checked_and_declares_the_fill_of_a_picked_row() {
    let mut state = AreasState::new(areas(), &rows(), 0);
    state.set_filter(AreaFilter::Area(0));
    let row = |state: &AreasState| {
        let page = page(&content(), state, &model(), None, None);
        let list = find(&page, &page.id.child("windows"));
        list.children[0].clone()
    };
    let off = row(&state);
    assert_eq!(off.state, NodeState::Checked(false));
    state.toggle(tessera_core::layout::WindowId::new(10));
    let on = row(&state);
    assert_eq!(on.state, NodeState::Checked(true));
    let fill = on.layout.selected_fill.expect("a row declares its fill");
    assert_eq!(
        u32::from(fill.percent),
        model().drawn.layouts.selected_fill_percent
    );
}

#[test]
fn every_window_row_carries_the_control_that_selects_its_window() {
    let mut state = AreasState::new(areas(), &rows(), 0);
    state.set_filter(AreaFilter::Area(0));

    let unselected = page(&content(), &state, &model(), None, None);
    state.toggle(tessera_core::layout::WindowId::new(10));
    let selected = page(&content(), &state, &model(), None, None);

    let select = |page: &TreeNode| {
        let list = find(page, &page.id.child("windows"));
        let row = list.children[0].clone();
        assert_eq!(row.id, list.id.keyed("row", "10"));
        find(
            find(&row, &row.id.child("says")),
            &row.id.child("says").child("select"),
        )
        .clone()
    };
    let off = select(&unselected);
    assert_eq!(off.kind, NodeKind::Switch);
    assert_eq!(off.state, NodeState::Checked(false));
    assert_eq!(select(&selected).state, NodeState::Checked(true));
    assert!(
        selected
            .children
            .iter()
            .any(|node| node.id == selected.id.child("selection")),
        "a selected window brings the bar of the selection"
    );
}

#[test]
fn a_board_wider_than_the_page_wraps_its_cards_onto_the_next_line_in_the_wide_form() {
    let (state, model) = (AreasState::new(areas(), &rows(), 0), model());
    let page = page(&content(), &state, &model, None, None);
    let board = page.id.child("board");
    let cards: Vec<NodeId> = find(&page, &board)
        .children
        .iter()
        .map(|card| card.id.clone())
        .collect();
    assert!(cards.len() >= 3, "the scene has three areas");
    let tree = tree_of(page);
    let frames = solve(
        &tree,
        &Table,
        Viewport {
            size: Size {
                width: 440,
                height: 500,
            },
            compact: false,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, limit| Size {
            width: 90.min(limit),
            height: LINE_HEIGHT,
        },
    );

    let (first, second, third) = (
        rect_of(&frames, &cards[0]),
        rect_of(&frames, &cards[1]),
        rect_of(&frames, &cards[2]),
    );
    assert_eq!(second.y, first.y, "two cards fit on the first line");
    assert!(third.y > first.y, "the third goes to the next line");
    assert_eq!(third.x, first.x, "and starts the line again");
    assert!(third.x + third.width <= 440, "no card leaves the page");
}

#[test]
fn every_card_of_the_board_declares_the_least_width_the_board_gives_it() {
    let (state, model) = two_monitors();
    let page = page(&content(), &state, &model, None, None);
    let board = find(&page, &page.id.child("board"));
    assert!(!board.children.is_empty());
    for card in &board.children {
        assert_eq!(
            card.layout.size,
            SizeRule::AtLeast(Measure::AreaCardMinWidth),
            "{}",
            card.id
        );
    }
}

#[test]
fn the_board_wraps_cards_in_the_compact_form() {
    let (state, model) = (AreasState::new(areas(), &rows(), 0), model());
    let page = page(&content(), &state, &model, None, None);
    let board = page.id.child("board");
    let cards: Vec<NodeId> = find(&page, &board)
        .children
        .iter()
        .map(|card| card.id.clone())
        .collect();
    assert!(cards.len() >= 3, "the scene has three areas");
    let tree = tree_of(page);
    assert_eq!(
        tree.get(&board).expect("declared").layout.compact,
        Compact::Keep
    );
    assert_eq!(
        container_hints(
            tree.get(&board).expect("declared"),
            true,
            &DrawnValues::DEFAULT
        )
        .axis,
        Axis::Horizontal
    );

    let frames = solve(
        &tree,
        &Table,
        Viewport {
            size: Size {
                width: 390,
                height: 500,
            },
            compact: true,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, limit| Size {
            width: 90.min(limit),
            height: LINE_HEIGHT,
        },
    );
    let (first, second, third) = (
        rect_of(&frames, &cards[0]),
        rect_of(&frames, &cards[1]),
        rect_of(&frames, &cards[2]),
    );
    assert!(second.x > first.x, "two cards share the first line");
    assert_eq!(second.y, first.y);
    assert_eq!(third.x, first.x, "the third starts the next line");
    assert!(third.y >= first.y + first.height, "the third is under");
}
