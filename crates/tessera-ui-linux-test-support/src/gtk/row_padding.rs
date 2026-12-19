// SPDX-License-Identifier: GPL-3.0-or-later
//! The room a list row keeps above and below its words, however many lines they wrap to.

use gtk4::prelude::*;

/// Whether `widget` takes input of its own: its labels are the words of a control, not of
/// the row.
fn control(widget: &gtk4::Widget) -> bool {
    widget.is::<gtk4::Button>()
        || widget.is::<gtk4::MenuButton>()
        || widget.is::<gtk4::DropDown>()
        || widget.is::<gtk4::SpinButton>()
        || widget.is::<gtk4::Text>()
        || widget.is::<gtk4::Entry>()
        || widget.is::<gtk4::Switch>()
        || widget.is::<gtk4::Scale>()
        || widget.is::<gtk4::CheckButton>()
        || widget.is::<gtk4::ToggleButton>()
}

/// The labels under `root`, shown and not empty, that no control holds.
fn labels_outside_controls(root: &gtk4::Widget) -> Vec<gtk4::Label> {
    super::descendants(root)
        .into_iter()
        .filter_map(|widget| widget.downcast::<gtk4::Label>().ok())
        .filter(|label| label.is_mapped() && !label.text().is_empty())
        .filter(|label| {
            let mut above = label.parent();
            while let Some(widget) = above {
                if &widget == root {
                    return true;
                }
                if control(&widget) {
                    return false;
                }
                above = widget.parent();
            }
            false
        })
        .collect()
}

/// The title and description of `row`, if it is a list row: the `title` and `subtitle` of a
/// libadwaita row's header, or the texts of a toolkit `ListRow`, whose root holds first its
/// line, padded the same above and below, and the line first its texts, the title first.
fn words(row: &gtk4::Widget) -> Vec<gtk4::Label> {
    let first = row.first_child();
    if row.is::<gtk4::ListBoxRow>()
        && let Some(header) = first.as_ref().filter(|child| child.has_css_class("header"))
    {
        return labels_outside_controls(header)
            .into_iter()
            .filter(|label| label.has_css_class("title") || label.has_css_class("subtitle"))
            .collect();
    }
    if !row.is::<gtk4::Box>() {
        return Vec::new();
    }
    first
        .filter(|line| {
            line.is::<gtk4::Box>()
                && line.margin_top() > 0
                && line.margin_top() == line.margin_bottom()
        })
        .and_then(|line| line.first_child())
        .filter(|texts| {
            texts.is::<gtk4::Box>()
                && texts
                    .first_child()
                    .is_some_and(|title| title.is::<gtk4::Label>())
        })
        .map(|texts| labels_outside_controls(&texts))
        .unwrap_or_default()
}

/// Every list row of `page` keeps at least the core's row block padding
/// (`DrawnValues::list_row().padding.block`, one pixel of rounding spared) between its edges
/// and the text of its title and description, however many lines that text wraps to. `what`
/// names the case in the failure messages. Returns how many rows it checked.
pub fn assert_row_padding(page: &gtk4::Widget, what: &str) -> usize {
    let block = f32::from(
        u16::try_from(
            tessera_ui::toolkit::drawn::DrawnValues::list_row()
                .padding
                .block,
        )
        .unwrap_or(u16::MAX),
    );
    let mut tight = Vec::new();
    let mut rows = 0;
    for row in super::descendants(page)
        .into_iter()
        .filter(|widget| widget.is_mapped())
    {
        let Some(edges) = row.compute_bounds(&row) else {
            continue;
        };
        let words = words(&row);
        rows += usize::from(!words.is_empty());
        for label in words {
            let Some(text) = label.compute_bounds(&row) else {
                continue;
            };
            // The ink of the text, not the label's allocation: a label taller than its lines
            // centres them.
            let lines = label.layout().pixel_size().1 as f32;
            let top = text.y() + (text.height() - lines).max(0.0) * label.yalign();
            let above = top - edges.y();
            let below = edges.y() + edges.height() - (top + lines);
            if above < block - 1.0 || below < block - 1.0 {
                tight.push(format!(
                    "{:?}: {above:.0} px above, {below:.0} px below in a {:.0} px row",
                    label.text(),
                    edges.height()
                ));
            }
        }
    }
    assert!(
        tight.is_empty(),
        "{what}: every row keeps {block} px above and below its text: {tight:#?}"
    );
    rows
}
