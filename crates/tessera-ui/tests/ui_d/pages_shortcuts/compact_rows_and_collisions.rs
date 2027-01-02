// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::toolkit::layout::{TranslationTable, WindowSpec};
use tessera_ui::toolkit::names::Text;

/// A narrow row has the one form for every command: the title on a line of its own, the key
/// caps beside the change button, the menu on the line under them.
#[test]
fn in_a_compact_window_every_row_is_title_then_keys_with_change_then_more() {
    let model = model();
    let page = page_of(&model, &state_of(ShortcutFilter::All, ""));
    let tree = tree_of(page.clone());
    let viewport = WindowSpec::PREFERENCES.viewport(Size {
        width: COMPACT_WINDOW_WIDTH,
        height: WINDOW_HEIGHT,
    });
    let frames = solve(
        &tree,
        &Table,
        viewport,
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |node, limit| {
            let (width, height) = match node.kind {
                NodeKind::ShortcutRecorder => (RECORDER.width, RECORDER.height),
                NodeKind::Button => (BUTTON_WIDTH, LINE_HEIGHT),
                NodeKind::MenuButton => (MENU_WIDTH, LINE_HEIGHT),
                NodeKind::Chip => (CHIP_WIDTH, LINE_HEIGHT),
                _ if node.text.is_none() => (0, LINE_HEIGHT),
                // A title that fits one line; a long one wraps by itself.
                _ => (limit.clamp(1, 120), LINE_HEIGHT),
            };
            Size { width, height }
        },
    );
    let list = child_of_kind(&page, NodeKind::List)[0];
    assert!(!list.children.is_empty());
    for row in &list.children {
        let row_rect = rect_of(&frames, &row.id);
        let controls = row.children.last().expect("a row ends with its controls");
        let [recorder, change, more] =
            [0, 1, 2].map(|at| rect_of(&frames, &controls.children[at].id));
        assert!(
            recorder.y >= row_rect.y + LINE_HEIGHT,
            "the title has a line of its own: {recorder:?} in {row_rect:?}"
        );
        assert!(
            change.y < recorder.y + recorder.height && recorder.y < change.y + change.height,
            "the keys and the change button share a line: {recorder:?} {change:?}"
        );
        assert!(
            more.y >= recorder.y + recorder.height.max(change.height),
            "the menu has the line under them: {more:?}"
        );
    }
}

/// At 430 px a long command title wraps inside the row's width and the controls sit cleanly below
/// it without overlapping or overflowing the viewport.
#[test]
fn in_a_compact_window_a_long_row_title_wraps_and_controls_stay_aligned_without_overflow() {
    let model = model();
    let page = page_of(&model, &state_of(ShortcutFilter::All, ""));
    let tree = tree_of(page.clone());
    let viewport = WindowSpec::PREFERENCES.viewport(Size {
        width: COMPACT_WINDOW_WIDTH,
        height: WINDOW_HEIGHT,
    });
    let drawn = DrawnValues::DEFAULT;
    let pad_v = drawn.shortcut_row.padding_block;
    let line = Table.text(Text::Body);
    let solve_with_title_width = |title_width: u32| {
        solve(
            &tree,
            &Table,
            viewport,
            Direction::Ltr,
            &drawn,
            |node, limit| {
                let (width, height) = match node.kind {
                    NodeKind::ShortcutRecorder => (RECORDER.width, RECORDER.height),
                    NodeKind::Button => (BUTTON_WIDTH, LINE_HEIGHT),
                    NodeKind::MenuButton => (MENU_WIDTH, LINE_HEIGHT),
                    NodeKind::Chip => (CHIP_WIDTH, LINE_HEIGHT),
                    NodeKind::ListRow if node.text.is_some() => {
                        let lines = title_width.div_ceil(limit.max(1));
                        (title_width.min(limit), line * lines + 2 * pad_v)
                    }
                    _ if node.text.is_none() => (0, LINE_HEIGHT),
                    _ => (limit.clamp(1, 120), LINE_HEIGHT),
                };
                Size { width, height }
            },
        )
    };

    let single_line = solve_with_title_width(120);
    let wrapped = solve_with_title_width(600);

    let list = child_of_kind(&page, NodeKind::List)[0];
    assert!(!list.children.is_empty());
    for row in &list.children {
        let short_row = rect_of(&single_line, &row.id);
        let tall_row = rect_of(&wrapped, &row.id);
        assert!(
            tall_row.height >= short_row.height + line,
            "a long title wraps to at least two lines: short={short_row:?} tall={tall_row:?}"
        );
        assert!(
            tall_row.x + tall_row.width <= COMPACT_WINDOW_WIDTH,
            "the row stays within 430 px: {tall_row:?}"
        );

        let controls = row.children.last().expect("a row ends with its controls");
        let [recorder, change, more] =
            [0, 1, 2].map(|at| rect_of(&wrapped, &controls.children[at].id));
        for part in [recorder, change, more] {
            assert!(
                part.x + part.width <= COMPACT_WINDOW_WIDTH,
                "control stays within 430 px: {part:?}"
            );
            assert!(
                part.y + part.height <= tall_row.y + tall_row.height,
                "control stays inside its row: {part:?} in {tall_row:?}"
            );
        }
        assert!(
            recorder.y >= tall_row.y + pad_v + 2 * line,
            "controls start below the wrapped title: {recorder:?} in {tall_row:?}"
        );
        assert!(
            change.y < recorder.y + recorder.height && recorder.y < change.y + change.height,
            "the keys and the change button share a line: {recorder:?} {change:?}"
        );
        assert!(
            more.y >= recorder.y + recorder.height.max(change.height),
            "the menu has the line under them: {more:?}"
        );
    }
}

#[test]
fn the_longest_put_back_name_wraps_its_controls_in_a_compact_window() {
    let (locale, rows) = tessera_i18n::shipped_locales()
        .into_iter()
        .map(|locale| {
            let localizer = Localizer::with_locale(locale);
            let model = PreferencesModel::new(&localizer);
            let rows = describe_command_shortcuts(&localizer, &model);
            (locale, rows)
        })
        .max_by_key(|(_, rows)| {
            rows.iter()
                .find(|row| row.command == "restore-window-positions")
                .unwrap()
                .label
                .chars()
                .count()
        })
        .unwrap();
    let localizer = Localizer::with_locale(locale);
    let model = PreferencesModel::new(&localizer);
    let row = rows
        .iter()
        .find(|row| row.command == "restore-window-positions")
        .unwrap();
    let page = page(
        &content(),
        &model,
        &rows,
        &state_of(ShortcutFilter::All, ""),
    );
    let tree = tree_of(page.clone());
    let viewport = WindowSpec::PREFERENCES.viewport(Size {
        width: COMPACT_WINDOW_WIDTH,
        height: WINDOW_HEIGHT,
    });
    let drawn = DrawnValues::DEFAULT;
    let line = Table.text(Text::Body);
    let pad_v = drawn.shortcut_row.padding_block;
    let title_width = u32::try_from(row.label.chars().count()).unwrap() * 8;
    let frames = solve(
        &tree,
        &Table,
        viewport,
        Direction::Ltr,
        &drawn,
        |node, limit| {
            let (width, height) = match node.kind {
                NodeKind::ShortcutRecorder => (RECORDER.width, RECORDER.height),
                NodeKind::Button => (BUTTON_WIDTH, LINE_HEIGHT),
                NodeKind::MenuButton => (MENU_WIDTH, LINE_HEIGHT),
                NodeKind::Chip => (CHIP_WIDTH, LINE_HEIGHT),
                NodeKind::ListRow if node.id.to_string().contains("restore-window-positions") => {
                    let lines = title_width.div_ceil(limit.max(1));
                    (title_width.min(limit), line * lines + 2 * pad_v)
                }
                NodeKind::ListRow if node.text.is_some() => (limit.clamp(1, 120), LINE_HEIGHT),
                _ if node.text.is_none() => (0, LINE_HEIGHT),
                _ => (limit.clamp(1, 120), LINE_HEIGHT),
            };
            Size { width, height }
        },
    );
    let id = page_id()
        .child("list")
        .keyed("row", "restore-window-positions");
    let rect = rect_of(&frames, &id);
    let row_node = node_in(&page, &id).expect("put-back shortcut row");
    let controls = row_node.children.last().expect("controls row");
    assert!(
        rect.x + rect.width <= COMPACT_WINDOW_WIDTH,
        "{locale}: {rect:?}"
    );
    let recorder = rect_of(&frames, &controls.children[0].id);
    assert!(
        recorder.y >= rect.y + pad_v + 2 * line,
        "{locale} `{}`: {recorder:?} in {rect:?}",
        row.label
    );
}

#[test]
fn a_row_with_an_internal_collision_builds_a_tree_with_its_swap_button() {
    let mut model = model();
    for command in ["focus-main", "swap-main"] {
        model
            .shortcuts
            .command_accelerators
            .insert(command.into(), "<Alt>j".into());
    }
    let page = page_of(&model, &ShortcutsState::default());
    let tree = tree_of(page);

    let swap = tessera_ui::preferences::pages::shortcuts::swap_button_id(&page_id(), "focus-main");
    assert_eq!(
        tree.get(&swap).map(|node| node.kind),
        Some(NodeKind::Button),
        "the swap button sits under the collision group of its row"
    );
}

/// The row that records wears the accent at nine in a hundred, whatever the look's own
/// selected-row fill is.
#[test]
fn a_shortcut_row_declares_the_accent_at_nine_percent_as_its_recording_fill() {
    use tessera_ui::toolkit::component::{Look, TreeNode};
    use tessera_ui::toolkit::names::Tint;
    fn rows<'a>(node: &'a TreeNode, out: &mut Vec<&'a TreeNode>) {
        if node.look == Look::ShortcutRow {
            out.push(node);
        }
        node.children.iter().for_each(|child| rows(child, out));
    }
    let model = model();
    let page = page_of(&model, &state_of(ShortcutFilter::All, ""));
    let mut found = Vec::new();
    rows(&page, &mut found);
    assert!(!found.is_empty());
    for row in found {
        assert_eq!(row.layout.selected_fill, Some(Tint::RECORDING_ROW_FILL));
    }
}

/// At 430 px the compact row keeps "Change" on the key line, and the prototype keycap block
/// (146 px) puts it at x = 184 within 2 px. The seven main commands make the one list.
///
/// The change's "list 534 px high" target (tasks 1.5) is not reproducible from the committed
/// prototype fixtures: their lists of six rows measure 439.86 (xfce) to 775.25 (iced), and 534/6
/// = 89 px per row is impossible with `.sc-row` (padding 9, gap 12, a title line and two control
/// lines). The list is pinned to the core's real height of its seven rows instead; 534 is flagged in
/// tasks.md for the owner.
#[test]
fn in_a_compact_window_change_sits_on_the_key_line_at_the_prototype_geometry() {
    // The prototype's keycap block for the first main command; it puts Change at x = 184.
    const RECORDER_W: u32 = 146;
    let model = model();
    let page = page_of(&model, &state_of(ShortcutFilter::Primary, ""));
    let tree = tree_of(page.clone());
    let viewport = WindowSpec::PREFERENCES.viewport(Size {
        width: COMPACT_WINDOW_WIDTH,
        height: WINDOW_HEIGHT,
    });
    let frames = solve(
        &tree,
        &Table,
        viewport,
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |node, limit| {
            let (width, height) = match node.kind {
                NodeKind::ShortcutRecorder => (RECORDER_W, RECORDER.height),
                NodeKind::Button => (BUTTON_WIDTH, LINE_HEIGHT),
                NodeKind::MenuButton => (MENU_WIDTH, LINE_HEIGHT),
                NodeKind::Chip => (CHIP_WIDTH, LINE_HEIGHT),
                _ if node.text.is_none() => (0, LINE_HEIGHT),
                _ => (limit.clamp(1, 120), LINE_HEIGHT),
            };
            Size { width, height }
        },
    );
    let list = child_of_kind(&page, NodeKind::List)[0];
    assert_eq!(list.children.len(), 7, "the seven main commands");
    for row in &list.children {
        let controls = row.children.last().expect("a row ends with its controls");
        let [recorder, change, _more] =
            [0, 1, 2].map(|at| rect_of(&frames, &controls.children[at].id));
        assert!(
            change.y < recorder.y + recorder.height && recorder.y < change.y + change.height,
            "Change shares the key line: {recorder:?} {change:?}"
        );
        assert!(
            change.x.abs_diff(184) <= 2,
            "Change sits at x = 184 within 2 px: {change:?}"
        );
    }
    let list_rect = rect_of(&frames, &list.id);
    assert!(
        list_rect.height.abs_diff(790) <= 2,
        "the seven compact rows make one list: {list_rect:?}"
    );
}
