// SPDX-License-Identifier: GPL-3.0-or-later
//! The rows of a page tree, as the Layouts and About lists draw them: a read-only projection of
//! the tree the window controller shows. The core declares the page; this module only reads its
//! nodes into the rows the QML delegates take (title, help line, control kind, group). It holds
//! no state and decides nothing.

use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::component::{GroupFrame, Look, NodeKind as ShellKind, Tree, TreeNode};
use tessera_ui::toolkit::factory::note_text;
use tessera_ui::toolkit::id::NodeId;

/// One row of a page, as the tree declares it: the node of the row, the control under it and
/// the group it sits in.
#[derive(Clone, Debug)]
pub struct PageRow {
    /// The node of the row: the heading of a group, the row itself or the note under it.
    pub node: NodeId,
    /// The node of the control under the row; `None` for a heading and for a note.
    pub control: Option<NodeId>,
    /// The kind of the control the row holds; the kind of a group for a heading.
    pub kind: ShellKind,
    /// The title the row shows, as the catalog words it.
    pub title: String,
    /// The help line under the title, as the catalog words it.
    pub description: String,
    /// Whether the reader can act on the row's control.
    pub enabled: bool,
    /// Whether the row carries a picture.
    pub has_diagram: bool,
    /// The catalog id of the group the row sits in.
    pub group: Option<String>,
    /// The anchor the search names the row by.
    pub anchor: Option<String>,
    /// Where the row sits in the rows of the page: its name is its place in the list.
    pub position: usize,
}

/// What a row shows, as the row of the page says it.
#[derive(Clone, Debug)]
pub struct RowData {
    /// The kind of the control the row holds.
    pub kind: ShellKind,
    /// The title the row shows.
    pub title: String,
    /// The help line under the title.
    pub description: String,
    /// The anchor the search names the row by.
    pub anchor: Option<String>,
    /// Whether the reader can act on the row.
    pub enabled: bool,
}

impl PageRow {
    /// What the row shows, as the page's row says it.
    #[must_use]
    pub fn data(&self) -> RowData {
        RowData {
            kind: self.kind,
            title: self.title.clone(),
            description: self.description.clone(),
            anchor: self.anchor.clone(),
            enabled: self.enabled,
        }
    }
}

/// The kind of the control `node` of a row: a pop-up with help and a column of radios are
/// groups the tree wraps around the control the reader acts on.
pub fn control_kind(node: &TreeNode) -> ShellKind {
    if node.look == Look::Command {
        return ShellKind::Entry;
    }
    if node.kind != ShellKind::Group {
        return node.kind;
    }
    if node
        .children
        .iter()
        .any(|child| child.kind == ShellKind::Choice)
    {
        return ShellKind::Choice;
    }
    let radio = |option: &TreeNode| {
        option
            .children
            .iter()
            .any(|part| part.kind == ShellKind::Radio)
    };
    if node.children.iter().any(radio) {
        return ShellKind::Radio;
    }
    ShellKind::Group
}

/// The command field a list row declares inside its line.
fn command_control(node: &TreeNode) -> Option<&TreeNode> {
    node.children.iter().find_map(|child| {
        (child.look == Look::Command)
            .then_some(child)
            .or_else(|| command_control(child))
    })
}

/// The rows of the tree, in the order the page shows them: the heading of each group, then
/// the rows under it.
pub fn rows_of_tree(tree: &Tree, localizer: &Localizer) -> Vec<PageRow> {
    let title = |node: &TreeNode| {
        node.text
            .as_ref()
            .map(|text| text.resolve(localizer))
            .unwrap_or_default()
    };
    let description = |node: &TreeNode| {
        node.children
            .iter()
            .find(|child| child.id == node.id.child("description"))
            .and_then(|child| child.text.as_ref())
            .map(|text| text.resolve(localizer))
            .unwrap_or_default()
    };
    // The explanation of a row's control: the text of the notes the core declares it described by
    // (the help line drawn under it; a box's own description is its unit, drawn beside it).
    let explanation = |control: Option<&TreeNode>| {
        control
            .and_then(|control| note_text(tree, control, localizer))
            .unwrap_or_default()
    };
    let described: std::collections::HashSet<NodeId> = tree
        .nodes()
        .map(|node| node.id.child("description"))
        .collect();
    let layouts = tree.root().id.key("page") == Some(tessera_ui::SectionId::Layouts.id());
    // The Layouts panel draws its cycle and the card beside it, "Where to use" and the
    // custom-layouts subtrees itself (`LayoutGalleryPanel.qml`, `WhereToUse.qml`): the list
    // leaves those subtrees out, all but the card of the resize step, which it draws as a row.
    let apart: Vec<&NodeId> = tree
        .nodes()
        .filter(|node| layouts && matches!(node.id.name(), Some("split" | "where" | "custom")))
        .map(|node| &node.id)
        .collect();
    let step = tessera_ui::preferences::pages::layouts::main_pane_card(&tree.root().id);
    let about = tree.root().id.key("page") == Some(tessera_ui::SectionId::About.id());
    let mut rows = Vec::new();
    for node in tree.nodes() {
        if !(node.id == step || node.id.is_under(&step))
            && apart
                .iter()
                .any(|root| node.id == **root || node.id.is_under(root))
        {
            continue;
        }
        let group = node.id.key("group").map(str::to_owned);
        // The About page draws its session and hidden-capability cards itself (`SessionCard`,
        // the hidden card): its list holds the rows of the log group only.
        if about && matches!(group.as_deref(), Some("session" | "hidden")) {
            continue;
        }
        match node.kind {
            // A framed group is a titled list. A headed group with no children is only the
            // title over that list (`.group>h3`), so it is a heading too.
            ShellKind::Group
                if node.frame == GroupFrame::Framed
                    || (node.look == Look::Headed
                        && node.text.is_some()
                        && node.children.is_empty()) =>
            {
                rows.push(PageRow {
                    node: node.id.clone(),
                    control: None,
                    kind: ShellKind::Group,
                    title: title(node),
                    description: description(node),
                    enabled: true,
                    has_diagram: false,
                    group,
                    anchor: None,
                    position: rows.len(),
                });
            }
            ShellKind::ListRow => {
                let child = node
                    .children
                    .iter()
                    .find(|child| {
                        child.id == node.id.child("control") || child.id.key("control").is_some()
                    })
                    .or_else(|| {
                        node.children
                            .iter()
                            .find(|child| child.kind == ShellKind::Button)
                    })
                    .or_else(|| command_control(node));
                // A row without a text of its own declares it in its `copy` group: the name over
                // the line that says more (a monitor's name over its width).
                let copy = self::child(Some(node), "copy").map_or(&[][..], |copy| &copy.children);
                let copied = |kind: ShellKind| {
                    copy.iter()
                        .find(|part| part.kind == kind)
                        .map(title)
                        .unwrap_or_default()
                };
                let own = title(node);
                rows.push(PageRow {
                    node: node.id.clone(),
                    control: child.map(|child| child.id.clone()),
                    kind: child.map_or(ShellKind::Info, control_kind),
                    title: if own.is_empty() {
                        copied(ShellKind::Info)
                    } else {
                        own
                    },
                    description: match explanation(child) {
                        text if text.is_empty() => copied(ShellKind::Note),
                        text => text,
                    },
                    enabled: child.is_none_or(|child| child.enabled && child.look != Look::Command),
                    has_diagram: node
                        .children
                        .iter()
                        .any(|child| child.kind == ShellKind::Diagram),
                    group,
                    anchor: child.and_then(|child| child.anchor.clone()),
                    position: rows.len(),
                });
            }
            // A help line under a control, and the description of a note, are drawn with their
            // row: only a note the page declares itself (`note:<id>`) is a row.
            ShellKind::Note if described.contains(&node.id) || node.id.key("note").is_none() => {}
            ShellKind::Note => rows.push(PageRow {
                node: node.id.clone(),
                control: None,
                kind: ShellKind::Info,
                title: title(node),
                description: description(node),
                enabled: true,
                has_diagram: false,
                group,
                anchor: node.id.key("note").map(str::to_owned),
                position: rows.len(),
            }),
            _ => {}
        }
    }
    rows
}

/// The text of the node `node` names, in the language of the window.
pub(crate) fn text_of(
    node: Option<&tessera_ui::toolkit::component::TreeNode>,
    localizer: &Localizer,
) -> String {
    node.and_then(|node| node.text.as_ref())
        .map(|text| text.resolve(localizer))
        .unwrap_or_default()
}

/// The child of `node` called `name` (`row.child("unit")` in the tree).
pub(crate) fn child<'a>(
    node: Option<&'a tessera_ui::toolkit::component::TreeNode>,
    name: &'static str,
) -> Option<&'a tessera_ui::toolkit::component::TreeNode> {
    let node = node?;
    let id = node.id.child(name);
    node.children.iter().find(|child| child.id == id)
}

/// The value the node shows: the text of an entry, the number of a number row, the state of a
/// switch, or the option a choice holds.
pub(crate) fn value_of(
    node: Option<&tessera_ui::toolkit::component::TreeNode>,
    localizer: &Localizer,
) -> String {
    use tessera_ui::toolkit::component::NodeState;
    let Some(node) = node else {
        return String::new();
    };
    match &node.state {
        NodeState::Text(text) => text.clone(),
        NodeState::Number(number) => number
            .draft
            .clone()
            .unwrap_or_else(|| number.value.to_string()),
        NodeState::Checked(on) => on.to_string(),
        NodeState::None => match node.selected {
            Some(selected) => node
                .options
                .get(selected)
                .map(|option| option.text.resolve(localizer))
                .unwrap_or_default(),
            None => String::new(),
        },
    }
}

/// The pop-up of a choice row: the control itself, or the one it wraps with its help line.
pub(crate) fn popup_of(control: Option<&TreeNode>) -> Option<&TreeNode> {
    let control = control?;
    if matches!(control.kind, NodeKind::Choice | NodeKind::MenuButton) {
        return Some(control);
    }
    control
        .children
        .iter()
        .find(|child| matches!(child.kind, NodeKind::Choice | NodeKind::MenuButton))
}

/// The options of a column of radios, in order: the group of each holds its radio and, when it
/// has one, the help line.
pub(crate) fn radios_of(control: Option<&TreeNode>) -> Vec<&TreeNode> {
    control
        .map(|control| {
            control
                .children
                .iter()
                .filter(|option| {
                    option
                        .children
                        .iter()
                        .any(|part| part.kind == NodeKind::Radio)
                })
                .collect()
        })
        .unwrap_or_default()
}

pub(crate) fn radio_of(option: &TreeNode) -> Option<&TreeNode> {
    option
        .children
        .iter()
        .find(|part| part.kind == NodeKind::Radio)
}

/// The lower bound of the number the control holds; `0` when it holds none.
pub(crate) fn bound(control: Option<&tessera_ui::toolkit::component::TreeNode>, high: bool) -> u32 {
    use tessera_ui::toolkit::component::NodeState;
    match control.map(|control| &control.state) {
        Some(NodeState::Number(number)) => {
            if high {
                number.high
            } else {
                number.low
            }
        }
        _ => 0,
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::PreferencesModel;
    use tessera_ui::toolkit::component::{GroupFrame, Look, NodeKind as ShellKind};
    use tessera_ui::toolkit::drawn::DrawnValues;

    use super::rows_of_tree;
    use crate::preferences::app::QtApp;
    use crate::preferences::shell;
    use crate::preferences::window::Services;

    /// A heading row is made for each group the core declares framed, and for each headed
    /// group that is only a title over its list (`.group>h3`): a bare group with children
    /// only arranges them.
    #[test]
    fn framed_and_headed_groups_are_heading_rows() {
        let localizer = Rc::new(Localizer::with_locale(tessera_i18n::FALLBACK_LOCALE));
        let model = PreferencesModel::new(&localizer);
        let snapshot = model.clone();
        let services = Services::new(
            DrawnValues::DEFAULT,
            Rc::new(move || snapshot.clone()),
            Rc::new(|_| Ok(())),
        );
        let (_, pages) = QtApp::page_set(&services, &localizer);
        let (mut framed, mut bare) = (0, 0);
        for section in shell::sections(&model) {
            let Ok(page) = pages.open(section) else {
                continue;
            };
            let tree = page.tree();
            let groups = |frame| {
                tree.nodes()
                    .filter(|node| node.kind == ShellKind::Group && node.frame == frame)
                    .count()
            };
            let headings = rows_of_tree(tree, &localizer)
                .iter()
                .filter(|row| row.control.is_none() && row.kind == ShellKind::Group)
                .count();
            // A headed group with no children is only the title over its list, so it is a
            // heading too.
            let headed = tree
                .nodes()
                .filter(|node| {
                    node.kind == ShellKind::Group
                        && node.look == Look::Headed
                        && node.text.is_some()
                        && node.children.is_empty()
                })
                .count();
            // Layouts leaves out the framed "Where to use" group its panel draws itself.
            if section == tessera_ui::SectionId::Layouts {
                assert!(
                    headings < groups(GroupFrame::Framed) + headed,
                    "{section:?}"
                );
            } else {
                assert_eq!(headings, groups(GroupFrame::Framed) + headed, "{section:?}");
            }
            framed += groups(GroupFrame::Framed);
            bare += groups(GroupFrame::Bare);
        }
        assert!(framed > 0 && bare > 0, "the pages hold both frames");
    }
}
