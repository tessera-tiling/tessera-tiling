// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
/// Render only key names and safe reasons, never a source line's value.
pub fn file_warnings(window: &NodeId, lines: &[String]) -> TreeNode {
    use crate::preferences::problems::label;
    let id = sheet_id(window, "file-warnings");
    let entries = lines.iter().enumerate().map(|(index, line)| {
        TreeNode::new(id.keyed("entry", index.to_string()), NodeKind::Note)
            .with_text(TextRef::verbatim(line.clone()))
    });
    sheet(
        window,
        "file-warnings",
        label("ui-problem-file"),
        entries.chain([button(confirm_button_id(&id), label("ui-problem-reread"))]),
    )
}
