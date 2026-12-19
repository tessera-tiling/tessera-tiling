// SPDX-License-Identifier: GPL-3.0-or-later
//! Which page the preferences window opens on: the last one the reader used
//! outside Help, and the name of the action that opens a given page.

use std::collections::BTreeSet;

use tessera_ui::preferences::navigation::{
    PageMemory, SectionId, last_preference_page, preferences_page_action, section_of_page_action,
};

fn help_pages() -> Vec<SectionId> {
    SectionId::all()
        .iter()
        .copied()
        .filter(|s| s.is_help())
        .collect()
}

#[test]
fn a_page_outside_help_becomes_the_last_page() {
    for current in SectionId::all().iter().copied() {
        if help_pages().contains(&current) {
            continue;
        }
        assert_eq!(
            last_preference_page(current, SectionId::Mouse),
            current,
            "{current:?}"
        );
    }
}

#[test]
fn help_pages_never_replace_the_last_page() {
    assert!(!help_pages().is_empty(), "Help holds About");
    for current in help_pages() {
        assert_eq!(
            last_preference_page(current, SectionId::Mouse),
            SectionId::Mouse,
            "{current:?} is Help: the last page stays"
        );
    }
}

#[test]
fn the_memory_starts_empty_and_skips_help() {
    let memory = PageMemory::default();
    assert_eq!(memory.recall(), None);
    memory.remember(SectionId::About);
    assert_eq!(memory.recall(), None, "Help is never the first page");
    memory.remember(SectionId::Mouse);
    assert_eq!(memory.recall(), Some(SectionId::Mouse));
    memory.remember(SectionId::About);
    assert_eq!(
        memory.recall(),
        Some(SectionId::Mouse),
        "visiting Help does not move the last page"
    );
    memory.remember(SectionId::Layouts);
    assert_eq!(memory.recall(), Some(SectionId::Layouts));
    memory.forget();
    assert_eq!(memory.recall(), None);
}

#[test]
fn remembered_page_is_per_window_not_per_thread() {
    let first = PageMemory::default();
    let second = PageMemory::default();
    first.remember(SectionId::Mouse);
    second.remember(SectionId::Rules);
    assert_eq!(first.recall(), Some(SectionId::Mouse));
    assert_eq!(second.recall(), Some(SectionId::Rules));
}

#[test]
fn every_page_has_its_own_action_that_names_it_back() {
    let mut names = BTreeSet::new();
    for section in SectionId::all().iter().copied() {
        let name = preferences_page_action(section);
        assert!(
            name.contains(section.id()),
            "{name} names the page {section:?}"
        );
        assert_eq!(section_of_page_action(&name), Some(section), "{name}");
        assert!(names.insert(name), "{section:?} shares its action name");
    }
    assert_eq!(section_of_page_action("preferences"), None);
    assert_eq!(section_of_page_action("preferences-page-nowhere"), None);
}

#[test]
fn every_section_is_found_by_its_slug() {
    for section in SectionId::all().iter().copied() {
        assert_eq!(SectionId::from_id(section.id()), Some(section));
    }
    assert_eq!(SectionId::from_id("nowhere"), None);
}

#[test]
fn about_is_never_the_remembered_page() {
    assert_eq!(
        last_preference_page(SectionId::About, SectionId::Rules),
        SectionId::Rules
    );
    assert_eq!(
        last_preference_page(SectionId::Mouse, SectionId::Rules),
        SectionId::Mouse
    );
}
