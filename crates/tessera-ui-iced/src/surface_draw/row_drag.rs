// SPDX-License-Identifier: GPL-3.0-or-later
//! A cycle row dragged over the others: the pointer's steps and the line marking where it lands.

pub(crate) use tessera_ui::toolkit::event::reorder::{Drag, RowDrag};
use tessera_ui::toolkit::event::reorder::{DropEdge, drop_edge};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::TranslationTable as _;
use tessera_ui::toolkit::names::Measure;
use tessera_ui_tables::iced::IcedTable;

use super::{Item, Msg, Widget};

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
    let over = drag.target()?;
    let (x, y, width, height) = frame(over)?;
    let line = IcedTable.metric(Measure::DropLine);
    let top = match drop_edge(i64::from(y), i64::from(frame(&drag.node)?.1)) {
        DropEdge::Top => y,
        DropEdge::Bottom => y + height - line,
    };
    Some((x, top, width, line))
}
