// SPDX-License-Identifier: GPL-3.0-or-later
//! How the WinUI painter lays out the page parts the core already declares.
//!
//! The painter calls these functions. Tests call the same functions on the
//! trees the pages build, so a host can check the layout without WinUI.

use tessera_ui::toolkit::component::{HeadingLevel, NodeKind, TextArg, TextRef, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Align, Axis, TranslationTable, shown};
use tessera_ui::toolkit::names::Measure;
use tessera_ui_tables::windows::Win32Translation;

/// One monitor node of the topology: the size the map draws it at.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedMonitor {
    pub id: NodeId,
    pub width: f64,
    pub height: f64,
}

/// One topology selector: its monitor nodes in order, to flow in centred lines inside
/// `column_width`. The scope line is the footer of the card that holds it. The chips are
/// these nodes, not a second tab row.
#[derive(Clone, Debug, PartialEq)]
pub struct MonitorPaint {
    pub column_width: f64,
    pub nodes: Vec<PlacedMonitor>,
}

/// The width a page `window` wide gives its content, in logical pixels: what a sidebar of the width
/// `sidebar` and the side padding leave, never over the page column. The narrow page has no sidebar.
pub fn page_room(window: u32, sidebar: Option<u32>, drawn: &DrawnValues) -> u32 {
    let (sidebar, side) = match sidebar {
        Some(sidebar) => (sidebar, drawn.page_padding),
        None => (0, drawn.page_padding_compact),
    };
    window
        .saturating_sub(sidebar + 2 * side)
        .min(Win32Translation.metric(Measure::PageColumnMaxWidth))
}

/// The width of each star column of a row `room` wide: `asked` is the width each part asks for,
/// `None` for a part that shares what the others and the `gap` between parts leave.
pub fn star_room(room: u32, gap: u32, asked: &[Option<u32>]) -> u32 {
    let fixed: u32 = asked.iter().flatten().sum();
    let gaps = gap * u32::try_from(asked.len().saturating_sub(1)).unwrap_or(0);
    let stars = asked.iter().filter(|part| part.is_none()).count();
    room.saturating_sub(fixed + gaps) / u32::try_from(stars.max(1)).unwrap_or(1)
}

/// A star column must still hold readable copy after the fixed controls are measured.
pub fn needs_stack(room: u32, fixed: u32, gap: u32) -> bool {
    tessera_ui::toolkit::layout::row_needs_stack(
        room,
        fixed,
        gap,
        Win32Translation.metric(Measure::MinTextWidth),
    )
}

/// The finished string a verbatim text carries, when it has one.
pub fn verbatim(text: &TextRef) -> Option<&str> {
    if text.id != "ui-verbatim" {
        return None;
    }
    text.args.iter().find_map(|(name, arg)| match arg {
        TextArg::Data(value) if *name == "value" => Some(value.as_str()),
        _ => None,
    })
}

/// The topology of `node`, or `None` when the node is not that selector.
pub fn monitor_paint(node: &TreeNode) -> Option<MonitorPaint> {
    let topology = node.monitor_topology.as_ref()?;
    let column_width = f64::from(Win32Translation.metric(Measure::PageColumnMaxWidth));
    let nodes = topology
        .monitors
        .iter()
        .filter_map(|monitor| {
            let chip = node.children.iter().find(|child| {
                child.kind == NodeKind::Chip
                    && child.id.key("monitor") == Some(monitor.id.to_string().as_str())
            })?;
            let (width, height) = monitor.node_size();
            Some(PlacedMonitor {
                id: chip.id.clone(),
                width,
                height,
            })
        })
        .collect();
    Some(MonitorPaint {
        column_width,
        nodes,
    })
}

/// The note under `chip`, when a sibling explains it.
pub fn description_note<'a>(chip: &TreeNode, siblings: &'a [TreeNode]) -> Option<&'a TreeNode> {
    if chip.kind != NodeKind::Chip {
        return None;
    }
    let id = chip.described_by.first()?;
    siblings
        .iter()
        .find(|note| note.id == *id && note.kind == NodeKind::Note && note.text.is_some())
}

/// Whether `node` is the description already drawn under a sibling chip.
pub fn is_consumed_description(node: &TreeNode, siblings: &[TreeNode]) -> bool {
    siblings
        .iter()
        .any(|chip| description_note(chip, siblings).is_some_and(|note| note.id == node.id))
}

/// Whether `node` is a title of the Preferences page. The window has no title of its own, so this
/// heading takes the native page-title size instead of its semantic text role.
pub fn is_page_title(node: &TreeNode) -> bool {
    node.id.surface() == Surface::Preferences
        && matches!(node.kind, NodeKind::Info | NodeKind::Note)
        && node.heading == Some(HeadingLevel::One)
        && node.text.is_some()
}

/// Whether `node` is a titled row: a group whose own text is the title its children trail.
pub fn is_titled_row(node: &TreeNode) -> bool {
    node.kind == NodeKind::Group
        && tessera_ui::toolkit::layout::container_hints(node, false, &DrawnValues::DEFAULT).trail
        && node.text.is_some()
}

/// Whether `node` lays out along `axis` one shown part and no title of its own. On a horizontal
/// line a stack would offer that part unbounded width, so text that wraps runs past the page;
/// the line takes the part alone, in the width the page has.
pub fn is_lone_part(node: &TreeNode, axis: Axis, compact: bool) -> bool {
    axis == Axis::Horizontal
        && node.text.is_none()
        && node
            .children
            .iter()
            .filter(|child| {
                shown(child, compact) && !is_consumed_description(child, &node.children)
            })
            .count()
            == 1
}

/// The index of the first child of the run of buttons that ends the line of `node` laid out
/// along `axis`, when its layout puts its buttons at the end: that button and every child
/// after it stand against the end, as the core's solver places them.
pub fn end_run(node: &TreeNode, axis: Axis) -> Option<usize> {
    if axis != Axis::Horizontal
        || tessera_ui::toolkit::layout::container_hints(node, false, &DrawnValues::DEFAULT).buttons
            != Some(Align::End)
    {
        return None;
    }
    node.children
        .iter()
        .position(|child| child.kind == NodeKind::Button)
}

fn shares_height(part: &TreeNode, compact: bool) -> bool {
    use tessera_ui::toolkit::layout::{SharedExtent, child_form};
    matches!(
        child_form(&part.layout, compact).shared_extent,
        Some(SharedExtent::Height | SharedExtent::Both)
    )
}

/// Minimum heights for native peers. Measure each visible part once, keeping the
/// positions in a column independent. WinUI can still grow an automatic row.
pub fn shared_heights(
    root: &TreeNode,
    compact: bool,
    measure: impl Fn(&TreeNode) -> u32,
) -> std::collections::HashMap<NodeId, u32> {
    use tessera_ui::toolkit::layout::shared_groups;

    let mut heights = std::collections::HashMap::new();
    for mut parts in shared_groups(root, compact) {
        parts.retain(|part| shown(part, compact) && shares_height(part, compact));
        if parts.len() < 2 {
            continue;
        }
        let tallest = parts
            .iter()
            .map(|part| measure(part))
            .max()
            .unwrap_or_default();
        heights.extend(parts.into_iter().map(|part| (part.id.clone(), tallest)));
    }
    heights
}

/// Can the columns use one auto-sized header row without flattening other content?
pub fn shared_heading_row(node: &TreeNode, compact: bool) -> bool {
    use tessera_ui::toolkit::layout::{SizeRule, child_form, container_hints};

    let container = |item: &TreeNode| container_hints(item, compact, &DrawnValues::DEFAULT);

    container(node).axis == Axis::Horizontal
        && node.children.len() > 1
        && node.children.iter().all(|column| {
            let [heading, body] = column.children.as_slice() else {
                return false;
            };
            column.kind == NodeKind::Group
                && column.text.is_none()
                && container(column).axis == Axis::Vertical
                && child_form(&column.layout, compact).size == SizeRule::Fill
                && container(column).gap == container(&node.children[0]).gap
                && shown(column, compact)
                && shown(heading, compact)
                && shown(body, compact)
                && shares_height(heading, compact)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_ui::toolkit::id::Surface;

    fn page_title(surface: Surface) -> TreeNode {
        TreeNode::new(
            NodeId::root(surface).child("head").child("title"),
            NodeKind::Info,
        )
        .with_text(TextRef::verbatim("title"))
        .with_heading(HeadingLevel::One)
    }

    #[test]
    fn only_preferences_page_titles_use_the_window_title_size() {
        assert!(is_page_title(&page_title(Surface::Preferences)));
        assert!(!is_page_title(&page_title(Surface::Secondary)));
    }
}
