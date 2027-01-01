// SPDX-License-Identifier: GPL-3.0-or-later
//! The name of the action that opens a given page.

use std::collections::BTreeSet;

use tessera_ui::preferences::navigation::{
    SectionId, preferences_page_action, section_of_page_action,
};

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
