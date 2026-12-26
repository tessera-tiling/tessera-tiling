// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

pub(crate) const LINE_HEIGHT: u32 = 20;

pub(crate) use tessera_ui_test_support::test_support::TestTable as Table;

pub(crate) fn window() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

pub(crate) fn content() -> NodeId {
    window().child("content")
}

pub(crate) fn english() -> Localizer {
    Localizer::with_locale("en")
}

pub(crate) fn model() -> PreferencesModel {
    let mut model = PreferencesModel::new(&english());
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    model
}

pub(crate) fn state(model: &PreferencesModel) -> CycleState {
    CycleState::new(model, &english())
}

/// The page with no refusal and none of the generic rows of the section.
pub(crate) fn page(content: &NodeId, state: &CycleState, model: &PreferencesModel) -> TreeNode {
    layouts::page(content, state, model, &Refusals::default(), Vec::new())
}

/// Two named areas, each with its own layout.
pub(crate) fn per_area() -> PreferencesModel {
    let mut model = model();
    model.per_workspace_layouts = true;
    model.workspace_layout_rows = vec![
        WorkspaceLayoutRow {
            workspace: 0,
            name: "Work".to_owned(),
            layout: LayoutId::Tall,
        },
        WorkspaceLayoutRow {
            workspace: 1,
            name: String::new(),
            layout: LayoutId::Wide,
        },
    ];
    model
}

/// Two monitors, each keeping its own layout, with one cell saved apart.
pub(crate) fn per_monitor() -> PreferencesModel {
    let mut model = per_area();
    model.arrangement = ArrangementChoice::IndependentPerOutput;
    model.outputs = vec!["Left".to_owned(), "Right".to_owned()];
    model.workspace_output_layouts = vec![(1, "Right".to_owned(), LayoutId::Maximized)];
    model
}

/// Every layout in the cycle: the page has none left to add.
pub(crate) fn whole_cycle() -> PreferencesModel {
    let mut model = model();
    model.layouts.active_cycle = LayoutId::ALL.to_vec();
    model
}

pub(crate) fn text_of(text: &TextRef) -> String {
    let args: Vec<String> = text
        .args
        .iter()
        .map(|(name, arg)| match arg {
            TextArg::Count(count) => format!("{name}={count}"),
            TextArg::Data(data) => format!("{name}={data:?}"),
            TextArg::Shortcut(data) => format!("{name}={data:?}"),
            TextArg::Text(nested) => format!("{name}={}", text_of(nested)),
            TextArg::Lines(lines) => format!(
                "{name}=[{}]",
                lines.iter().map(text_of).collect::<Vec<_>>().join("|")
            ),
        })
        .collect();
    if args.is_empty() {
        text.id.clone()
    } else {
        format!("{}({})", text.id, args.join(", "))
    }
}

pub(crate) fn outline(node: &TreeNode, depth: usize, out: &mut String) {
    let text = node.text.as_ref().map(text_of).unwrap_or_default();
    write!(
        out,
        "{}{} {:?} {:?} {text}",
        "  ".repeat(depth),
        node.id,
        node.kind,
        node.role
    )
    .unwrap();
    if let Some(spoken) = &node.accessible_name {
        write!(out, " (spoken: {})", text_of(spoken)).unwrap();
    }
    if !node.options.is_empty() {
        write!(
            out,
            " [{} options, selected {:?}]",
            node.options.len(),
            node.selected
        )
        .unwrap();
    }
    if let Some(summary) = &node.summary {
        write!(out, " | {}", text_of(summary)).unwrap();
    }
    if node.state != NodeState::None {
        write!(out, " = {:?}", node.state).unwrap();
    }
    if !node.enabled {
        out.push_str(" (off)");
    }
    out.push('\n');
    for child in &node.children {
        outline(child, depth + 1, out);
    }
}

pub(crate) fn tree_of(page: TreeNode) -> Tree {
    let content = TreeNode::new(content(), NodeKind::Page).with_child(page);
    let root = TreeNode::new(window(), NodeKind::Window).with_child(content);
    Tree::new(root).expect("the ids are unique and nested")
}

pub(crate) fn frames_of(tree: &Tree) -> Vec<Frame> {
    frames_at(tree, 700)
}

/// The frames of `tree` in a window `width` wide in the wide form.
pub(crate) fn frames_at(tree: &Tree, width: u32) -> Vec<Frame> {
    let viewport = Viewport {
        size: Size { width, height: 500 },
        compact: false,
    };
    solve(
        tree,
        &Table,
        viewport,
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, limit| Size {
            width: 120.min(limit),
            height: LINE_HEIGHT,
        },
    )
}

/// The frames of `tree` in a window `width` wide in the compact form.
pub(crate) fn compact_frames_of(tree: &Tree, width: u32) -> Vec<Frame> {
    let viewport = Viewport {
        size: Size { width, height: 900 },
        compact: true,
    };
    solve(
        tree,
        &Table,
        viewport,
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, limit| Size {
            width: 120.min(limit),
            height: LINE_HEIGHT,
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

pub(crate) fn find<'a>(node: &'a TreeNode, id: &NodeId) -> &'a TreeNode {
    std::iter::once(node)
        .chain(node.children.iter())
        .find(|child| &child.id == id)
        .unwrap_or_else(|| panic!("{id} is declared"))
}

/// Every scene the page has: the plain cycle, areas with their own layout, monitors with
/// theirs, and the cycle that holds every layout.
pub(crate) fn every_scene() -> Vec<TreeNode> {
    let plain = model();
    let areas = per_area();
    let monitors = per_monitor();
    let whole = whole_cycle();
    let mut shown = state(&plain);
    shown.show(1);
    vec![
        page(&content(), &state(&plain), &plain),
        page(&content(), &shown, &plain),
        page(&content(), &state(&areas), &areas),
        page(&content(), &state(&monitors), &monitors),
        page(&content(), &state(&whole), &whole),
    ]
}

/// Every message the node and its descendants name, with the arguments each one is given.
pub(crate) fn texts(node: &TreeNode, out: &mut BTreeMap<String, Vec<(&'static str, bool)>>) {
    fn nested(text: &TextRef, out: &mut BTreeMap<String, Vec<(&'static str, bool)>>) {
        let args = text
            .args
            .iter()
            .map(|(name, arg)| (*name, matches!(arg, TextArg::Count(_))))
            .collect();
        out.insert(text.id.clone(), args);
        for (_, arg) in &text.args {
            if let TextArg::Text(inner) = arg {
                nested(inner, out);
            }
        }
    }
    for text in node
        .text
        .iter()
        .chain(node.accessible_name.iter())
        .chain(node.options.iter().map(|option| &option.text))
    {
        nested(text, out);
    }
    for child in &node.children {
        texts(child, out);
    }
}

pub(crate) fn page_without_refusal(model: &PreferencesModel) -> TreeNode {
    page(&content(), &state(model), model)
}
