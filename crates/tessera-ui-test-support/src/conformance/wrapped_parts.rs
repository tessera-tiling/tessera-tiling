// SPDX-License-Identifier: GPL-3.0-or-later
//! Two parts of the pages that wrap when a language is long: the line that names the places of a
//! layout, and the link beside the keys of the drag modifier. A provider reads them from its real
//! window; what is wrong with them is decided here.

use tessera_core::geometry::Rect;
use tessera_i18n::Localizer;

use crate::preferences::{CycleState, PreferencesModel, WorkspaceLayoutRow};

/// Areas that use one layout: names that fit anywhere, and together more than a line holds.
const AREAS: [&str; 12] = [
    "Mail", "Code", "Chat", "Music", "Notes", "Build", "Tests", "Photos", "Video", "Games",
    "Books", "Maps",
];

/// Gives `model` areas that all use the layout in use, and a drag modifier of two keys.
pub fn fill_wrapped_parts(model: &mut PreferencesModel) {
    model.per_workspace_layouts = true;
    model.workspace_layout_rows = (0..)
        .zip(AREAS)
        .map(|(workspace, name)| WorkspaceLayoutRow {
            workspace,
            name: name.to_owned(),
            layout: model.selected_layout,
        })
        .collect();
    model.shortcuts.modifier_groups[0] = Some(vec!["control".to_owned(), "option".to_owned()]);
}

/// The line under the name of the layout in use, for a model of [`fill_wrapped_parts`].
pub fn places_line(words: &Localizer) -> String {
    CycleState::in_use_places_text(&AREAS)
        .expect("the areas use the layout")
        .resolve(words)
}

/// What is wrong with the row of the drag modifier: its keys stand on one line, and the link
/// stands after the title and the keys, or under them. The places count down from the top.
pub fn drag_row_faults(title: Rect, keys: &[Rect], link: Rect) -> Vec<String> {
    let right = |part: Rect| i64::from(part.x()) + i64::from(part.width());
    let bottom = |part: Rect| i64::from(part.y()) + i64::from(part.height());
    let mut faults = Vec::new();
    if keys.len() < 2 {
        faults.push(format!(
            "the drag modifier shows {} keys, not two",
            keys.len()
        ));
    }
    for pair in keys.windows(2) {
        if i64::from(pair[1].y()) >= bottom(pair[0]) || i64::from(pair[0].y()) >= bottom(pair[1]) {
            faults.push(format!("the drag modifier breaks between {pair:?}"));
        }
    }
    for part in std::iter::once(title).chain(keys.iter().copied()) {
        if i64::from(link.x()) < right(part) && i64::from(link.y()) < bottom(part) {
            faults.push(format!(
                "the link {link:?} is neither after nor under {part:?}"
            ));
        }
    }
    faults
}
