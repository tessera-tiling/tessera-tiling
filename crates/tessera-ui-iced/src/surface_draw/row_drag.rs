// SPDX-License-Identifier: GPL-3.0-or-later
//! A cycle row dragged over the others: the pointer's steps and the line marking where it lands.

use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::TranslationTable as _;
use tessera_ui::toolkit::names::Measure;
use tessera_ui_tables::iced::IcedTable;

use super::{Item, Msg, Widget};

/// A cycle row the reader is dragging, and the row under the pointer, if any.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RowDrag {
    pub node: NodeId,
    pub over: Option<NodeId>,
}

/// What the pointer did to a cycle row.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Drag {
    Grab(NodeId),
    Over(NodeId),
    Out(NodeId),
}

/// What a surface reports: a control's input, a text being typed, or a step of a row drag.
#[derive(Clone, Debug)]
pub(crate) enum Report {
    Hover(NodeId, bool),
    Control(Msg),
    /// The box of a stepper reads this text, which does not count yet.
    Typing(NodeId, String),
    Drag(Drag),
}

/// The insertion line of `drag`: on the edge of the row under the pointer where the dragged row
/// lands, above it when it lies before the dragged row and below it otherwise.
pub(crate) fn drop_line(items: &[Item], drag: &RowDrag) -> Option<(u32, u32, u32, u32)> {
    let frame = |id: &NodeId| {
        items
            .iter()
            .find(|item| &item.id == id && matches!(item.widget, Widget::CycleRow(_)))
            .map(|item| item.frame)
    };
    let over = drag.over.as_ref().filter(|over| **over != drag.node)?;
    let (x, y, width, height) = frame(over)?;
    let line = IcedTable.metric(Measure::DropLine);
    let top = if y < frame(&drag.node)?.1 {
        y
    } else {
        y + height - line
    };
    Some((x, top, width, line))
}
