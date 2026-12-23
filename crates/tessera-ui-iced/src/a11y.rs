// SPDX-License-Identifier: GPL-3.0-or-later
//! The accessibility tree of a painted window: one AccessKit tree per pane, built from the
//! items the painter draws, and the neutral input an assistive-technology action stands for.
//! Pure: no platform adapter or window handle here.
//! shortcut: the tree is flat in paint order (the core's tree order); nest it when a
//! screen-reader check asks for the core's depth.

use accesskit::{Action, Node, NodeId, Rect, Role, Toggled, TreeId, TreeInfo, TreeUpdate};
use tessera_ui::toolkit::component::{Live, Role as CoreRole};

use crate::input::IcedInput;
use crate::surface_draw::{Item, Msg, Widget};

pub(crate) mod adapter;

/// The window itself; no painted item hashes to it in practice (64-bit FNV of a node id).
pub(crate) const ROOT: NodeId = NodeId(0);

/// A stable id of the core node id, so a repaint keeps the identity a reader holds.
pub(crate) fn node_id(id: &tessera_ui::toolkit::id::NodeId) -> NodeId {
    let hash = id
        .to_string()
        .bytes()
        .fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        });
    NodeId(hash.max(1))
}

/// The AccessKit role of a core role as `widget` draws it: a switch with the check-box look is
/// a check box, a number drawn as a slider is a slider.
pub(crate) const fn role(role: CoreRole, widget: &Widget) -> Role {
    match (role, widget) {
        (CoreRole::Switch, Widget::Check { .. }) => Role::CheckBox,
        (_, Widget::Slider { .. }) | (CoreRole::SpinButton, _) => Role::Slider,
        (CoreRole::Window, _) => Role::Window,
        (CoreRole::Region, _) => Role::Region,
        (CoreRole::Navigation, _) => Role::Navigation,
        (CoreRole::NavigationItem, _) => Role::Tab,
        (CoreRole::Search, _) => Role::SearchInput,
        (CoreRole::Group, _) => Role::Group,
        (CoreRole::List, _) => Role::List,
        (CoreRole::ListItem, _) => Role::ListItem,
        (CoreRole::Switch, _) => Role::Switch,
        (CoreRole::ComboBox, _) => Role::ComboBox,
        (CoreRole::RadioButton, _) => Role::RadioButton,
        (CoreRole::TextField, _) => Role::TextInput,
        (CoreRole::Button, _) => Role::Button,
        (CoreRole::Link, _) => Role::Link,
        (CoreRole::Label, _) => Role::Label,
        (CoreRole::Image, _) => Role::Image,
        (CoreRole::Status, _) => Role::Status,
        (CoreRole::Alert, _) => Role::Alert,
        (CoreRole::Table, _) => Role::Table,
        (CoreRole::Dialog, _) => Role::Dialog,
        (CoreRole::Menu, _) => Role::Menu,
        (CoreRole::MenuItem, _) => Role::MenuItem,
        (CoreRole::Separator, _) => Role::Splitter,
    }
}

/// The input a pointer press on `widget` sends; `None` for a widget a press does not act on.
const fn press(widget: &Widget) -> Option<IcedInput> {
    match widget {
        Widget::Button(_) | Widget::Tab { .. } => Some(IcedInput::Press),
        Widget::Switch(on) | Widget::Check { checked: on, .. } => Some(IcedInput::Toggle(!*on)),
        Widget::Radio { .. } => Some(IcedInput::Toggle(true)),
        _ => None,
    }
}

/// Whether the item is the window or dialog node the root stands for.
fn is_window(item: &Item) -> bool {
    matches!(
        item.semantics.role,
        Some(CoreRole::Window | CoreRole::Dialog)
    )
}

/// The whole tree of one pane: the root (`Dialog` for a pane with a parent, else `Window`)
/// named by the core's window or dialog node, else `title`, and one child per item with a role.
pub(crate) fn tree(items: &[Item], title: &str, dialog: bool) -> TreeUpdate {
    let mut nodes = Vec::new();
    let mut children = Vec::new();
    let mut name = None;
    for item in items {
        let Some(core) = item.semantics.role else {
            continue;
        };
        if is_window(item) {
            if name.is_none() && !item.semantics.name.is_empty() {
                name = Some(item.semantics.name.clone());
            }
            continue;
        }
        let id = node_id(&item.id);
        let mut node = Node::new(role(core, &item.widget));
        if !item.semantics.name.is_empty() {
            // AccessKit reads the words of a label from its value.
            if node.role() == Role::Label {
                node.set_value(item.semantics.name.clone());
            } else {
                node.set_label(item.semantics.name.clone());
            }
        }
        if let Some(description) = &item.semantics.description {
            node.set_description(description.as_str());
        }
        if let Some(open) = item.semantics.expanded {
            node.set_expanded(open);
        }
        if let Some(chosen) = item.semantics.selected {
            node.set_selected(chosen);
        }
        node.set_author_id(item.id.to_string());
        let (x, y, width, height) = item.frame;
        node.set_bounds(Rect::new(
            f64::from(x),
            f64::from(y),
            f64::from(x + width),
            f64::from(y + height),
        ));
        match &item.widget {
            Widget::Switch(on)
            | Widget::Check { checked: on, .. }
            | Widget::Radio { selected: on, .. } => {
                node.set_toggled(if *on { Toggled::True } else { Toggled::False });
            }
            Widget::Tab { open, .. } => node.set_selected(*open),
            _ => {}
        }
        if item.enabled {
            if press(&item.widget).is_some() {
                node.add_action(Action::Click);
            }
        } else {
            node.set_disabled();
        }
        match item.semantics.live {
            Some(Live::Polite) => node.set_live(accesskit::Live::Polite),
            Some(Live::Assertive) => node.set_live(accesskit::Live::Assertive),
            None => {}
        }
        children.push(id);
        nodes.push((id, node));
    }
    let mut root = Node::new(if dialog { Role::Dialog } else { Role::Window });
    root.set_label(name.unwrap_or_else(|| title.to_owned()));
    root.set_children(children);
    nodes.insert(0, (ROOT, root));
    TreeUpdate {
        nodes,
        tree: Some(TreeInfo::new(ROOT)),
        tree_id: TreeId::ROOT,
        focus: ROOT,
    }
}

/// The control output an assistive technology's `action` on `target` stands for: the input a
/// pointer press on that item sends. `Focus` and every other action do nothing (the core owns
/// focus), as does an action on a disabled or unknown node.
pub(crate) fn input(items: &[Item], target: NodeId, action: Action) -> Option<Msg> {
    if action != Action::Click {
        return None;
    }
    let item = items
        .iter()
        .find(|item| item.semantics.role.is_some() && node_id(&item.id) == target)?;
    if !item.enabled {
        return None;
    }
    press(&item.widget).map(|input| Msg(item.id.clone(), input))
}

#[cfg(test)]
mod tests;
