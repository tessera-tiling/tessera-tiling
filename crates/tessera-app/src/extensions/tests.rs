// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui_test_support::assert_eq;
use tessera_ui_test_support::test_support::extension::{
    CLASHING_SECTIONS, FAKE_ICONS, FAKE_SECTION, FAKE_SECTIONS, FakeSection,
};

use super::Extensions;
use crate::message_ids;

#[test]
fn the_added_sections_are_registered_with_their_pages() {
    let extensions = Extensions::none().with_sections(
        &FAKE_SECTIONS,
        [std::sync::Arc::new(FakeSection)
            as std::sync::Arc<
                dyn tessera_ui::extension::SectionContribution,
            >],
    );
    extensions.register_ui().expect("the slug is free");
    assert!(SectionId::all().contains(&FAKE_SECTION));
    assert_eq!(extensions.section_pages().len(), 1);
}

#[test]
fn the_added_icons_are_registered() {
    Extensions::none()
        .with_icons(FAKE_ICONS)
        .register_ui()
        .expect("the icons register once");
    assert_eq!(tessera_ui::extension::registered_icons(), FAKE_ICONS);
}

#[test]
fn a_clashing_section_stops_the_start() {
    let error = Extensions::none()
        .with_sections(&CLASHING_SECTIONS, [])
        .register_ui()
        .expect_err("the slug is a core slug");
    assert_eq!(error.message_id(), message_ids::LIFECYCLE);
}
