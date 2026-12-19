// SPDX-License-Identifier: GPL-3.0-or-later
//! The state of the Preferences window is the core's: the page open, the nav row that
//! makes selected and whether the window is narrow. A library reads it and tells it what the
//! reader did; it keeps none of these itself and picks no opening page.

use tessera_ui::preferences::pages::nav::selector_id;
use tessera_ui::preferences::pages::shell::nav_item_id;
use tessera_ui::preferences::pages::shell_state::{OPENING_PAGE, ShellState};

use super::*;

const BREAKPOINT: u32 = WindowSpec::PREFERENCES.compact_width();

#[test]
fn a_new_window_opens_on_the_page_the_core_names() {
    let state = ShellState::default();
    assert_eq!(OPENING_PAGE, SectionId::Session, "Areas and windows");
    assert_eq!(state.shown(), OPENING_PAGE);
    assert_eq!(state.selected_nav_row(), nav_item_id(OPENING_PAGE));
}

#[test]
fn pressing_a_nav_row_opens_its_page_and_selects_that_row() {
    let state = ShellState::default();
    assert!(state.on_edit(&nav_item_id(SectionId::Rules), Edit::Press));
    assert_eq!(state.shown(), SectionId::Rules);
    assert_eq!(state.selected_nav_row(), nav_item_id(SectionId::Rules));
}

#[test]
fn selecting_a_section_moves_the_page_and_the_nav_row_together() {
    let state = ShellState::default();
    for section in SectionId::all().iter().copied() {
        state.select(section);
        assert_eq!(state.shown(), section);
        assert_eq!(state.selected_nav_row(), nav_item_id(section));
    }
}

#[test]
fn an_input_that_is_no_press_on_a_nav_row_changes_nothing() {
    let state = ShellState::default();
    let window = NodeId::root(Surface::Preferences).child("window");
    assert!(!state.on_edit(&nav_item_id(SectionId::Rules), Edit::Toggle(true)));
    assert!(
        !state.on_edit(&window.child("header"), Edit::Press),
        "not a nav row"
    );
    assert!(
        !state.on_edit(
            &window
                .child("sidebar")
                .child("list")
                .keyed("nav-item", "no-such-section"),
            Edit::Press
        ),
        "a row of no section"
    );
    assert_eq!(state.shown(), OPENING_PAGE);
}

#[test]
fn the_shell_lists_the_nav_row_the_state_selects_and_the_selector_shows_the_same_page() {
    let state = ShellState::default();
    state.select(SectionId::Shortcuts);
    let tree = shell(|_| true, state.shown(), Some(true));
    assert!(
        tree.get(&state.selected_nav_row()).is_some(),
        "the sidebar has the selected row"
    );
    let selector = tree.get(&selector_id()).expect("the selector");
    let place = SectionId::all()
        .iter()
        .position(|section| *section == SectionId::Shortcuts);
    assert_eq!(selector.selected, place);
}

#[test]
fn the_window_is_narrow_until_a_width_above_the_breakpoint_is_reported() {
    let state = ShellState::default();
    assert!(
        state.narrow(),
        "no width yet: the compact form is the start"
    );
    state.set_width(BREAKPOINT + 1);
    assert!(!state.narrow(), "above the breakpoint");
    state.set_width(BREAKPOINT);
    assert!(state.narrow(), "at the breakpoint");
    state.set_width(WindowSpec::PREFERENCES.width());
    assert!(!state.narrow(), "the width a window opens with");
}

#[test]
fn every_nav_row_carries_its_section_slug_as_automation_id_suffix() {
    // The Windows capture harness selects pages by this suffix
    // ("nav-item:<slug>") instead of a positional table, so it must hold
    // for every section, including pro.
    for section in SectionId::all().iter().copied() {
        let id = nav_item_id(section).to_string();
        assert!(
            id.ends_with(&format!("nav-item:{}", section.id())),
            "nav id {id} ends with the section slug"
        );
    }
}
