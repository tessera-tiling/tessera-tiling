// SPDX-License-Identifier: GPL-3.0-or-later
//! Grid columns, split cells and dialog sizes.

use super::*;

/// Whether a window `width` wide is in the compact form at the breakpoint `compact_width`:
/// the rule the core owns. A library reports the width it draws and the breakpoint it was
/// given, and is answered here: the library compares nothing.
pub const fn is_compact_at(width: u32, compact_width: u32) -> bool {
    width <= compact_width
}

/// How many columns a grid `width` wide holds: as many tracks of at least `minimum` (gap
/// `gap` between them) as fit, at least one, at most `max_columns`. An unbounded grid
/// (`u32::MAX`) is `auto-fit`: a track no card fills collapses, so fewer `cards` than columns
/// share the room. A capped one is `auto-fill`: empty tracks keep their width. The rule the
/// core owns; a library forwards the measures it draws and is answered here.
pub fn grid_columns(width: u32, gap: u32, minimum: u32, max_columns: u32, cards: usize) -> u32 {
    let fitting = width
        .saturating_add(gap)
        .checked_div(minimum.saturating_add(gap).max(1))
        .unwrap_or(1)
        .clamp(1, max_columns.max(1));
    if max_columns == u32::MAX {
        fitting.min(u32::try_from(cards).unwrap_or(u32::MAX).max(1))
    } else {
        fitting
    }
}

/// The width of one column of the Layouts split and of the table "Where to use" under it, in
/// logical pixels: half of the 704 px page column less half the 14 px gap between the columns
/// (`.split { grid-template-columns: 1fr 1fr; column-gap: 14px }`).
pub const SPLIT_COLUMN_WIDTH: u32 = 345;

/// Where a part of the Layouts split stands in the grid it is laid out in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SplitCell {
    pub row: u32,
    pub column: u32,
}

/// How the Layouts split (the cycle and the card of the layout shown, `Compact::Stack`) is laid
/// out: `stacked` puts the header, cycle list, hint and detail card in one column. In the wide form
/// the header and list share the first column, the hint and detail card the second. `max_width`
/// caps each column when they stand side by side; stacked, a column has no cap. A library
/// realizes the cells and decides none of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SplitCells {
    pub columns: u32,
    pub max_width: Option<u32>,
    pub title: SplitCell,
    pub gallery: SplitCell,
    pub hint: SplitCell,
    pub detail: SplitCell,
}

pub(super) const fn cell(row: u32, column: u32) -> SplitCell {
    SplitCell { row, column }
}

/// The cells of the Layouts split, stacked or side by side ([`SplitCells`]).
pub const fn split_cells(stacked: bool) -> SplitCells {
    if stacked {
        SplitCells {
            columns: 1,
            max_width: None,
            title: cell(0, 0),
            gallery: cell(1, 0),
            hint: cell(2, 0),
            detail: cell(3, 0),
        }
    } else {
        SplitCells {
            columns: 2,
            max_width: Some(SPLIT_COLUMN_WIDTH),
            title: cell(0, 0),
            gallery: cell(1, 0),
            hint: cell(0, 1),
            detail: cell(1, 1),
        }
    }
}

/// How many columns one line of the "Where to use" table has: the name of the area and one choice
/// for each of `choices` monitors, in one column when `stacked` (the compact form).
pub const fn where_line_columns(stacked: bool, choices: usize) -> usize {
    if stacked { 1 } else { 1 + choices }
}

/// What a dialog opens with, in logical pixels: its width, and the least height it takes
/// whatever its content shows at the moment (a taller content scrolls inside it). The node
/// declares both as names ([`LayoutSpec::size`], [`LayoutSpec::min_height`]); the library
/// converts the unit (E5) and decides nothing else. A zero width or height means the dialog
/// takes its content's.
pub fn dialog_size(layout: &LayoutSpec, table: &impl TranslationTable) -> Size {
    Size {
        width: match layout.size {
            SizeRule::Metric(measure) | SizeRule::AtMost(measure) => table.metric(measure),
            _ => 0,
        },
        height: layout.min_height.map_or(0, |measure| table.metric(measure)),
    }
}

/// [`dialog_size`] kept inside `area`, the room a dialog is limited to: the work area of the
/// output that holds the owner window, that is the output's room with what the system keeps
/// for its panels, task bar or dock taken out. A library reports that one rectangle, in
/// logical pixels, and chooses no other: it never falls back to the first or the main output
/// by its own rule. `None` is an owner on no output (no owner window, or the system names
/// none): the core then gives the declared size, as no room limits it.
///
/// A dialog wider than the area is as wide as it, and a dialog taller than the area (its least
/// height or its content) is as tall as it and keeps its width; what no longer fits scrolls
/// inside the dialog, in its peer, as a page does. A zero extent stays zero: the dialog takes
/// its content's, and no area invents one.
pub fn dialog_size_within(
    layout: &LayoutSpec,
    table: &impl TranslationTable,
    area: Option<Size>,
) -> Size {
    let size = dialog_size(layout, table);
    area.map_or(size, |area| Size {
        width: size.width.min(area.width),
        height: size.height.min(area.height),
    })
}

/// Resolves a dialog's intrinsic content size within the available area.
pub fn dialog_content_size_within(
    layout: &LayoutSpec,
    table: &impl TranslationTable,
    content: Size,
    area: Option<Size>,
) -> Size {
    let declared = dialog_size(layout, table);
    let size = Size {
        width: if declared.width == 0 {
            content.width
        } else {
            declared.width
        },
        // At least the declared height and as tall as the content; the area caps it, and what
        // is taller scrolls.
        height: content.height.max(declared.height),
    };
    area.map_or(size, |area| Size {
        width: size.width.min(area.width),
        height: size.height.min(area.height),
    })
}
