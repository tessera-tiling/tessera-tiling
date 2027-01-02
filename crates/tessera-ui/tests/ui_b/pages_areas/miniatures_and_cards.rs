// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn the_miniature_of_a_card_carries_the_layout_its_frames_and_the_letters() {
    let model = model();
    let state = AreasState::new(areas(), &rows(), 0);

    let page = page(&content(), &state, &model, None, None);

    let board = find(&page, &page.id.child("board"));
    let card = &board.children[0];
    let thumbnail = find(card, &card.id.child("thumbnail"));
    let miniature = thumbnail
        .miniature
        .as_ref()
        .expect("the miniature carries what every library draws");
    assert_eq!(miniature.layout, model.selected_layout);
    // Area 0 holds the tiled Terminal and the floating Firefox.
    assert_eq!(
        miniature
            .tiled
            .iter()
            .map(|piece| piece.letter.clone())
            .collect::<Vec<_>>(),
        ["T"]
    );
    assert_eq!(
        miniature
            .floating
            .iter()
            .map(|piece| piece.letter.clone())
            .collect::<Vec<_>>(),
        ["F"]
    );
    let frame = miniature.tiled[0].rect;
    assert!(
        frame.width > 0.0 && frame.height > 0.0,
        "the piece has a frame to draw: {frame:?}"
    );
}

#[test]
fn a_miniature_marks_the_main_panes_of_the_layout_and_counts_what_it_leaves_out() {
    let main = |miniature: &tessera_ui::toolkit::component::Miniature| {
        miniature
            .tiled
            .iter()
            .map(|piece| piece.main)
            .collect::<Vec<_>>()
    };

    // A layout without a main pane marks the window that opened first.
    let mut model = model();
    model.selected_layout = LayoutId::Bsp;
    model.main_pane_count = 1;
    assert_eq!(
        main(&miniature_of(&model, &tiled_card(3))),
        [true, false, false]
    );

    // A paned layout marks every main pane: `main_pane_count` of them.
    model.selected_layout = LayoutId::Tall;
    model.main_pane_count = 2;
    assert_eq!(
        main(&miniature_of(&model, &tiled_card(3))),
        [true, true, false]
    );

    // A monocle layout stacks every window on one frame: the picture shows the one that opened
    // last and leaves the rest out.
    model.selected_layout = LayoutId::Maximized;
    model.main_pane_count = 1;
    let monocle = miniature_of(&model, &tiled_card(4));
    assert_eq!(monocle.tiled.len(), 1, "only the top window shows");
    assert_eq!(monocle.hidden, 3, "the others are the '+N' badge");
    assert_eq!(main(&monocle), [true]);
}

#[test]
fn the_board_keeps_as_many_cards_a_line_as_the_page_holds() {
    use tessera_ui::toolkit::design_values::DesignValues;

    let page = |width: u32, compact: bool| Viewport {
        size: Size { width, height: 0 },
        compact,
    };
    let card_min_width = DesignValues::metric(Measure::AreaCardMinWidth)
        .expect("AreaCardMinWidth is a product metric");
    let gap = DesignValues::spacing(Spacing::Related);
    let three_card_width = 3 * card_min_width + 2 * gap;

    // The wide form of the Areas page: three cards at 700 px, two at 400, one at 300, then
    // exactly three at the width its cards and gaps need.
    assert_eq!(board_layout(page(700, false), 6).columns, 3);
    assert_eq!(board_layout(page(three_card_width, false), 6).columns, 3);
    assert_eq!(
        board_layout(page(three_card_width - 1, false), 6).columns,
        2
    );
    assert_eq!(board_layout(page(400, false), 6).columns, 2);
    assert_eq!(board_layout(page(300, false), 6).columns, 1);
    // Fewer cards than tracks share the whole line.
    assert_eq!(board_layout(page(700, false), 2).columns, 2);
    assert_eq!(board_layout(page(700, false), 1).columns, 1);

    // The compact form breaks its lines as the wide one does: a 430 pt window
    // (a 402 pt page) keeps two cards a line.
    assert_eq!(board_layout(page(402, true), 6).columns, 2);
    assert_eq!(
        board_layout(page(700, true), 6),
        board_layout(page(700, false), 6)
    );
    let compact = board_layout(page(402, true), 2);
    assert_eq!(compact.card_min_width, card_min_width);
    assert_eq!(compact.columns, 2);
    let rule = Some((Measure::AreaCardMinWidth, u32::MAX));
    let compact_grid = tessera_ui::toolkit::layout::compact_auto_grid;
    assert_eq!(compact_grid(rule, true, 6, 300), Some((1, 300)));
    assert_eq!(compact_grid(rule, true, 6, 402), Some((2, 402)));
}

#[test]
fn a_larger_text_scale_fits_fewer_cards_on_a_line() {
    use tessera_ui::preferences::pages::areas::board_layout_scaled;
    use tessera_ui::toolkit::layout::WindowSpec;
    let page = WindowSpec::PREFERENCES.viewport(Size {
        width: 700,
        height: 0,
    });
    let plain = board_layout_scaled(page, 6, 100);
    assert_eq!(plain, board_layout(page, 6));
    let doubled = board_layout_scaled(page, 6, 200);
    assert!(doubled.columns < plain.columns, "{doubled:?} {plain:?}");
    assert_eq!(doubled.card_min_width, 2 * plain.card_min_width);
}

#[test]
fn the_board_declares_the_least_cards_a_line_holds_on_the_tightest_page() {
    use tessera_ui::toolkit::layout::WindowSpec;
    let spec = WindowSpec::PREFERENCES;
    let page = |width: u32| spec.viewport(Size { width, height: 0 });
    // The least count is the count the board holds at the tight width.
    for (cards, width, columns, least) in [
        (6, 700, 3, 2),
        (6, 1200, 6, 2),
        (1, 1200, 1, 1),
        (6, 300, 1, 1),
    ] {
        let board = board_layout(page(width), cards);
        assert_eq!(board.columns, columns, "{cards} {width}");
        assert_eq!(board.least_columns, least, "{cards} {width}");
        assert_eq!(
            board.least_columns,
            board_layout(page(spec.tight_width()), cards)
                .columns
                .min(board.columns),
            "the least count is the count at the tight width"
        );
    }
}

#[test]
fn a_card_offers_the_layouts_of_the_cycle_and_the_layout_in_use_last() {
    let mut model = model();
    model.selected_layout = LayoutId::Bsp;
    assert!(
        !model.layouts.cycle().contains(&LayoutId::Bsp),
        "the layout in use is outside the cycle, so the card adds it"
    );
    let state = AreasState::new(areas(), &rows(), 0);

    let page = page(&content(), &state, &model, None, None);

    let board = find(&page, &page.id.child("board"));
    let card = &board.children[0];
    let choice = find(card, &card.id.child("layout"));
    let offered: Vec<String> = choice
        .options
        .iter()
        .map(|option| option.text.id.clone())
        .collect();
    let expected: Vec<String> = model
        .layouts
        .cycle()
        .iter()
        .chain([&LayoutId::Bsp])
        .map(|layout| layout_message(*layout).as_str().to_owned())
        .collect();
    assert_eq!(offered, expected);
    assert_eq!(choice.selected, Some(expected.len() - 1));
}

#[test]
fn monitor_scope_selects_each_monitor_and_narrows_the_board_and_list() {
    let mut model = model();
    model.monitor_move_targets = vec![(7, "Left".to_owned()), (9, "Right".to_owned())];
    let mut state = AreasState::new(areas(), &monitor_rows(), 0);
    state.set_filter(AreaFilter::Area(0));
    let tabs = |current| MonitorTabs {
        monitors: model.monitor_move_targets.clone(),
        current: Some(current),
    };

    let left = page_with(&content(), &state, &model, &tabs(7), None, None);
    let right = page_with(&content(), &state, &model, &tabs(9), None, None);
    let lone = page_with(
        &content(),
        &state,
        &model,
        &MonitorTabs {
            monitors: vec![(7, "Left".to_owned())],
            current: Some(7),
        },
        None,
        None,
    );

    let card = left.id.child("monitors");
    let scope = find(find(&left, &card), &card.child("monitor-scope"));
    assert_eq!(
        scope
            .children
            .iter()
            .map(|monitor| (monitor.id.clone(), monitor.kind, monitor.state.clone()))
            .collect::<Vec<_>>(),
        [
            (
                scope.id.keyed("monitor", "7"),
                NodeKind::Chip,
                NodeState::Checked(true)
            ),
            (
                scope.id.keyed("monitor", "9"),
                NodeKind::Chip,
                NodeState::Checked(false)
            ),
        ]
    );
    let listed = |page: &TreeNode| {
        find(page, &page.id.child("windows"))
            .children
            .iter()
            .map(|row| row.id.to_string())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        listed(&left),
        ["preferences/window/content/page:session/windows/row:10"]
    );
    assert_eq!(
        listed(&right),
        ["preferences/window/content/page:session/windows/row:11"]
    );
    let caption = |page: &TreeNode| {
        let card = &find(page, &page.id.child("board")).children[0];
        text_of(
            find(card, &card.id.child("caption"))
                .text
                .as_ref()
                .expect("the card has a caption"),
        )
    };
    assert_eq!(
        caption(&left),
        "ui-areas-card-caption-2(first=ui-areas-count(count=1), second=ui-areas-card-floating(count=1))"
    );
    assert!(
        lone.children
            .iter()
            .all(|node| node.id != lone.id.child("monitors")),
        "one monitor narrows nothing, so it needs no scope control"
    );
    assert_eq!(
        listed(&lone).len(),
        2,
        "every window is listed without a scope control"
    );
}

/// `pageAreas`: with areas the page ends with "Ao mover" and its switches, first "Ir junto para a
/// área de destino", then automatic back-and-forth between workspaces.
#[test]
fn the_follow_switch_precedes_monitor_return_with_the_model_value() {
    let mut areas = model();
    areas.general.follow_space_thrown_windows = true;
    let (group, last) = follow_group(&areas);
    let group = group.expect("the page declares the group of the move");

    assert_ne!(group.id, last);
    assert_eq!(group.kind, NodeKind::Group);
    assert_eq!(
        text_of(group.text.as_ref().unwrap()),
        "ui-section-areas-on-move"
    );
    let rows: Vec<_> = group.children[0]
        .children
        .iter()
        .map(|row| {
            let switch = row.children.last().expect("a row ends with its switch");
            (
                row.id.key("row").map(str::to_owned),
                text_of(row.text.as_ref().unwrap()),
                switch.kind,
                switch.state.clone(),
                row.children
                    .iter()
                    .filter(|child| child.kind == NodeKind::Note)
                    .map(|note| text_of(note.text.as_ref().unwrap()))
                    .collect::<Vec<_>>(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            (
                Some("workspaces.follow-thrown".to_owned()),
                "ui-label-follow-space-thrown-windows".to_owned(),
                NodeKind::Switch,
                NodeState::Checked(true),
                vec!["ui-tooltip-follow-space-thrown-windows".to_owned()],
            ),
            (
                Some("workspaces.auto-back-and-forth".to_owned()),
                "ui-label-workspace-auto-back-and-forth".to_owned(),
                NodeKind::Switch,
                NodeState::Checked(false),
                vec!["ui-workspace-auto-back-and-forth-description".to_owned()],
            ),
        ]
    );
}

#[test]
fn the_caption_of_the_follow_switch_stays_when_it_is_off() {
    let mut areas = model();
    areas.general.follow_space_thrown_windows = false;
    let (group, _) = follow_group(&areas);
    let space = &group.expect("the group is declared").children[0].children[0];

    assert_eq!(
        space.children[0].text.as_ref().unwrap().id,
        "ui-tooltip-follow-space-thrown-windows"
    );
    assert_eq!(
        space.children.last().unwrap().state,
        NodeState::Checked(false)
    );
}

/// O grupo existe só enquanto as janelas trocam de área e a sessão pode segui-las
/// (`pageAreas`: `c.areas`). macOS e Windows não mostram o grupo "Ao mover".
#[test]
fn the_follow_group_exists_only_while_areas_move_windows_and_can_be_followed() {
    let (group, _) = follow_group(&model());
    assert_eq!(
        group
            .expect("areas move windows: the group is there")
            .children[0]
            .children
            .iter()
            .map(|row| row.id.key("row"))
            .collect::<Vec<_>>(),
        [
            Some("workspaces.follow-thrown"),
            Some("workspaces.auto-back-and-forth"),
        ]
    );

    for follow in [false, true] {
        assert!(
            follow_group(&monitor_moves(follow)).0.is_none(),
            "windows move to monitors only: nothing to follow"
        );
    }

    let mut unfollowed = model();
    unfollowed
        .general
        .unavailable
        .insert("workspaces.follow-thrown".into(), "Cannot follow".into());
    assert!(follow_group(&unfollowed).0.is_none());
}

#[test]
fn the_board_declares_an_auto_fit_grid() {
    let model = model();
    let state = AreasState::new(areas(), &rows(), 0);
    let page = page(&content(), &state, &model, None, None);
    let board = find(&page, &page.id.child("board"));
    // `.board { grid-template-columns: repeat(auto-fit, minmax(170px, 1fr)) }`.
    assert_eq!(
        board.layout.grid,
        Some((Measure::AreaCardMinWidth, u32::MAX))
    );
}

#[test]
fn monitor_scope_is_one_topology_selector_with_a_localized_heading() {
    let mut model = model();
    model.monitor_move_targets = vec![(7, "DP-1".to_owned()), (9, "HDMI-1".to_owned())];
    model.monitor_sizes.insert(7, (2560, 1440));
    model.monitor_sizes.insert(9, (1920, 1080));
    let mut state = AreasState::new(areas(), &monitor_rows(), 0);
    state.set_filter(AreaFilter::Area(0));
    let tabs = MonitorTabs {
        monitors: model.monitor_move_targets.clone(),
        current: Some(7),
    };

    let multi = page_with(&content(), &state, &model, &tabs, None, None);
    let card = multi.id.child("monitors");
    let selector = find(find(&multi, &card), &card.child("monitor-scope"));
    assert_eq!(selector.kind, NodeKind::Group);
    assert_eq!(selector.look, tessera_ui::toolkit::component::Look::Plain);
    assert_eq!(
        selector
            .monitor_topology
            .as_ref()
            .map(|topology| topology.monitors.len()),
        Some(2),
        "the scope control carries topology and monitor hit targets"
    );
    assert_eq!(
        text_of(
            selector
                .accessible_name
                .as_ref()
                .expect("selector carries localized active scope caption")
        ),
        "ui-areas-card-caption-2(first=ui-areas-monitor-scope(monitor=\"DP-1\"), second=ui-areas-card-resolution(width=2560, height=1440))"
    );
    assert!(
        multi.children.iter().all(|node| {
            node.id != multi.id.child("monitor-scope") && node.id != multi.id.child("topology")
        }),
        "no duplicate monitor tabs or topology node"
    );
    let ids: Vec<_> = multi.children.iter().map(|node| node.id.clone()).collect();
    assert!(
        ids.iter().position(|id| *id == card)
            < ids.iter().position(|id| *id == multi.id.child("board")),
        "scope selector precedes the filtered area board"
    );

    let head = find(&multi, &multi.id.child("head"));
    let title = find(head, &head.id.child("title"));
    assert_eq!(
        text_of(title.text.as_ref().expect("list heading")),
        "ui-areas-heading(name=ui-areas-card-caption-2(first=\"Work\", second=\"DP-1\"))"
    );

    let single = page_with(
        &content(),
        &state,
        &model,
        &MonitorTabs {
            monitors: vec![(7, "DP-1".to_owned())],
            current: Some(7),
        },
        None,
        None,
    );
    assert!(
        single
            .children
            .iter()
            .all(|node| node.id != single.id.child("monitor-scope")),
        "one monitor needs no scope selector"
    );
    let single_head = find(&single, &single.id.child("head"));
    let single_title = find(single_head, &single_head.id.child("title"));
    assert_eq!(
        text_of(single_title.text.as_ref().expect("single monitor heading")),
        "ui-areas-heading(name=\"Work\")"
    );
}

#[test]
fn monitor_connector_is_shown_only_when_distinct_from_the_name() {
    for (connector, expected_summary, expected_tag) in [
        (
            Some("DP-2"),
            Some("DP-2"),
            "ui-areas-card-caption-2(first=\"DP-2\", second=ui-areas-card-resolution(width=2560, height=1440))",
        ),
        (
            None,
            None,
            "ui-areas-card-resolution(width=2560, height=1440)",
        ),
        (
            Some("Principal"),
            None,
            "ui-areas-card-resolution(width=2560, height=1440)",
        ),
    ] {
        let mut model = model();
        model.monitor_move_targets = vec![(7, "Principal".into()), (9, "Vertical".into())];
        model.monitor_sizes.insert(7, (2560, 1440));
        model
            .monitor_connectors
            .insert(7, connector.map(str::to_owned));
        let tabs = MonitorTabs {
            monitors: model.monitor_move_targets.clone(),
            current: Some(7),
        };
        let state = AreasState::new(areas(), &monitor_rows(), 0);
        let tree = page_with(&content(), &state, &model, &tabs, None, None);
        let card_id = tree.id.child("monitors");
        let card = find(&tree, &card_id);
        let scope_id = card_id.child("monitor-scope");
        let scope = find(card, &scope_id);
        let chip = find(scope, &scope_id.keyed("monitor", "7"));
        assert_eq!(
            text_of(chip.text.as_ref().expect("monitor name")),
            "ui-verbatim(value=\"Principal\")"
        );
        assert_eq!(
            chip.summary.as_ref().map(text_of),
            expected_summary.map(|s| format!("ui-verbatim(value=\"{s}\")"))
        );
        let foot_id = card_id.child("scope-head");
        let tag = find(find(card, &foot_id), &foot_id.child("resolution"));
        assert_eq!(
            text_of(tag.text.as_ref().expect("monitor resolution")),
            expected_tag
        );
    }
}

/// The session page holds both the scope of the monitors and the main pane of the layout: the
/// monitor card exposes the scope selector, and a tiled row of the main pane says so.
#[test]
fn the_session_page_holds_scope_and_main_pane() {
    let mut model = model();
    model.selected_layout = LayoutId::Tall;
    model.main_pane_count = 1;
    model.monitor_sizes.insert(7, (2560, 1440));
    model.focused_output = Some(7);
    let rows = (0..2)
        .map(|index| row("App", None, 2 * index + 1, 0, Some(7)))
        .collect::<Vec<_>>();
    let mut state = AreasState::new(areas(), &rows, 0);
    state.use_monitors(vec![(7, "Left".to_owned()), (9, "Right".to_owned())]);
    let page = page_with(
        &content(),
        &state,
        &model,
        &MonitorTabs {
            monitors: vec![(7, "Left".to_owned()), (9, "Right".to_owned())],
            current: Some(7),
        },
        None,
        None,
    );

    let card = page.id.child("monitors");
    find(find(&page, &card), &card.child("monitor-scope"));

    let mut named = std::collections::BTreeMap::new();
    texts(&page, &mut named);
    assert!(
        named.contains_key(tessera_i18n::ids::UI_AREAS_MAIN_PANE.as_str()),
        "the page names the main pane"
    );
}

#[test]
fn every_card_of_a_board_holds_its_picture_in_a_band_of_one_height_and_its_caption_on_one_line() {
    let (state, mut model) = two_monitors();
    model.monitor_sizes.insert(7, (1080, 1920));
    model.monitor_sizes.insert(9, (1920, 1080));

    let page = page(&content(), &state, &model, None, None);

    let board = find(&page, &page.id.child("board"));
    let parts_of = |key: &str| {
        let card = board
            .children
            .iter()
            .find(|card| card.id == board.id.keyed("card", key))
            .unwrap_or_else(|| panic!("card {key}"));
        (
            find(card, &card.id.child("thumbnail")),
            find(card, &card.id.child("caption")),
        )
    };
    let (portrait, portrait_caption) = parts_of("7");
    let (landscape, landscape_caption) = parts_of("9");
    let band = |node: &tessera_ui::toolkit::component::TreeNode| {
        let frame = node.preview.expect("a card picture carries its frame");
        (frame.aspect, frame.cap_width, node.layout.centered)
    };
    assert_eq!(
        band(portrait),
        band(landscape),
        "both bands are as high as the landscape picture at the card's width"
    );
    assert_eq!(
        portrait.miniature.as_ref().and_then(|m| m.picture_aspect),
        Some(DrawnValues::DEFAULT.areas.tall_aspect),
        "the portrait picture keeps its monitor aspect inside the band"
    );
    assert_eq!(
        landscape.miniature.as_ref().and_then(|m| m.picture_aspect),
        None,
        "the landscape picture fills its band"
    );
    for caption in [portrait_caption, landscape_caption] {
        assert_eq!(
            caption.layout.lines,
            Some(std::num::NonZeroU8::MIN),
            "the caption stays on one line"
        );
        assert!(
            caption.accessible_name.is_some(),
            "the full caption is the accessible name"
        );
    }
}

/// The mark of the card the user is on is taller than a name here, and the name of one monitor
/// is longer than its line: neither moves what stands under it.
#[test]
fn the_lines_of_the_cards_of_a_row_start_at_one_height() {
    let (_, mut model) = two_monitors();
    model.monitor_sizes.insert(9, (1080, 1920));
    let mut state = AreasState::new(areas(), &monitor_rows(), 0);
    state.use_monitors(vec![
        (7, "Left".to_owned()),
        (
            9,
            "A monitor with a name longer than the line of its card".to_owned(),
        ),
    ]);
    let tree = tree_of(page(&content(), &state, &model, None, None));
    let frames = solve(
        &tree,
        &Table,
        Viewport {
            size: Size {
                width: 700,
                height: 500,
            },
            compact: false,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |node, limit| Size {
            width: 120.min(limit),
            height: if node.look == Look::Here {
                2 * LINE_HEIGHT
            } else if node.id.name() == Some("title") && node.layout.lines.is_none() {
                3 * LINE_HEIGHT
            } else {
                LINE_HEIGHT
            },
        },
    );

    let board = tree
        .nodes()
        .find(|node| node.id.name() == Some("board"))
        .expect("the page has a board");
    let [marked, plain] = board.children.as_slice() else {
        panic!("one card per monitor");
    };
    let marks = |card: &TreeNode| card.children[1].children.len();
    assert_eq!(
        (marks(marked), marks(plain)),
        (1, 0),
        "one card has the mark"
    );
    for part in ["head", "caption", "layout"] {
        assert_eq!(
            rect_of(&frames, &marked.id.child(part)).y,
            rect_of(&frames, &plain.id.child(part)).y,
            "the {part} of both cards"
        );
    }
    assert_eq!(
        rect_of(&frames, &plain.id.child("head")).height,
        2 * LINE_HEIGHT,
        "a long name stays on its line, as tall as the mark of the other card"
    );
}

/// Whatever the layout draws, the picture of a portrait monitor stands in the centre of the band
/// of its card, as tall as the band.
#[test]
fn the_picture_of_a_portrait_monitor_is_centred_in_every_layout() {
    use tessera_ui::preview::{miniature_cells, thumbnail_plan};

    let drawn = &DrawnValues::DEFAULT;
    for layout in LayoutId::ALL {
        let mut model = model();
        model.selected_layout = layout;
        let miniature = miniature_of(&model, &tiled_card(3));
        for (width, height) in [(170.0, 106.0), (316.0, 198.0)] {
            let plan = thumbnail_plan(
                &miniature_cells(&miniature),
                miniature.hidden,
                drawn,
                width,
                height,
                Some(drawn.areas.tall_aspect),
            )
            .expect("the band has room");
            let ground = plan.canvas.expect("the picture has a ground").shape.rect;
            let shown = |length: f64| length * plan.fit.scale;
            let left = plan.fit.left + shown(ground.x);
            let right = width - left - shown(ground.width);
            assert!(
                (left - right).abs() < 0.01 && left > 0.0,
                "{layout:?}: {left} and {right}"
            );
            assert!(
                (shown(ground.height) - height).abs() < 0.01 && ground.height > ground.width,
                "{layout:?}: {ground:?}"
            );
        }
    }
}

#[test]
fn an_empty_output_list_draws_no_board() {
    let model = model();
    let state = AreasState::new(Vec::new(), &[], 0);
    let page = page(&content(), &state, &model, None, None);
    let board = page.id.child("board");
    assert!(
        page.children.iter().all(|child| child.id != board),
        "no cards: the page declares no board node"
    );
    let tree = tree_of(page);
    let frames = frames_of(&tree);
    assert!(
        frames.iter().all(|frame| frame.id != board),
        "no cards: the board takes no room"
    );
}

#[test]
fn a_full_screen_window_is_listed_with_its_tag_and_neither_counted_nor_drawn_as_floating() {
    let mut full_screen = row("Video", Some("Film"), 21, 0, None);
    full_screen
        .placement
        .as_mut()
        .expect("a placed window")
        .state = tessera_ui::preferences::PlacementState::FullScreen;
    let floating = row("Notes", None, 22, 0, None);
    let model = model();
    let state = AreasState::new(areas(), &[full_screen, floating], 0);
    let page = page(&content(), &state, &model, None, None);

    let windows = find(&page, &page.id.child("windows"));
    let tag = |window: u64| {
        let row = find(windows, &windows.id.keyed("row", window.to_string()));
        let says = find(row, &row.id.child("says"));
        find(says, &says.id.child("mode"))
            .text
            .as_ref()
            .map(|text| text.id.clone())
            .expect("the row carries its state tag")
    };
    assert_eq!(tag(21), "ui-areas-full-screen");
    assert_eq!(tag(22), "ui-areas-floating");

    let card = &find(&page, &page.id.child("board")).children[0];
    let caption = text_of(
        find(card, &card.id.child("caption"))
            .text
            .as_ref()
            .expect("the card caption"),
    );
    assert!(
        caption.contains("ui-areas-card-floating(count=1)"),
        "one floating window, not two: {caption}"
    );

    let miniature = miniature_of(&model, &state);
    assert_eq!(
        miniature.floating.len(),
        1,
        "only the floating window is drawn"
    );
    assert!(
        miniature.tiled.is_empty(),
        "the full-screen window holds no tile"
    );
}

#[test]
fn monitor_return_closes_the_page_even_without_workspaces() {
    for (model, description) in [
        (model(), "ui-return-monitor-workspace"),
        (monitor_moves(false), "ui-return-monitor-place"),
    ] {
        let page = page(
            &content(),
            &AreasState::new(areas(), &rows(), 0),
            &model,
            None,
            None,
        );
        let group = page.children.last().unwrap();
        assert_eq!(
            text_of(group.text.as_ref().unwrap()),
            "ui-section-return-monitors"
        );
        let row = &group.children[0].children[0];
        assert_eq!(text_of(row.children[0].text.as_ref().unwrap()), description);
        let switch = row.children.last().unwrap();
        assert_eq!(switch.anchor.as_deref(), Some("session.return-monitor"));
        assert_eq!(
            switch.state,
            NodeState::Checked(model.general.return_windows_with_monitor)
        );
    }
}
