// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

pub(crate) use tessera_ui_test_support::test_support::TestTable as Table;

/// A profile whose single choice is a radio group up to `FEW` options.
pub(crate) struct Few<const FEW: usize>;

impl<const FEW: usize> Profile for Few<FEW> {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = FEW;

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

/// Every single choice is a radio group.
pub(crate) type Radios = Few<{ usize::MAX }>;

pub(crate) const RELATED: u32 = 9;
pub(crate) const LINE_HEIGHT: u32 = 20;

pub(crate) fn window() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

pub(crate) fn content() -> NodeId {
    window().child("content")
}

pub(crate) fn pages() -> Vec<PreferencesPage> {
    let mut draft = PreferencesDraft::for_locale("en");
    draft.model.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    draft.pages(&Localizer::with_locale("en"))
}

pub(crate) fn page(section: SectionId) -> PreferencesPage {
    pages()
        .into_iter()
        .find(|page| page.section == section)
        .unwrap_or_else(|| panic!("{section:?} is offered"))
}

/// The pages whose every control is titled by a catalog entry, with their rows (the rest title
/// a control by its own text, which no catalog holds).
pub(crate) fn titled_pages() -> Vec<(PreferencesPage, Vec<TreeNode>)> {
    pages()
        .into_iter()
        .filter(|page| {
            page.controls
                .iter()
                .all(|control| control.label_id.is_some())
        })
        .filter_map(|page| {
            rows::<Radios>(&content(), &page)
                .ok()
                .map(|nodes| (page, nodes))
        })
        .collect()
}

pub(crate) fn built(section: SectionId) -> Vec<TreeNode> {
    rows::<Radios>(&content(), &page(section))
        .expect("every control of the page has a catalog title")
}

/// One line per node: id, kind and text, then the value, the option chosen and a disabled
/// mark when the node declares one.
pub(crate) fn outline(node: &TreeNode, depth: usize, out: &mut String) {
    let text = node.text.as_ref().map_or("", |text| text.id.as_str());
    write!(
        out,
        "{}{} {:?} {text}",
        "  ".repeat(depth),
        node.id,
        node.kind
    )
    .unwrap();
    if node.state != NodeState::None {
        write!(out, " = {:?}", node.state).unwrap();
    }
    if let Some(selected) = node.selected {
        write!(out, " selected={selected}").unwrap();
    }
    if !node.enabled {
        out.push_str(" disabled");
    }
    out.push('\n');
    for child in &node.children {
        outline(child, depth + 1, out);
    }
}

pub(crate) fn outlined(nodes: &[TreeNode]) -> String {
    let mut out = String::new();
    for node in nodes {
        outline(node, 0, &mut out);
    }
    out
}

/// A window with the content page that holds `rows`.
pub(crate) fn tree_of(rows: Vec<TreeNode>) -> Tree {
    let page = TreeNode::new(content(), NodeKind::Page).with_children(rows);
    let root = TreeNode::new(window(), NodeKind::Window).with_child(page);
    Tree::new(root).expect("the ids are unique and nested")
}

pub(crate) fn frames_of(tree: &Tree) -> Vec<Frame> {
    let viewport = Viewport {
        size: Size {
            width: 700,
            height: 2000,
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

pub(crate) fn rect_of(frames: &[Frame], id: &NodeId) -> Rect {
    frames
        .iter()
        .find(|frame| &frame.id == id)
        .unwrap_or_else(|| panic!("{id} has a frame"))
        .rect
}

/// Checks every single choice of the titled pages against `P`; returns how many are radios
/// and how many are one popup.
pub(crate) fn single_choices<P: Profile>() -> (usize, usize) {
    let (mut radios, mut popups) = (0, 0);
    for page in pages() {
        let Ok(nodes) = rows::<P>(&content(), &page) else {
            continue;
        };
        let tree = tree_of(nodes);
        for control in page.controls.iter().filter(|control| {
            matches!(control.kind, ControlKind::Radio | ControlKind::Choice)
                && !control.options.is_empty()
                && !is_workspace_row(&control.id)
        }) {
            let editor = tree
                .get(&rows_page::control_id(&content(), control))
                .unwrap();
            if control.kind == ControlKind::Radio && control.options.len() <= P::FEW_OPTIONS {
                assert_eq!(editor.kind, NodeKind::Group, "{}", control.id);
                radios += 1;
            } else {
                let popup = match editor.kind {
                    NodeKind::Group => tree.get(&editor.id.child("popup")).unwrap(),
                    NodeKind::Choice => editor,
                    kind => panic!("{} has popup editor kind {kind:?}", control.id),
                };
                assert_eq!(popup.kind, NodeKind::Choice, "{}", control.id);
                assert!(popup.children.is_empty(), "{}", control.id);
                let keys: Vec<&str> = popup.options.iter().map(|o| o.key.as_str()).collect();
                let labels: Vec<&str> = control
                    .options
                    .iter()
                    .map(|o| o.label_id.as_str())
                    .collect();
                assert_eq!(keys, labels, "{}", control.id);
                popups += 1;
            }
        }
    }
    (radios, popups)
}

/// The row of every single choice that is a pop-up under `Few<0>` and has a help line on
/// some option, with its page.
pub(crate) fn popup_controls() -> Vec<(PreferencesPage, usize)> {
    pages()
        .into_iter()
        .filter(|page| rows::<Few<0>>(&content(), page).is_ok())
        .flat_map(|page| {
            let at: Vec<usize> = page
                .controls
                .iter()
                .enumerate()
                .filter(|(_, control)| {
                    matches!(control.kind, ControlKind::Radio | ControlKind::Choice)
                        && !is_workspace_row(&control.id)
                        && control
                            .options
                            .iter()
                            .any(|option| option.description_id.is_some())
                })
                .map(|(at, _)| at)
                .collect();
            at.into_iter().map(move |at| (page.clone(), at))
        })
        .collect()
}

pub(crate) fn control_id(page: &PreferencesPage, at: usize) -> NodeId {
    tessera_ui::preferences::pages::rows::control_id(&content(), &page.controls[at])
}

pub(crate) fn help_id(page: &PreferencesPage, at: usize) -> NodeId {
    popup_help_id(&content(), &page.controls[at])
}

/// Every control of the titled pages that has an editor, with that node, built for `P`.
pub(crate) fn editors<P: Profile>() -> Vec<(SectionControlDescriptor, TreeNode)> {
    let mut out = Vec::new();
    for page in pages() {
        let Ok(nodes) = rows::<P>(&content(), &page) else {
            continue;
        };
        let tree = tree_of(nodes);
        for (at, control) in page.controls.iter().enumerate() {
            if control.kind != ControlKind::Note
                && !drawn_by_page(&control.id)
                && !is_header_control(&control.id)
            {
                let editor = tree.get(&control_id(&page, at)).unwrap().clone();
                out.push((control.clone(), editor));
            }
        }
    }
    out
}

pub(crate) fn of_kind(kind: ControlKind) -> Vec<(SectionControlDescriptor, TreeNode)> {
    let found: Vec<_> = editors::<Radios>()
        .into_iter()
        .filter(|(control, _)| control.kind == kind)
        .collect();
    assert!(!found.is_empty(), "a page has a {kind:?}");
    found
}

/// The single choices with options, built for `P`.
pub(crate) fn choices<P: Profile>() -> Vec<(SectionControlDescriptor, TreeNode)> {
    let found: Vec<_> = editors::<P>()
        .into_iter()
        .filter(|(control, _)| {
            matches!(control.kind, ControlKind::Radio | ControlKind::Choice)
                && !control.options.is_empty()
        })
        .collect();
    assert!(!found.is_empty(), "a page has a single choice");
    found
}
