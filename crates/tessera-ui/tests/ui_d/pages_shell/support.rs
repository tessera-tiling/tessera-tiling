// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

pub(crate) use tessera_ui_test_support::test_support::TestTable as Table;

pub(crate) fn sidebar_column() -> u32 {
    Table.metric(Measure::SidebarWidth)
}

pub(crate) fn header_height() -> u32 {
    Table.text(Text::Title)
}

pub(crate) fn outline(node: &TreeNode, depth: usize, out: &mut String) {
    let text = node.text.as_ref().map_or("", |text| text.id.as_str());
    writeln!(
        out,
        "{}{} {:?} {:?} {text}",
        "  ".repeat(depth),
        node.id,
        node.kind,
        node.role
    )
    .unwrap();
    for (place, option) in node.options.iter().enumerate() {
        let mark = if node.selected == Some(place) {
            '*'
        } else {
            '-'
        };
        writeln!(
            out,
            "{}{mark} {} {}",
            "  ".repeat(depth + 1),
            option.key,
            option.text.id
        )
        .unwrap();
    }
    for child in &node.children {
        outline(child, depth + 1, out);
    }
}

pub(crate) fn all_sections() -> Tree {
    shell(|_| true, SectionId::Application, Some(true))
}

pub(crate) fn frames_in(tree: &Tree, width: u32) -> Vec<Frame> {
    let spec = WindowSpec::PREFERENCES;
    let viewport = spec.viewport(Size {
        width,
        height: spec.height(),
    });
    solve(
        tree,
        &Table,
        viewport,
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, limit| Size {
            width: limit,
            height: 20,
        },
    )
}

pub(crate) fn frame_of<'a>(frames: &'a [Frame], id: &NodeId) -> Option<&'a Frame> {
    frames.iter().find(|frame| &frame.id == id)
}

/// `node` and every id below it, read from the tree's own children.
pub(crate) fn within(node: &TreeNode) -> HashSet<NodeId> {
    let mut ids = HashSet::from([node.id.clone()]);
    for child in &node.children {
        ids.extend(within(child));
    }
    ids
}

pub(crate) fn window_header() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("header")
}

pub(crate) struct Plain;

impl Profile for Plain {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = 3;

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

pub(crate) fn realize_shell(tree: &Tree, placement: Placement<'_>) -> Vec<Call> {
    let mut realizer = Realizer::new(RecordingFactory::default());
    realizer
        .realize(
            tree,
            &DrawnValues::DEFAULT,
            &Localizer::with_locale("en"),
            placement,
        )
        .expect("the shell realizes");
    realizer.factory().calls()
}

pub(crate) fn created(calls: &[Call]) -> Vec<(NodeId, usize)> {
    calls
        .iter()
        .filter_map(|call| match call {
            Call::Create { id, index, .. } => Some((id.clone(), *index)),
            Call::Update { .. } => None,
            other => panic!("a first realization only creates and updates, saw {other:?}"),
        })
        .collect()
}

pub(crate) fn place_of(made: &[(NodeId, usize)], id: &NodeId) -> Option<usize> {
    made.iter()
        .find(|(made, _)| made == id)
        .map(|(_, index)| *index)
}

/// The description in the head of the page of `section`, as the tree carries it.
pub(crate) fn described(
    model: &tessera_ui::preferences::PreferencesModel,
    section: SectionId,
) -> TextRef {
    use tessera_ui::preferences::pages::shell::{headed, page_head_line};
    let page = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
        .keyed("page", section.id());
    let tree = Tree::new(headed(
        TreeNode::new(page.clone(), NodeKind::Group),
        section,
        model,
        None,
    ))
    .expect("the head is nested under the page");
    let node = tree
        .get(&page_head_line(&page).child("description"))
        .unwrap_or_else(|| panic!("{section:?} has no description"));
    assert_eq!(node.kind, NodeKind::Note);
    node.text.clone().expect("the description has a text")
}
