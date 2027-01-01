// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt binding of the preferences components, each loaded by the real QML engine: rows and
//! controls, the rule and layout editors, the gallery, the about and diagnostics pages.

mod about;
mod app_glyph;
mod button_padding;
mod common;
mod cycle_keys;
mod dialogs;
pub(crate) mod fixed_font;
mod forms;
mod gallery;
mod gallery_bounds;
mod layouts;
mod margins;
mod matrix;
mod occluded_pictures;
mod rich_controls;
mod rich_layouts;
mod rich_rules;
mod row_diagram_metrics;
mod rows;
mod rows_conform;
mod rules_editor;
mod rules_list;
mod rules_page;
mod rules_refresh;
mod shell;
mod shortcut_recorder;
mod shortcuts;
mod sidebar_search;
mod surface_tokens;
mod text_weights;
mod unfocused_badge;

/// The tests of this group; the ones whose QML holds KDE's `KeySequenceItem` need `org/kde/kquickcontrols`.
pub fn tests() -> Vec<(&'static str, fn())> {
    let mut all = [
        button_padding::TESTS,
        fixed_font::TESTS,
        gallery_bounds::TESTS,
        rich_controls::TESTS,
        rich_layouts::TESTS,
        rich_rules::TESTS,
        row_diagram_metrics::TESTS,
        rows_conform::TESTS,
    ]
    .concat();
    all.extend(crate::support::needing(
        "org/kde/kquickcontrols",
        &[
            about::TESTS,
            app_glyph::TESTS,
            cycle_keys::TESTS,
            dialogs::TESTS,
            forms::TESTS,
            gallery::TESTS,
            layouts::TESTS,
            margins::TESTS,
            matrix::TESTS,
            occluded_pictures::TESTS,
            rows::TESTS,
            rules_editor::TESTS,
            rules_list::TESTS,
            rules_page::TESTS,
            rules_refresh::TESTS,
            shell::TESTS,
            shortcut_recorder::TESTS,
            shortcuts::TESTS,
            sidebar_search::TESTS,
            surface_tokens::TESTS,
            unfocused_badge::TESTS,
            text_weights::TESTS,
        ]
        .concat(),
    ));
    all
}
