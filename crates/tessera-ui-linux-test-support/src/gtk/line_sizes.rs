// SPDX-License-Identifier: GPL-3.0-or-later
//! The sizes of the text runs that have no peer of their own.

use gtk4::prelude::*;
use tessera_ui::toolkit::component::{NodeKind, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::Size;

/// The size of the title run `node` of a titled row or group, `width` wide. The title has no
/// peer of its own: it is the first label `parent`, the peer of the row, draws. A list row
/// draws it between its block pads, which the core takes off the run again.
pub fn title_run(node: &TreeNode, parent: &gtk4::Widget, width: u32) -> Option<Size> {
    if node.id.name() != Some("title") {
        return None;
    }
    let label = super::descendants(parent)
        .into_iter()
        .find_map(|widget| widget.downcast::<gtk4::Label>().ok())?;
    let for_width = i32::try_from(width).unwrap_or(i32::MAX);
    let natural = |orientation, for_size| label.measure(orientation, for_size).1.max(0);
    Some(Size {
        width: natural(gtk4::Orientation::Horizontal, -1).min(for_width) as u32,
        height: natural(gtk4::Orientation::Vertical, for_width) as u32
            + if node.kind == NodeKind::ListRow {
                2 * DrawnValues::list_row().padding.block
            } else {
                0
            },
    })
}

/// The last line Pango breaks `widget`, a wrapping label, to in `width`, as the wrapping layout
/// reads it to run an inline phrase on; `None` for any other widget. Every GTK-based
/// inventory (GTK and Adwaita) answers
/// [`last_line`](tessera_ui_test_support::conformance::PeerInventory::last_line) with it.
pub fn wrapped_last_line(widget: gtk4::Widget, width: u32) -> Option<Size> {
    let label = widget
        .downcast::<gtk4::Label>()
        .ok()
        .filter(gtk4::Label::wraps)
        .filter(|label| label.direction() != gtk4::TextDirection::Rtl)?;
    let layout = label.layout().copy();
    layout.set_width(i32::try_from(width).ok()? * gtk4::pango::SCALE);
    let (_, line) = layout
        .line_readonly(layout.line_count() - 1)?
        .pixel_extents();
    Some(Size {
        width: u32::try_from(line.width()).ok()?,
        height: u32::try_from(line.height()).ok()?,
    })
}
