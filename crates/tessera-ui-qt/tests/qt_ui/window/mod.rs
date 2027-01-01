// SPDX-License-Identifier: GPL-3.0-or-later
//! The Preferences window as a whole: sidebar, header, pages, shortcut rows and the frame.

mod about_panel;
mod chrome_parity;
mod colour_and_diagnostics;
mod frame;
mod header_pages;
mod idle_layout;
mod keyed_edits;
mod navigation_common;
mod new_pages;
mod page_switch_scroll;
mod peer_frames;
mod reduced_motion;
mod restore_footer;
mod restore_question;
mod rules_window;
mod scheme_ink;
mod selected_page;
mod shortcuts;
mod sidebar;
mod spacing;
mod subtitle_gap;
mod text_catalog;
mod text_room;
mod whole_texts;
mod window_icon;

/// The tests of this group.
pub fn tests() -> Vec<(&'static str, fn())> {
    [
        about_panel::TESTS,
        spacing::TESTS,
        chrome_parity::TESTS,
        colour_and_diagnostics::TESTS,
        frame::TESTS,
        header_pages::TESTS,
        idle_layout::TESTS,
        keyed_edits::TESTS,
        new_pages::TESTS,
        page_switch_scroll::TESTS,
        peer_frames::TESTS,
        reduced_motion::TESTS,
        restore_footer::TESTS,
        restore_question::TESTS,
        rules_window::TESTS,
        scheme_ink::TESTS,
        selected_page::TESTS,
        shortcuts::TESTS,
        sidebar::TESTS,
        sidebar::geometry::TESTS,
        subtitle_gap::TESTS,
        text_catalog::TESTS,
        text_room::TESTS,
        whole_texts::TESTS,
        window_icon::TESTS,
    ]
    .concat()
}
