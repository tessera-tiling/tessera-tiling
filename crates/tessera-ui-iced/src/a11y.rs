// SPDX-License-Identifier: GPL-3.0-or-later
//! The accessibility tree of a painted window: one AccessKit tree per pane, built from the
//! items the painter draws, and the neutral input an assistive-technology action stands for.
//! Pure: no platform adapter or window handle here.
//! Painted items follow paint order. The open menu groups its actions under one node.

use accesskit::{Action, Node, NodeId, Rect, Role, Toggled, TreeId, TreeInfo, TreeUpdate};
use tessera_ui::toolkit::component::{Live, Role as CoreRole};

use crate::input::IcedInput;
use crate::surface_draw::{Item, Msg, Widget};
use tessera_ui::toolkit::id::NodeId as CoreId;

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
/// a check box, a number drawn as a slider is a slider, a colour drawn as a field is a field.
pub(crate) const fn role(role: CoreRole, widget: &Widget) -> Role {
    match (role, widget) {
        (CoreRole::Switch, Widget::Check { .. }) => Role::CheckBox,
        (CoreRole::Button, Widget::Entry { .. }) => Role::TextInput,
        (_, Widget::Stepper { .. }) => Role::SpinButton,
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

/// The input that activates this item, including the neutral keyboard action of a row.
const fn press(item: &Item) -> Option<IcedInput> {
    use tessera_ui::toolkit::event::routing::{Activation, PressEdit};
    let input = if let Some(input) = item.style.row_activation {
        input
    } else {
        let activation = match &item.widget {
            Widget::Button(_) | Widget::Tab { .. } => Activation::Button,
            Widget::Switch(on) | Widget::Check { checked: on, .. } => Activation::Switch(*on),
            Widget::Radio { .. } => Activation::Radio,
            _ => return None,
        };
        activation.input()
    };
    Some(match input {
        PressEdit::Press => IcedInput::Press,
        PressEdit::Toggle(on) => IcedInput::Toggle(on),
    })
}

/// Whether the item is the window or dialog node the root stands for.
fn is_window(item: &Item) -> bool {
    matches!(
        item.semantics.role,
        Some(CoreRole::Window | CoreRole::Dialog)
    )
}

pub(crate) fn focusable(item: &Item) -> bool {
    item.enabled
        && item.semantics.role.is_some()
        && !is_window(item)
        && (press(item).is_some()
            || matches!(
                item.widget,
                Widget::Entry { .. }
                    | Widget::Slider { .. }
                    | Widget::Stepper { .. }
                    | Widget::Choice { .. }
            ))
}

pub(crate) fn focus_target(items: &[Item], target: NodeId) -> Option<&CoreId> {
    items
        .iter()
        .find(|item| focusable(item) && node_id(&item.id) == target)
        .map(|item| &item.id)
}

pub(crate) fn activate(items: &[Item], id: &CoreId) -> Option<Msg> {
    let item = items
        .iter()
        .find(|item| &item.id == id && focusable(item))?;
    press(item).map(|input| Msg(id.clone(), input))
}

/// The whole tree of one pane: the root (`Dialog` for a pane with a parent, else `Window`)
/// named by the core's window or dialog node, else `title`, and one child per item with a role.
pub(crate) fn tree(
    items: &[Item],
    title: &str,
    dialog: bool,
    focused: Option<&CoreId>,
) -> TreeUpdate {
    let mut focus = ROOT;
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
        if let Some(value) = &item.semantics.value {
            node.set_value(value.as_str());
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
            Widget::Slider {
                value,
                low,
                high,
                step,
                spoken,
            } => {
                if let Some(spoken) = spoken {
                    node.set_value(spoken.as_str());
                }
                node.set_min_numeric_value(f64::from(*low));
                node.set_max_numeric_value(f64::from(*high));
                node.set_numeric_value_step(f64::from(*step));
                node.set_numeric_value(f64::from(*value));
            }
            Widget::Stepper { number, text } => {
                node.set_value(text.as_str());
                node.set_min_numeric_value(f64::from(number.low));
                node.set_max_numeric_value(f64::from(number.high));
                node.set_numeric_value(f64::from(number.value));
            }
            _ => {}
        }
        if focusable(item) {
            node.add_action(Action::Focus);
            if focused == Some(&item.id) {
                focus = id;
            }
        }
        if item.enabled {
            if press(item).is_some() {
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
        focus,
    }
}

/// The popup is a sibling of the painted controls. Keep item identities across key presses.
pub(crate) fn menu(tree: &mut TreeUpdate, button: &CoreId, options: &[String], marked: usize) {
    let popup = button.child("menu");
    let id = node_id(&popup);
    let mut menu = Node::new(Role::Menu);
    tree.nodes[0].1.push_child(id);
    for (index, label) in options.iter().enumerate() {
        let child = node_id(&popup.keyed("item", index.to_string()));
        let mut item = Node::new(Role::MenuItem);
        item.set_label(label.as_str());
        menu.push_child(child);
        tree.nodes.push((child, item));
        if index == marked {
            tree.focus = child;
        }
    }
    tree.nodes.push((id, menu));
}

/// Focus moves in the shell without dispatching a click.
pub(crate) fn input(items: &[Item], target: NodeId, action: Action) -> Option<Msg> {
    if action != Action::Click {
        return None;
    }
    activate(items, focus_target(items, target)?)
}

/// The tree of the shortcuts panel: a dialog with a name, and one child for each cell that has
/// something to say. `focused` tells that the keyboard is on its control.
pub(crate) fn guide(title: &str, canvas: &tessera_ui::panel::Scene, focused: bool) -> TreeUpdate {
    let mut nodes = Vec::new();
    let mut focus = ROOT;
    for (id, cell) in guide_cells(canvas) {
        let mut node = Node::new(if cell.edit { Role::Button } else { Role::Label });
        node.set_label(cell.name.clone());
        node.set_bounds(Rect::new(
            f64::from(cell.x),
            f64::from(cell.y),
            f64::from(cell.x + cell.width),
            f64::from(cell.y + cell.height),
        ));
        if cell.edit {
            if focused {
                focus = id;
            }
            node.add_action(Action::Click);
        }
        nodes.push((id, node));
    }
    let mut root = Node::new(Role::Dialog);
    root.set_label(title);
    root.set_children(nodes.iter().map(|(id, _)| *id).collect::<Vec<_>>());
    nodes.insert(0, (ROOT, root));
    TreeUpdate {
        nodes,
        tree: Some(TreeInfo::new(ROOT)),
        tree_id: TreeId::ROOT,
        focus,
    }
}

fn guide_cells(
    canvas: &tessera_ui::panel::Scene,
) -> impl Iterator<Item = (NodeId, &tessera_ui::panel::Cell)> {
    canvas
        .cells
        .iter()
        .enumerate()
        .filter(|(_, cell)| !cell.name.is_empty())
        .map(|(n, cell)| (NodeId(ROOT.0 + 1 + n as u64), cell))
}

/// Whether an assistive technology pressed the one control of the shortcuts panel.
pub(crate) fn guide_press(
    canvas: &tessera_ui::panel::Scene,
    target: NodeId,
    action: Action,
) -> bool {
    action == Action::Click && guide_cells(canvas).any(|(id, cell)| cell.edit && id == target)
}

#[cfg(test)]
mod tests;
