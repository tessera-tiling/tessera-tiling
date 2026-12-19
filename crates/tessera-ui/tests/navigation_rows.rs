// SPDX-License-Identifier: GPL-3.0-or-later
//! The rows of the sidebar navigation: captions, items and the separator before the untitled
//! last group, decided once for every provider.

use tessera_ui::preferences::navigation::{NavGroup, NavRow, SectionId, navigation_rows};
use tessera_ui_test_support::assert_eq;

#[test]
fn the_pro_group_follows_input() {
    use NavRow::{Caption, Item, Separator};
    assert_eq!(
        navigation_rows(SectionId::all()),
        [
            Caption(NavGroup::General),
            Item(SectionId::Application),
            Caption(NavGroup::Organization),
            Item(SectionId::Session),
            Item(SectionId::Layouts),
            Item(SectionId::Rules),
            Item(SectionId::Spacing),
            Caption(NavGroup::Input),
            Item(SectionId::Shortcuts),
            Item(SectionId::Mouse),
            Separator,
            Item(SectionId::About),
        ]
    );
}

#[test]
fn a_group_without_offered_sections_has_no_caption() {
    use NavRow::{Caption, Item, Separator};
    let rows = navigation_rows(&[
        SectionId::Application,
        SectionId::Shortcuts,
        SectionId::About,
    ]);
    assert_eq!(
        rows,
        [
            Caption(NavGroup::General),
            Item(SectionId::Application),
            Caption(NavGroup::Input),
            Item(SectionId::Shortcuts),
            Separator,
            Item(SectionId::About),
        ]
    );
}

#[test]
fn about_alone_has_no_separator() {
    assert_eq!(
        navigation_rows(&[SectionId::About]),
        [NavRow::Item(SectionId::About)]
    );
}
