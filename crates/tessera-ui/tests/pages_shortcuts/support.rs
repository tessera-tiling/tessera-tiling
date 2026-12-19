// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::toolkit::layout::WindowSpec;

pub(crate) use tessera_ui_test_support::test_support::TestTable as Table;

use super::*;

pub(crate) const WINDOW_WIDTH: u32 = 700;
pub(crate) const COMPACT_WINDOW_WIDTH: u32 = 430;
pub(crate) const WINDOW_HEIGHT: u32 = 2400;
pub(crate) const LINE_HEIGHT: u32 = 20;
pub(crate) const BUTTON_WIDTH: u32 = 64;
pub(crate) const MIN_ROW_HEIGHT: u32 = 44;
pub(crate) const MENU_WIDTH: u32 = 100;
pub(crate) const CHIP_WIDTH: u32 = 60;
pub(crate) const RECORDER: Size = Size {
    width: 120,
    height: 28,
};
pub(crate) const OWNER: &str = "Some App";

pub(crate) fn window() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

pub(crate) fn content() -> NodeId {
    window().child("content")
}

pub(crate) fn page_id() -> NodeId {
    tessera_ui::preferences::pages::shortcuts::page_id(&content())
}

pub(crate) fn english() -> Localizer {
    Localizer::with_locale("en")
}

pub(crate) fn model() -> PreferencesModel {
    PreferencesModel::new(&english())
}

pub(crate) fn rows_of(model: &PreferencesModel) -> Vec<CommandShortcutRow> {
    describe_command_shortcuts(&english(), model)
}

/// The state with the fold of the base combinations open.
pub(crate) fn bases_open() -> ShortcutsState {
    let mut state = ShortcutsState::default();
    state.folds.set(&page_id().child("bases"), true);
    state
}

pub(crate) fn page_of(model: &PreferencesModel, state: &ShortcutsState) -> TreeNode {
    page(&content(), model, &rows_of(model), state)
}

pub(crate) fn collision(command: &str) -> ShortcutCollisionRow {
    ShortcutCollisionRow {
        command: command.into(),
        accelerator: tessera_ui::preferences::chord::accelerator_of(
            tessera_ui::preferences::chord::ChordMods {
                super_key: true,
                ..Default::default()
            },
            tessera_ui::preferences::chord::ChordKey::Char('j'),
        )
        .expect("a named key"),
        owner: OWNER.into(),
    }
}

pub(crate) fn state_of(filter: ShortcutFilter, query: &str) -> ShortcutsState {
    ShortcutsState {
        filter,
        query: query.into(),
        ..ShortcutsState::default()
    }
}

pub(crate) fn args_of(text: &TextRef) -> String {
    text.args
        .iter()
        .map(|(name, value)| match value {
            TextArg::Count(count) => format!("{name}={count}"),
            TextArg::Text(inner) => format!("{name}=[{}{}]", inner.id, args_of(inner)),
            TextArg::Data(data) => format!("{name}={data:?}"),
            TextArg::Shortcut(data) => format!("{name}={data:?}"),
            TextArg::Lines(lines) => format!(
                "{name}=<{}>",
                lines
                    .iter()
                    .map(|line| line.id.clone())
                    .collect::<Vec<_>>()
                    .join("|")
            ),
        })
        .fold(String::new(), |mut out, arg| {
            let _ = write!(out, " {arg}");
            out
        })
}

pub(crate) fn outline(node: &TreeNode, depth: usize, out: &mut String) {
    let mut text = node.text.as_ref().map_or(String::new(), |text| {
        format!("{}{}", text.id, args_of(text))
    });
    if let Some(name) = &node.accessible_name {
        let _ = write!(text, " named={}{}", name.id, args_of(name));
    }
    if let Some(summary) = &node.summary {
        let _ = write!(text, " summary={}{}", summary.id, args_of(summary));
    }
    writeln!(
        out,
        "{}{} {:?} {:?} enabled={} {:?} {text}",
        "  ".repeat(depth),
        node.id,
        node.kind,
        node.level,
        node.enabled,
        node.state
    )
    .unwrap();
    for child in &node.children {
        outline(child, depth + 1, out);
    }
}

pub(crate) fn outlined(node: &TreeNode) -> String {
    let mut out = String::new();
    outline(node, 0, &mut out);
    out
}

pub(crate) fn tree_of(page: TreeNode) -> Tree {
    let content = TreeNode::new(content(), NodeKind::Page).with_child(page);
    let root = TreeNode::new(window(), NodeKind::Window).with_child(content);
    Tree::new(root).expect("the ids are unique and nested")
}

pub(crate) fn frames_of(tree: &Tree) -> Vec<Frame> {
    frames_in(
        tree,
        Viewport {
            size: Size {
                width: WINDOW_WIDTH,
                height: WINDOW_HEIGHT,
            },
            compact: false,
        },
        &Table,
    )
}

/// The frames in a window `COMPACT_WINDOW_WIDTH` wide, as the core's own window spec sizes it.
pub(crate) fn compact_frames_of(tree: &Tree) -> Vec<Frame> {
    let viewport = WindowSpec::PREFERENCES.viewport(Size {
        width: COMPACT_WINDOW_WIDTH,
        height: WINDOW_HEIGHT,
    });
    assert!(viewport.compact, "the window is in the compact form");
    frames_in(tree, viewport, &Table)
}

pub(crate) fn frames_in(
    tree: &Tree,
    viewport: Viewport,
    table: &impl TranslationTable,
) -> Vec<Frame> {
    solve(
        tree,
        table,
        viewport,
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |node, limit| {
            let (width, height) = match node.kind {
                NodeKind::ShortcutRecorder => (RECORDER.width, RECORDER.height),
                NodeKind::Chip => (CHIP_WIDTH, LINE_HEIGHT),
                NodeKind::Button => (BUTTON_WIDTH, LINE_HEIGHT),
                NodeKind::MenuButton => (MENU_WIDTH, LINE_HEIGHT),
                _ => (160, LINE_HEIGHT),
            };
            Size {
                width: width.min(limit),
                height,
            }
        },
    )
}

pub(crate) fn rect_of(frames: &[Frame], id: &NodeId) -> Rect {
    frames
        .iter()
        .find(|frame| &frame.id == id)
        .unwrap_or_else(|| panic!("{id} has a frame"))
        .rect
}

pub(crate) fn rows_in(page: &TreeNode) -> Vec<&TreeNode> {
    page.children
        .iter()
        .filter(|child| child.kind == NodeKind::List)
        .flat_map(|list| &list.children)
        .collect()
}

pub(crate) fn commands_in(page: &TreeNode) -> Vec<String> {
    rows_in(page)
        .into_iter()
        .map(|row| row.id.to_string())
        .collect()
}

pub(crate) fn child_of_kind(node: &TreeNode, kind: NodeKind) -> Vec<&TreeNode> {
    node.children
        .iter()
        .filter(|child| child.kind == kind)
        .collect()
}

/// The chips of the filters: the base combinations carry one more chip, outside this group.
pub(crate) fn filter_chips(page: &TreeNode) -> Vec<&TreeNode> {
    child_of_kind(
        node_in(page, &page_id().child("filter-row").child("filters"))
            .expect("the page has its filters"),
        NodeKind::Chip,
    )
}

pub(crate) fn recorder_of<'a>(page: &'a TreeNode, command: &str) -> &'a TreeNode {
    node_in(page, &row_id(command).child("controls").child("recorder"))
        .unwrap_or_else(|| panic!("{command} has a recorder"))
}

pub(crate) fn texts_shown(tree: &Tree, locale: &str) -> Vec<(NodeId, Option<String>)> {
    let mut realizer = Realizer::new(RecordingFactory::default());
    realizer
        .realize(
            tree,
            &DrawnValues::DEFAULT,
            &Localizer::with_locale(locale),
            Placement::Containers,
        )
        .expect("the page realizes");
    realizer
        .factory()
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            Call::Create { id, text, .. } => Some((id, text)),
            _ => None,
        })
        .collect()
}

pub(crate) fn row_id(command: &str) -> NodeId {
    page_id().child("list").keyed("row", command)
}

pub(crate) fn node_in<'a>(page: &'a TreeNode, id: &NodeId) -> Option<&'a TreeNode> {
    if page.id == *id {
        return Some(page);
    }
    page.children.iter().find_map(|child| node_in(child, id))
}
