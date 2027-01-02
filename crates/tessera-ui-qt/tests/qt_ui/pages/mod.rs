// SPDX-License-Identifier: GPL-3.0-or-later
//! The pages of the Preferences window that own their own bridge: areas, integration, save toast.

mod areas_board;
mod areas_common;
mod areas_initials;
mod areas_layout;
mod areas_window;
mod contributed_panel;
mod declared_nodes;
mod fake_section;
mod keyboard_place;
mod layouts;
mod layouts_attach;
mod prototype_lists;
mod recorded_row;
mod row_texts;
mod sample_rows;
mod save_toast;
mod session_value;
mod shortcuts;
mod small_rows;
mod still_places;
mod surfaces;

/// The tests of this group.
pub fn tests() -> Vec<(&'static str, fn())> {
    [
        areas_board::TESTS,
        areas_initials::TESTS,
        areas_layout::TESTS,
        areas_window::TESTS,
        contributed_panel::TESTS,
        declared_nodes::TESTS,
        fake_section::TESTS,
        keyboard_place::TESTS,
        layouts::TESTS,
        layouts_attach::TESTS,
        save_toast::TESTS,
        session_value::TESTS,
        shortcuts::TESTS,
        prototype_lists::TESTS,
        recorded_row::TESTS,
        row_texts::TESTS,
        sample_rows::TESTS,
        small_rows::TESTS,
        surfaces::TESTS,
        still_places::TESTS,
    ]
    .concat()
}
