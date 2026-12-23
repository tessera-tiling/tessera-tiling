// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

pub(crate) const RELATED: u32 = tessera_ui::toolkit::design_values::DesignValues::spacing(
    tessera_ui::toolkit::names::Spacing::Related,
);
pub(crate) const LINE_HEIGHT: u32 =
    tessera_ui::toolkit::design_values::DesignValues::text(tessera_ui::toolkit::names::Text::Body);

pub(crate) use tessera_ui_test_support::test_support::TestTable as Table;

pub(crate) fn window() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

pub(crate) fn content() -> NodeId {
    window().child("content")
}

pub(crate) fn row(
    app: &str,
    title: Option<&str>,
    window: u64,
    area: u32,
    output: Option<u32>,
) -> OpenWindowRow {
    OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        app: app.to_owned(),
        instance: String::new(),
        title: title.map(str::to_owned),
        placement: Some(WindowPlacement {
            output,
            state: if window.is_multiple_of(2) {
                tessera_ui::preferences::PlacementState::Floating
            } else {
                tessera_ui::preferences::PlacementState::Tiled
            },
            ..WindowPlacement::new(tessera_core::layout::WindowId::new(window), area)
        }),
        workspace: Some(area),
    }
}

pub(crate) fn areas() -> Vec<(u32, String)> {
    vec![
        (0, "Work".to_owned()),
        (1, "Dev".to_owned()),
        (2, "Home".to_owned()),
    ]
}

pub(crate) fn rows() -> Vec<OpenWindowRow> {
    vec![
        row("Firefox", Some("Docs"), 10, 0, None),
        row("Terminal", Some("tessera"), 11, 0, None),
        row("Editor", None, 12, 1, None),
        row("Firefox", Some("Inbox"), 13, 2, None),
    ]
}

pub(crate) fn model() -> PreferencesModel {
    PreferencesModel::new(&Localizer::with_locale("en"))
}

/// The page of a session whose monitors narrow nothing, as most scenes have it.
pub(crate) fn page(
    content: &NodeId,
    state: &AreasState,
    model: &PreferencesModel,
    unavailable: Option<TextRef>,
    moved: Option<&AreaMoveOutcome>,
) -> TreeNode {
    page_with(
        content,
        state,
        model,
        &MonitorTabs::default(),
        unavailable,
        moved,
    )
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
    let name = node
        .accessible_name
        .as_ref()
        .map(|name| format!(" name={}", text_of(name)))
        .unwrap_or_default();
    let symbol = node
        .symbol
        .map(|symbol| format!(" symbol={symbol:?}"))
        .unwrap_or_default();
    let look = if node.look == Look::Plain {
        String::new()
    } else {
        format!(" look={:?}", node.look)
    };
    writeln!(
        out,
        "{}{} {:?} {:?} {:?} {text}{name}{symbol}{look}",
        "  ".repeat(depth),
        node.id,
        node.kind,
        node.role,
        node.level
    )
    .unwrap();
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

pub(crate) fn kinds(node: &TreeNode) -> Vec<NodeKind> {
    node.children.iter().map(|child| child.kind).collect()
}

pub(crate) fn monitor_rows() -> Vec<OpenWindowRow> {
    vec![
        row("Firefox", Some("Docs"), 10, 0, Some(7)),
        row("Terminal", Some("tessera"), 11, 0, Some(9)),
    ]
}

pub(crate) fn one_monitor() -> (AreasState, PreferencesModel) {
    let mut model = model();
    model.monitor_sizes.insert(7, (2560, 1440));
    model.focused_output = Some(7);
    let mut state = AreasState::new(areas(), &monitor_rows()[..1], 0);
    state.use_monitors(vec![(7, "Left".to_owned())]);
    (state, model)
}

pub(crate) fn two_monitors() -> (AreasState, PreferencesModel) {
    let mut model = model();
    model.monitor_sizes.insert(7, (2560, 1440));
    model.focused_output = Some(7);
    let mut state = AreasState::new(areas(), &monitor_rows(), 0);
    state.use_monitors(vec![(7, "Left".to_owned()), (9, "Right".to_owned())]);
    (state, model)
}

pub(crate) fn moved_with_undo() -> (AreasState, AreaMoveOutcome) {
    let mut state = AreasState::new(areas(), &rows(), 0);
    state.toggle(tessera_core::layout::WindowId::new(10));
    state.set_destination(Some(2));
    let plan = state.plan_move();
    let outcome = state.record_move(&plan, &[]);
    (state, outcome)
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

pub(crate) fn every_scene() -> Vec<TreeNode> {
    let (one_monitor, one_model) = one_monitor();
    let (two_monitors, two_model) = two_monitors();
    let model = model();
    let mut selected = AreasState::new(areas(), &rows(), 0);
    selected.set_filter(AreaFilter::Area(0));
    selected.toggle(tessera_core::layout::WindowId::new(10));
    selected.toggle(tessera_core::layout::WindowId::new(12));
    let mut searching = AreasState::new(areas(), &rows(), 0);
    searching.set_query("zzz");
    let (moved, outcome) = moved_with_undo();
    let mut refused = AreasState::new(areas(), &rows(), 0);
    refused.toggle(tessera_core::layout::WindowId::new(10));
    refused.set_destination(Some(2));
    let plan = refused.plan_move();
    let failure = refused.record_move(&plan, &[tessera_core::layout::WindowId::new(10)]);
    vec![
        page(&content(), &one_monitor, &one_model, None, None),
        page(&content(), &two_monitors, &two_model, None, None),
        page(&content(), &selected, &model, None, None),
        page(&content(), &searching, &model, None, None),
        page(
            &content(),
            &AreasState::new(areas(), &[], 0),
            &model,
            None,
            None,
        ),
        page(&content(), &moved, &model, None, Some(&outcome)),
        page(&content(), &refused, &model, None, Some(&failure)),
        page(
            &content(),
            &moved,
            &model,
            unavailable(&OpenWindows::Failed("x".to_owned())),
            None,
        ),
    ]
}

/// One card holding `count` tiled windows of the area shown.
pub(crate) fn tiled_card(count: u64) -> AreasState {
    AreasState::new(
        areas(),
        &(0..count)
            .map(|index| row("App", None, 2 * index + 1, 0, None))
            .collect::<Vec<_>>(),
        0,
    )
}

pub(crate) fn miniature_of(
    model: &PreferencesModel,
    state: &AreasState,
) -> tessera_ui::toolkit::component::Miniature {
    let page = page(&content(), state, model, None, None);
    let board = find(&page, &page.id.child("board"));
    let card = &board.children[0];
    find(card, &card.id.child("thumbnail"))
        .miniature
        .clone()
        .expect("the miniature carries what every library draws")
}

/// The model of a session that moves windows to monitors only, with the follow-to-area switch
/// standing at `follow_area`.
pub(crate) fn monitor_moves(follow_area: bool) -> PreferencesModel {
    let mut model = model();
    model.monitor_move_targets = vec![(7, "Left".to_owned()), (9, "Right".to_owned())];
    model
        .general
        .unavailable
        .insert("workspaces.assignments".into(), "Cannot move".into());
    model.general.follow_space_thrown_windows = follow_area;
    model
}

/// The follow group of the page and the page's last child, `None` for the group when the page
/// declares none.
pub(crate) fn follow_group(model: &PreferencesModel) -> (Option<TreeNode>, NodeId) {
    let page = page(
        &content(),
        &AreasState::new(areas(), &rows(), 0),
        model,
        None,
        None,
    );
    let last = page
        .children
        .last()
        .expect("the page has children")
        .id
        .clone();
    let group = page
        .children
        .into_iter()
        .find(|child| child.id.to_string().ends_with("/on-move"));
    (group, last)
}
