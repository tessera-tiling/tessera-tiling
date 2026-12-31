// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn cell_change_by_area_and_monitor() {
    let layout = LayoutId::Maximized;
    // One monitor of one area.
    let monitors = per_monitor();
    assert_eq!(
        cell_change(&monitors, 1, 1, layout),
        Some(
            tessera_ui::preferences::PreferencesChange::SetWorkspaceOutputLayout {
                workspace: 1,
                output: "Right".to_owned(),
                layout,
            }
        )
    );
    // One area on every monitor.
    let areas = per_area();
    assert_eq!(
        cell_change(&areas, 0, 0, layout),
        Some(
            tessera_ui::preferences::PreferencesChange::SetWorkspaceLayout {
                workspace: 0,
                layout,
            }
        )
    );
    // No areas: the layout in use.
    let plain = model();
    assert_eq!(
        cell_change(&plain, 0, 0, layout),
        Some(tessera_ui::preferences::PreferencesChange::SelectLayout(
            layout
        ))
    );
    // Monitors with no areas: the monitor of the area the reader is in.
    let mut apart = per_monitor();
    apart.per_workspace_layouts = false;
    assert_eq!(
        cell_change(&apart, 0, 0, layout),
        Some(
            tessera_ui::preferences::PreferencesChange::SetWorkspaceOutputLayout {
                workspace: apart.active_workspace,
                output: "Left".to_owned(),
                layout,
            }
        )
    );
    // A cell the table does not have.
    assert_eq!(cell_change(&monitors, 2, 0, layout), None);
    assert_eq!(cell_change(&monitors, 0, 2, layout), None);
    assert_eq!(cell_change(&plain, 0, 1, layout), None);
}

#[test]
fn layouts_groups_carry_stable_ids_in_every_locale() {
    let groups_in = |locale: &str| -> Vec<String> {
        let model = per_monitor();
        let localizer = Localizer::with_locale(locale);
        let state = CycleState::new(&model, &localizer);
        let tree = tree_of(page(&content(), &state, &model));
        tree.nodes()
            .filter(|node| node.kind == NodeKind::Group)
            .map(|node| node.id.to_string())
            .collect()
    };
    let english = groups_in("en");
    assert!(!english.is_empty());
    for locale in shipped_locales() {
        assert_eq!(groups_in(locale), english, "{locale}");
    }
}

/// The peer of the keys line is made with the combination, so a library that draws key caps
/// reads it from the peer it was handed, not from the tree again.
#[test]
fn the_layouts_folder_has_a_button_a_hint_and_a_line_for_a_refusal() {
    let model = model();
    let custom = layouts::behavior_card(&layouts::page_id(&content())).child("custom");
    let tree = tree_of(page(&content(), &state(&model), &model));
    let group = tree.get(&custom).expect("the group");
    assert!(group.text.is_none(), "the title stands over the list");
    assert_eq!(
        tree.get(&custom.child("heading"))
            .and_then(|node| node.text.clone()),
        Some(TextRef::new(tessera_i18n::ids::UI_SECTION_LAYOUTS_CUSTOM))
    );
    let button = tree
        .get(
            &custom
                .child("card")
                .keyed("row", "layouts.custom-layouts-folder")
                .child("control"),
        )
        .expect("the button");
    assert_eq!(button.kind, NodeKind::Button);
    assert_eq!(
        button.text,
        Some(TextRef::new(
            tessera_i18n::ids::UI_BUTTON_OPEN_CUSTOM_LAYOUTS_FOLDER
        ))
    );
    assert_eq!(
        button.accessible_name,
        Some(TextRef::new(
            tessera_i18n::ids::UI_LABEL_OPEN_CUSTOM_LAYOUTS_FOLDER
        ))
    );
    assert_eq!(
        tree.get(
            &custom
                .child("card")
                .keyed("row", "layouts.custom-layouts-folder")
                .child("description")
        )
        .and_then(|n| n.text.clone()),
        Some(TextRef::new(tessera_i18n::ids::UI_LAYOUTS_FOLDER_HINT))
    );
    assert!(tree.get(&custom.child("error")).is_none());
    // The command gives way down to its least width, so the copy button stays on its line.
    let command = tree
        .nodes()
        .find(|node| node.look == Look::Command)
        .expect("the command of the CLI helper");
    assert_eq!(
        command.layout.size,
        SizeRule::AtLeast(Measure::AgentCommandMinWidth)
    );
    assert!(command.layout.wrap);
    // `.row.stack { gap: 10px }` over the tabs, `.cli-studio { gap: 8px }` over the command.
    let studio = tree
        .nodes()
        .find(|node| node.text == Some(TextRef::new(tessera_i18n::ids::UI_LAYOUTS_CLI_TITLE)))
        .expect("the row of the CLI helper");
    let line = tree
        .nodes()
        .find(|node| node.id.to_string().ends_with("cli/row"))
        .expect("the line of the command");
    let tabs = tree.get(&studio.id.child("tabs")).expect("the tabs");
    for compact in [false, true] {
        assert_eq!(
            [tabs, line].map(|node| node.layout.span_in(compact)),
            [tessera_ui::toolkit::layout::Span::Full; 2]
        );
    }
    assert_eq!(
        (studio.layout.gap, line.layout.lead),
        (
            Some(tessera_ui::toolkit::names::Spacing::Stacked),
            Some(tessera_ui::toolkit::names::Spacing::OptionColumn)
        )
    );

    let reasons = Refusals {
        folder: Some(
            TextRef::new(tessera_i18n::ids::UI_LAYOUTS_CHANGE_REFUSED)
                .arg("reason", TextArg::Data("no".to_owned())),
        ),
        ..Refusals::default()
    };
    let refused = tree_of(layouts::page(
        &content(),
        &state(&model),
        &model,
        &reasons,
        Vec::new(),
    ));
    let line = refused.get(&custom.child("error")).expect("the line");
    assert_eq!(line.kind, NodeKind::Feedback);
}

/// A script nothing loaded yet has no tag; the answer adds it, with the reason of a failure.
#[test]
fn the_tag_of_a_custom_layout_says_whether_its_script_loads() {
    use tessera_ui::preferences::{CustomLayoutRow, CustomLayoutStatus};
    use tessera_ui::toolkit::component::{Look, TagTone};
    let mut model = model();
    model.layouts.custom_layouts = [
        ("new", CustomLayoutStatus::Unknown),
        ("good", CustomLayoutStatus::Loads),
        ("broken", CustomLayoutStatus::Fails("line 1".to_owned())),
    ]
    .map(|(id, status)| CustomLayoutRow {
        id: id.to_owned(),
        name: format!("{id}.js"),
        status,
    })
    .to_vec();
    let tree = tree_of(page(&content(), &state(&model), &model));
    let list = layouts::behavior_card(&layouts::page_id(&content()))
        .child("custom")
        .child("card");
    let shown = |script: &str, part: &'static str| {
        tree.get(&list.keyed("script", script).child(part))
            .and_then(|node| node.text.as_ref())
            .map(|text| text.resolve(&english()))
    };

    assert!(tree.get(&list.keyed("script", "new")).is_some());
    assert_eq!(
        (shown("new", "status"), shown("new", "error")),
        (None, None)
    );
    assert_eq!(shown("good", "status").as_deref(), Some("Valid"));
    assert_eq!(shown("good", "error"), None);
    assert_eq!(shown("broken", "status").as_deref(), Some("Error"));
    assert_eq!(shown("broken", "error").as_deref(), Some("line 1"));
    let look = |script: &str| {
        tree.get(&list.keyed("script", script).child("status"))
            .map(|node| node.look)
    };
    assert_eq!(look("broken"), Some(Look::Tag(TagTone::Failure)));
    assert_eq!(look("good"), Some(Look::Tag(TagTone::Brand)));
}

/// The sizes a library used to fix in its own table are the tree's: a card of the gallery is at
/// least a card of any page wide, the picture takes the aspect of the preview area, the add
/// choice and every column of the table are one value column wide, and the line under a switch
/// is indented as the second line of a row.
/// The monitors name the columns of the wide form in a head; the compact form has no head, a
/// row is one column and each cell is led by the name of its monitor.
#[test]
fn the_table_is_one_column_led_by_the_monitor_name_in_the_compact_form() {
    let monitors = per_monitor();
    let tree = tree_of(page(&content(), &state(&monitors), &monitors));
    let head = tree
        .nodes()
        .find(|node| node.id.to_string().ends_with("/table/head"))
        .expect("several monitors have a head");
    assert_eq!(head.layout.compact, Compact::Hide);

    let wide = frames_at(&tree, WIDE);
    let compact = compact_frames_of(&tree, 430);
    assert!(wide.iter().any(|frame| frame.id == head.id));
    assert!(compact.iter().all(|frame| frame.id != head.id));

    let names: Vec<&TreeNode> = tree
        .nodes()
        .filter(|node| node.id.to_string().ends_with("/monitor"))
        .collect();
    assert_eq!(names.len(), 4, "two areas by two monitors");
    for name in &names {
        assert_eq!(name.layout.compact, Compact::Only);
        assert_eq!(
            name.layout.size,
            SizeRule::AtLeast(Measure::MonitorNameMinWidth)
        );
        assert_eq!(
            name.text.as_ref().map(|text| text.id.as_str()),
            Some("ui-verbatim")
        );
        assert!(wide.iter().all(|frame| frame.id != name.id), "{}", name.id);
    }
    for row in tree.nodes().filter(|node| {
        node.kind == NodeKind::ListRow && node.id.to_string().contains("/table/row:w")
    }) {
        let lines: Vec<Rect> = row
            .children
            .iter()
            .map(|line| rect_of(&compact, &line.id))
            .collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].x, lines[1].x, "{}: the cells line up", row.id);
        assert!(
            lines[1].y >= lines[0].y + lines[0].height,
            "{}: one per line",
            row.id
        );
        for line in &row.children {
            let name = rect_of(&compact, &line.id.child("monitor"));
            let cell = rect_of(&compact, &line.id.child("cell"));
            assert!(
                name.x + name.width <= cell.x,
                "{}: the name leads the cell",
                line.id
            );
        }
    }

    let one = model();
    let alone = tree_of(page(&content(), &state(&one), &one));
    assert!(
        alone
            .nodes()
            .all(|node| !node.id.to_string().ends_with("/monitor")),
        "a single monitor needs no name"
    );
}

/// The gallery wraps: a card never leaves the page, and the cards that do not fit on a line go
/// on the next.
/// A card button shows a short label and keeps the sentence that names the layout for a
/// reader that speaks.
/// The choice of each cell of the table carries the anchor a peer names it by: the area and
/// the monitor it changes, so a library names the control without reading its id.
#[test]
fn each_cell_of_the_table_is_named_by_its_area_and_monitor() {
    let table = layouts::table_id(&layouts::page_id(&content()).child("where"));
    let named = |model: &PreferencesModel, anchor: &str, control: &str, output: Option<&str>| {
        let tree = tree_of(page(&content(), &state(model), model));
        let node = tree
            .node_of_anchor(anchor)
            .unwrap_or_else(|| panic!("no cell named {anchor}"));
        assert_eq!(node.kind, NodeKind::Choice, "{anchor}");
        assert_eq!(
            node.id,
            layouts::cell_id(&table, control, output),
            "{anchor}"
        );
    };
    // An area on one monitor.
    named(
        &per_monitor(),
        "layouts.table-1-Right",
        "workspaces.row.1",
        Some("Right"),
    );
    // An area on every monitor.
    named(
        &per_area(),
        "layouts.workspace-layout-0",
        "workspaces.row.0",
        None,
    );
    // Every area on every monitor, and every area on one monitor.
    named(&model(), "layouts.table-all", "tiling.layout", None);
    let mut apart = per_monitor();
    apart.per_workspace_layouts = false;
    named(
        &apart,
        "layouts.table-all-Left",
        "tiling.layout",
        Some("Left"),
    );
    assert!(
        tree_of(page(&content(), &state(&apart), &apart))
            .node_of_anchor("layouts.table-0-Left")
            .is_none(),
        "with no areas the table has no row of an area"
    );
}

/// Each column of the head names its monitor by the monitor's name alone: the table already
/// says these are monitors.
#[test]
fn each_head_column_is_named_by_its_monitor_alone() {
    let monitors = per_monitor();
    let tree = tree_of(page(&content(), &state(&monitors), &monitors));
    let head = layouts::table_id(&layouts::page_id(&content()).child("where")).child("head");
    for output in ["Left", "Right"] {
        let column = tree
            .get(&head.keyed("column", output))
            .unwrap_or_else(|| panic!("no head column for {output}"));
        assert_eq!(
            column.text.as_ref().map(|text| text.resolve(&english())),
            Some(output.to_owned()),
            "{output}"
        );
    }
}

/// The head of the table is as tall as its names and its own padding: it keeps no least height
/// of a row, which would stand a gap between it and the first row.
#[test]
fn the_head_of_the_table_is_as_tall_as_its_names() {
    let monitors = per_monitor();
    let tree = tree_of(page(&content(), &state(&monitors), &monitors));
    let head = layouts::table_id(&layouts::page_id(&content()).child("where")).child("head");
    let head = tree.get(&head).expect("the head of the table");
    assert_eq!(head.layout.size, SizeRule::Intrinsic);
}

/// The table says how a row lays out in the compact form: the core stacks the cells of a row in
/// one column inside the window, and in the wide form puts them side by side. A library reads
/// this from the node and counts no columns of its own.
#[test]
fn a_row_of_the_table_declares_one_column_for_the_compact_form() {
    let monitors = per_monitor();
    let tree = tree_of(page(&content(), &state(&monitors), &monitors));
    let rows: Vec<&TreeNode> = tree
        .nodes()
        .filter(|node| {
            node.kind == NodeKind::ListRow && node.id.to_string().contains("/table/row:w")
        })
        .collect();
    assert_eq!(rows.len(), 2, "two areas");
    let wide = frames_at(&tree, WIDE);
    for width in [430, 250] {
        let compact = compact_frames_of(&tree, width);
        for row in &rows {
            assert_eq!(row.layout.compact, Compact::Stack, "{}", row.id);
            let rect = rect_of(&compact, &row.id);
            assert!(rect.x + rect.width <= width, "{}: in the window", row.id);
            let lines: Vec<Rect> = row
                .children
                .iter()
                .map(|line| rect_of(&compact, &line.id))
                .collect();
            for line in &lines {
                assert!(line.x >= rect.x, "{}", row.id);
                assert!(
                    line.x + line.width <= rect.x + rect.width,
                    "{}: in the row",
                    row.id
                );
            }
            assert_eq!(lines[0].x, lines[1].x, "{}: one column", row.id);
            assert!(lines[1].y >= lines[0].y + lines[0].height, "{}", row.id);
        }
    }
    for row in &rows {
        let lines: Vec<Rect> = row
            .children
            .iter()
            .map(|line| rect_of(&wide, &line.id))
            .collect();
        assert!(
            lines[1].x >= lines[0].x + lines[0].width,
            "{}: side by side",
            row.id
        );
    }
}

/// The top of the page is one row of two columns: the cycle column (its heading and hint above
/// the boxed list) and the card of the layout shown beside it, never inside it.
#[test]
fn the_cycle_column_holds_its_heading_the_list_and_the_hint_beside_the_card() {
    let model = model();
    let page = page(&content(), &state(&model), &model);
    let split = find(&page, &page.id.child("split"));
    let cycle = find(split, &split.id.child("cycle"));
    let detail_id = layouts::detail_id(&page.id);
    assert_eq!(
        split
            .children
            .iter()
            .map(|child| child.id.clone())
            .collect::<Vec<_>>(),
        [cycle.id.clone(), split.id.child("shown")],
        "the cycle column, then the column of the card"
    );
    assert!(
        !detail_id.is_under(&cycle.id),
        "the card is not in the cycle"
    );
    let head = find(cycle, &cycle.id.child("head"));
    let head_id = head.id.clone();
    let heading = find(head, &head.id.child("heading"));
    let gallery_id = layouts::gallery_id(&page.id);
    let shown = find(split, &split.id.child("shown"));
    let hint = find(shown, &split.id.child("shown").child("reorder-hint"));
    assert_eq!(
        shown
            .children
            .iter()
            .map(|child| child.id.clone())
            .collect::<Vec<_>>(),
        [hint.id.clone(), detail_id.clone()],
        "the hint, then the card"
    );
    assert_eq!(
        cycle
            .children
            .iter()
            .map(|child| child.id.clone())
            .collect::<Vec<_>>(),
        [head.id.clone(), gallery_id.clone()],
        "the heading group, then the list"
    );
    assert_eq!(head.kind, NodeKind::Group);
    assert_eq!(
        head.children
            .iter()
            .map(|child| child.id.clone())
            .collect::<Vec<_>>(),
        std::slice::from_ref(&heading.id),
    );

    // `.list-head h3`: the heading over the cycle, over the boxed list.
    assert_eq!(heading.kind, NodeKind::Group);
    assert_eq!(
        text_of(heading.text.as_ref().unwrap()),
        "ui-section-layouts-cycle"
    );
    assert_eq!(heading.heading, Some(HeadingLevel::Two));
    assert_eq!(heading.look, Look::Headed);

    // `.cycle-hint`: the wrapping sentence over the card.
    assert_eq!(hint.kind, NodeKind::Group);
    assert!(hint.layout.wrap);
    assert_eq!(
        text_of(hint.accessible_name.as_ref().unwrap()),
        "ui-layouts-reorder-hint(alt=ui-key-alt)"
    );

    // Wide: the heading over the list, the hint over the card, and both columns start at one
    // height. Narrow: the hint stands between the list and the card.
    let (heading_id, hint_id) = (heading.id.clone(), hint.id.clone());
    let tree = tree_of(page);
    let frames = frames_of(&tree);
    let [heading_line, gallery, hint_line, detail] =
        [&heading_id, &gallery_id, &hint_id, &detail_id].map(|id| rect_of(&frames, id));
    assert!(gallery.y >= heading_line.y + heading_line.height);
    assert!(detail.y >= hint_line.y + hint_line.height);
    assert_eq!(
        gallery.y, detail.y,
        "the list and the card start at one height"
    );
    assert_eq!(hint_line.x, detail.x, "the hint starts where the card does");
    let narrow = solve(
        &tree,
        &Table,
        Viewport {
            size: Size {
                width: 430,
                height: 900,
            },
            compact: true,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |node, limit| Size {
            width: 120.min(limit),
            // The keycaps of the hint are taller than the heading.
            height: LINE_HEIGHT * if node.look == Look::Keycap { 3 } else { 1 },
        },
    );
    let [heading_line, gallery, hint_line, detail] =
        [&heading_id, &gallery_id, &hint_id, &detail_id].map(|id| rect_of(&narrow, id));
    assert!(gallery.y >= heading_line.y + heading_line.height);
    assert!(hint_line.y >= gallery.y + gallery.height);
    assert!(detail.y >= hint_line.y + hint_line.height);
    let head_line = rect_of(&narrow, &head_id);
    assert!(
        head_line.height < 3 * LINE_HEIGHT,
        "a stacked column shares no height with the other: {head_line:?}"
    );
}

#[test]
fn every_language_has_the_reorder_hint() {
    for locale in shipped_locales() {
        let text = Localizer::with_locale(locale)
            .text_with_pairs("ui-layouts-reorder-hint", &[("alt", "\u{2325}".to_owned())]);
        assert!(text.contains("\u{2325} + "), "{locale}: {text}");
    }
}

#[test]
fn remove_stands_at_the_trailing_end_apart_from_the_move_buttons() {
    let model = model();
    let page = page(&content(), &state(&model), &model);
    let tree = tree_of(page);
    let frames = frames_of(&tree);
    let find_by = |tail: &str| {
        tree.nodes()
            .find(|node| node.id.to_string().ends_with(tail))
            .unwrap_or_else(|| panic!("{tail} is declared"))
            .id
            .clone()
    };
    let actions = rect_of(&frames, &find_by("/detail/actions"));
    let tools = rect_of(&frames, &find_by("/actions/tools"));
    let remove = rect_of(&frames, &find_by("/actions/remove"));
    assert_eq!(tools.x, actions.x, "Before and After start the row");
    assert!(
        remove.x >= tools.x + tools.width && (tools.y..tools.y + tools.height).contains(&remove.y),
        "Remove follows the move buttons on their line: {remove:?} after {tools:?}"
    );
    assert_eq!(
        remove.x + remove.width,
        actions.x + actions.width,
        "Remove ends the row"
    );
}

/// The cycle takes as much height as the card beside it in the wide form; narrow, the two stack
/// and the cycle stops at its own maximum height and scrolls.
#[test]
fn the_cycle_and_the_card_beside_it_are_as_tall_in_the_wide_form() {
    let model = model();
    let page = page(&content(), &state(&model), &model);
    let (cycle, gallery, detail) = (
        page.id.child("split").child("cycle"),
        layouts::gallery_id(&page.id),
        layouts::detail_id(&page.id),
    );
    let page_id = page.id.clone();
    let tree = tree_of(page);
    let wide = frames_of(&tree);
    assert_eq!(
        rect_of(&wide, &cycle).height,
        rect_of(&wide, &layouts::shown_id(&page_id)).height,
        "the split stretches both columns to one height"
    );
    assert_eq!(
        rect_of(&wide, &gallery).height,
        rect_of(&wide, &detail).height,
        "the list and the card end at one height"
    );
    let compact = compact_frames_of(&tree, 430);
    assert!(
        rect_of(&compact, &gallery).height <= 320,
        "narrow, the cycle scrolls past 320"
    );
}

/// The cycle column carries exactly one hint — the reorder hint. The "order of …" keys note
/// that named the cycle accelerator is removed.
#[test]
fn the_cycle_column_carries_exactly_one_hint() {
    let model = model();
    let shown = page(&content(), &state(&model), &model);
    let split = find(&shown, &shown.id.child("split"));
    let cycle = find(split, &split.id.child("cycle"));
    let head = find(cycle, &cycle.id.child("head"));
    let shown = find(split, &split.id.child("shown"));
    let hints: Vec<_> = cycle
        .children
        .iter()
        .chain(&head.children)
        .chain(&shown.children)
        .filter(|node| {
            node.kind == NodeKind::Note
                || node
                    .accessible_name
                    .as_ref()
                    .is_some_and(|text| text_of(text) == "ui-layouts-reorder-hint(alt=ui-key-alt)")
        })
        .collect();
    assert_eq!(hints.len(), 1, "exactly one hint remains");
    assert_eq!(
        text_of(hints[0].accessible_name.as_ref().expect("the hint")),
        "ui-layouts-reorder-hint(alt=ui-key-alt)"
    );
    assert!(
        cycle
            .children
            .iter()
            .all(|node| node.id != cycle.id.child("keys")),
        "the order-of-keys note is removed"
    );
}

/// Each row of the cycle names the places where its layout is used, and none when no place uses
/// it; at the 430 px window the four rows and the add row stay in the list.
#[test]
fn each_cycle_row_says_where_the_layout_is_used() {
    let model = model();
    let state = state(&model);
    let page = page(&content(), &state, &model);
    let split = find(&page, &page.id.child("split"));
    let cycle = find(split, &split.id.child("cycle"));
    let gallery_id = layouts::gallery_id(&page.id);
    let gallery = find(cycle, &gallery_id);
    for layout in state.cycle() {
        let row = find(
            gallery,
            &tessera_ui::preferences::pages::cards::card_id(&gallery_id, layout.key()),
        );
        let copy = find(row, &row.id.child("copy"));
        let in_use = copy.id.child("in-use");
        match state.in_use_text(*layout) {
            Some(expected) => {
                let line = find(copy, &in_use);
                assert_eq!(
                    text_of(line.text.as_ref().expect("the place line")),
                    text_of(&expected),
                    "{layout:?} names where it is used"
                );
            }
            None => assert!(
                copy.children.iter().all(|child| child.id != in_use),
                "{layout:?} is used nowhere and says so"
            ),
        }
    }
    assert_eq!(
        state.cycle().len(),
        4,
        "the default cycle holds four layouts"
    );

    let add_id = layouts::add_id(&page.id);
    let tree = tree_of(page);
    // The window a reader opens on a narrow screen: 430 px wide and 430 px tall.
    let compact = solve(
        &tree,
        &Table,
        Viewport {
            size: Size {
                width: 430,
                height: 430,
            },
            compact: true,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, limit| Size {
            width: 120.min(limit),
            height: LINE_HEIGHT,
        },
    );
    let gallery = rect_of(&compact, &gallery_id);
    let add = rect_of(&compact, &add_id);
    assert!(
        add.y + add.height <= gallery.y + gallery.height,
        "the add row stays inside the 430 px list: {add:?} in {gallery:?}"
    );
    assert!(
        add.y + add.height <= 430,
        "the four rows and the add row are visible at a 430 px window height: {add:?}"
    );
}

#[test]
fn the_where_to_use_table_declares_scrolling_for_wide_monitor_matrices() {
    for sample in [model(), per_monitor()] {
        let page = page(&content(), &state(&sample), &sample);
        let group = find(&page, &page.id.child("where"));
        let table = find(group, &group.id.child("table"));
        assert!(
            table.layout.scrolls,
            "the Layouts table declares scrolling so wide monitor columns are not clipped"
        );
    }
}

#[test]
fn layouts_page_has_no_fold_nodes() {
    for scene in every_scene() {
        let tree = tree_of(scene);
        assert!(
            tree.nodes().all(|node| node.kind != NodeKind::Fold),
            "behavior groups on Layouts always render open without Fold"
        );
    }
}

#[test]
fn layouts_page_keeps_the_reference_room_with_expanded_groups() {
    for scene in every_scene() {
        let tree = tree_of(scene);
        assert!(
            tree.nodes().all(|node| node.kind != NodeKind::Fold),
            "behavior groups always render open without Fold"
        );
    }
    let page = page(&content(), &state(&model()), &model());
    for group in ["split", "where", "behavior"] {
        let id = page.id.child(group);
        let found = page
            .children
            .iter()
            .find(|child| child.id == id)
            .unwrap_or_else(|| panic!("Layouts keeps the {group} group"));
        assert!(
            !found.children.is_empty(),
            "the {group} group renders expanded"
        );
    }
    fn count(node: &TreeNode) -> usize {
        1 + node.children.iter().map(count).sum::<usize>()
    }
    // The detail card stands in one column with one reorder hint, no keys note and one Move menu,
    // custom layouts one list under a heading with a described JS Studio row, and the behavior
    // section no heading over its groups. The count of the main pane is a row with its box, at
    // its minimum, and a line says so. The size has a row of five numbers under its slider.
    assert_eq!(count(&page), 93, "the default scene keeps its node count");
}

#[test]
fn every_cycle_row_has_a_grip_no_number_and_a_picture_of_one_size() {
    let model = whole_cycle();
    let tree = tree_of(page(&content(), &state(&model), &model));
    let rows: Vec<&TreeNode> = tree
        .nodes()
        .filter(|node| node.kind == NodeKind::ListRow && node.look == Look::CycleRow)
        .collect();
    assert!(rows.len() > 1, "the whole cycle has rows");
    let mut sizes = Vec::new();
    for row in rows {
        let kinds: Vec<NodeKind> = row.children.iter().map(|child| child.kind).collect();
        assert_eq!(
            kinds,
            [NodeKind::Diagram, NodeKind::Preview, NodeKind::Group],
            "grip, picture, words: {:?}",
            row.id
        );
        assert_eq!(
            row.children[0].symbol,
            Some(tessera_ui::toolkit::component::Symbol::Grip)
        );
        assert!(row.children[0].decorative, "the grip says nothing");
        assert!(
            tree.nodes().all(|node| node.id != row.id.child("ordinal")),
            "no row shows its place as a number"
        );
        let frame = row.children[1].preview.as_ref().expect("a picture");
        sizes.push((frame.cap_width, frame.aspect.to_bits()));
    }
    sizes.dedup();
    assert_eq!(
        sizes,
        [(
            Some(f64::from(model.drawn.layouts.row_thumbnail_width)),
            sizes[0].1
        )],
        "every row picture declares the same size"
    );
}

/// The line that says where a layout is used is cut at its tail on one line and takes the
/// whole width of the words, so a long monitor name never squeezes the grip or the picture.
#[test]
fn the_in_use_line_is_one_cut_line_across_the_row() {
    let model = model();
    let state = state(&model);
    let tree = tree_of(page(&content(), &state, &model));
    let lines: Vec<&TreeNode> = tree
        .nodes()
        .filter(|node| node.id.to_string().ends_with("/copy/in-use"))
        .collect();
    assert!(!lines.is_empty(), "a layout in use says where");
    for line in lines {
        assert_eq!(
            line.layout.lines,
            Some(std::num::NonZeroU8::MIN),
            "{:?} keeps to one line",
            line.id
        );
        assert_eq!(
            line.layout.size,
            tessera_ui::toolkit::layout::SizeRule::Fill,
            "{:?} fills the width of the words",
            line.id
        );
    }
}

/// A table whose cells do not fit side by side takes its compact form alone: at a wide window
/// whose pop-ups are measured too wide for the columns, the head is gone and each cell is led
/// by its monitor name, while every node outside the table keeps the frames of the wide form.
#[test]
fn the_table_alone_turns_compact_when_its_cells_do_not_fit_side_by_side() {
    let monitors = per_monitor();
    let tree = tree_of(page(&content(), &state(&monitors), &monitors));
    let table = tree
        .nodes()
        .find(|node| node.kind == NodeKind::Table)
        .expect("the page has the table");
    let head = table.id.child("head");
    let solve_with = |choice: u32| {
        solve(
            &tree,
            &Table,
            Viewport {
                size: Size {
                    width: WIDE,
                    height: 900,
                },
                compact: false,
            },
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            |node, limit| Size {
                width: if node.kind == NodeKind::Choice {
                    choice
                } else {
                    120
                }
                .min(limit),
                height: LINE_HEIGHT,
            },
        )
    };
    let fits = solve_with(120);
    let cut = solve_with(360);
    assert!(
        fits.iter().any(|frame| frame.id == head),
        "fits: the head stays"
    );
    assert!(
        cut.iter().all(|frame| frame.id != head),
        "cut: the head is gone"
    );
    for name in tree
        .nodes()
        .filter(|node| node.id.to_string().ends_with("/monitor"))
    {
        assert!(fits.iter().all(|frame| frame.id != name.id), "{}", name.id);
        assert!(cut.iter().any(|frame| frame.id == name.id), "{}", name.id);
    }
    let outside = |frames: &[Frame]| -> Vec<NodeId> {
        frames
            .iter()
            .filter(|frame| !frame.id.is_under(&table.id))
            .map(|frame| frame.id.clone())
            .collect()
    };
    assert_eq!(
        outside(&fits),
        outside(&cut),
        "the rest of the page keeps its form"
    );
}

/// A window in which the cells of the table, a thumbnail and a choice each, fit side by side.
const WIDE: u32 = 900;

/// The reorder hint names the modifier the way the session does: ⌥ where keys are glyphs
/// (macOS), the catalog's "Alt" everywhere else.
#[test]
fn the_reorder_hint_names_alt_the_way_the_session_does() {
    use tessera_ui::preferences::ModifierNames;
    for (names, alt) in [
        (ModifierNames::Glyphs, "\u{2325}"),
        (ModifierNames::Win, "Alt"),
        (ModifierNames::Super, "Alt"),
    ] {
        let mut model = model();
        model.general.terms.modifier_names = names;
        let shown = page(&content(), &state(&model), &model);
        let split = find(&shown, &shown.id.child("split"));
        let hint = find(
            find(split, &split.id.child("shown")),
            &split.id.child("shown").child("reorder-hint"),
        )
        .accessible_name
        .as_ref()
        .expect("the hint has text")
        .resolve(&english());
        assert!(hint.contains(&format!("{alt} + ")), "{names:?}: {hint}");
        assert_eq!(
            hint.contains("Alt"),
            names != ModifierNames::Glyphs,
            "{names:?}: {hint}"
        );
    }
}
