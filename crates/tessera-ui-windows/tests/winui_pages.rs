// SPDX-License-Identifier: GPL-3.0-or-later
//! Proves the WinUI preferences window draws its navigation and page content
//! from the core's section table: the navigation has the sections the tree
//! declares, and the content follows the tree's names and texts.
//!
//! The window reads `tessera_ui::preferences::navigation::SECTIONS` for its
//! sections and `page_shell` for its page content. This test verifies the
//! source of truth: the section table has the expected sections, titles,
//! descriptions and rows.

use tessera_ui_windows::preferences::pages;

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SECTIONS, SectionAnchors, SectionId};
use tessera_ui::{ShortcutAction, ShortcutActionExt};

/// The navigation has every section the core declares, in display order.
#[test]
fn the_navigation_has_the_sections_the_core_declares() {
    let localizer = Localizer::with_locale("en");
    let labels: Vec<String> = SECTIONS
        .iter()
        .map(|section| section.title_id.text(&localizer))
        .collect();
    assert_eq!(labels.len(), SectionId::all().len());
    for (index, section) in SECTIONS.iter().enumerate() {
        assert_eq!(
            section.id,
            SectionId::all()[index],
            "SECTIONS follows the display order of SectionId::all"
        );
        assert!(
            !labels[index].is_empty(),
            "section {} has a non-empty localized title",
            section.slug
        );
        assert_eq!(
            labels[index],
            section.id.title(&localizer),
            "the title of section {} matches the catalog",
            section.slug
        );
    }
}

/// Every section declares a page title, a description and at least one row.
#[test]
fn every_section_declares_title_description_and_rows() {
    let localizer = Localizer::with_locale("en");
    for section in SECTIONS {
        let title = section.title_id.text(&localizer);
        assert!(!title.is_empty(), "section {} has a title", section.slug);

        let description = section.header_description_id.text(&localizer);
        assert!(
            !description.is_empty(),
            "section {} has a description",
            section.slug
        );

        let row_count = match section.anchors {
            SectionAnchors::Controls(controls) => controls.len(),
            SectionAnchors::Shortcuts { .. } => ShortcutAction::ALL.len(),
        };
        assert!(
            row_count > 0,
            "section {} has at least one row",
            section.slug
        );
    }
}

/// The rows of every section carry non-empty localized labels from the catalog.
#[test]
fn every_row_carries_a_catalog_label() {
    let localizer = Localizer::with_locale("en");
    for section in SECTIONS {
        match section.anchors {
            SectionAnchors::Controls(controls) => {
                for anchor in controls {
                    let label = anchor.label_id.text(&localizer);
                    assert!(
                        !label.is_empty(),
                        "row {} of section {} has a non-empty label",
                        anchor.anchor,
                        section.slug
                    );
                }
            }
            SectionAnchors::Shortcuts { .. } => {
                for action in ShortcutAction::ALL {
                    let label = action.message_id().text(&localizer);
                    assert!(
                        !label.is_empty(),
                        "shortcut row {} has a non-empty label",
                        action.action_id()
                    );
                }
            }
        }
    }
}

/// The section slugs are unique and stable.
#[test]
fn section_slugs_are_unique() {
    let mut seen = std::collections::HashSet::new();
    for section in SECTIONS {
        assert!(
            seen.insert(section.slug),
            "section slug {} is unique",
            section.slug
        );
    }
}

/// The navigation groups the core declares are the ones the sidebar shows.
#[test]
fn navigation_groups_are_the_core_groups() {
    use tessera_ui::preferences::navigation::NavGroup;
    let mut groups: Vec<NavGroup> = Vec::new();
    for section in SECTIONS {
        if groups.last() != Some(&section.group) {
            groups.push(section.group);
        }
    }
    // SECTIONS lists each group's sections contiguously.
    assert_eq!(
        groups.len(),
        NavGroup::ALL.len(),
        "the sections span every navigation group"
    );
    for (index, group) in groups.iter().enumerate() {
        assert_eq!(
            *group,
            NavGroup::ALL[index],
            "groups follow NavGroup::ALL order"
        );
    }
}

/// With two monitors to move to and areas not offered, the Areas page shows the monitors phrase.
#[test]
fn the_areas_description_names_the_monitors_when_windows_move_between_them() {
    let localizer = Localizer::with_locale("en");
    let mut model = tessera_ui::preferences::PreferencesModel::new(&localizer);
    model.monitor_move_targets = vec![(1, "Left".to_owned()), (2, "Right".to_owned())];
    model
        .general
        .unavailable
        .insert("workspaces.assignments".into(), "No areas".into());
    let id = tessera_ui::preferences::sections::page_description_id(SectionId::Session, &model);
    assert_eq!(id, tessera_i18n::ids::UI_HEADER_DESC_SESSION_MONITORS);
    let shell = pages::page_shell(SectionId::Session, id, &localizer);
    assert_eq!(
        shell.description,
        localizer.text("ui-header-desc-session-monitors")
    );
}

/// The NavigationView draws the core's navigation rows: each titled group's caption above its
/// sections in the menu, and the untitled last group in the footer past the native split.
#[test]
fn the_navigation_view_draws_the_navigation_rows_of_the_core() {
    use tessera_ui::preferences::PreferencesModel;
    use tessera_ui_test_support::conformance::{RealizedNavRow, assert_navigation_rows_match};
    let localizer = Localizer::with_locale("en");
    let entries = pages::navigation_entries(&localizer, &PreferencesModel::new(&localizer));
    let offered: Vec<SectionId> = entries
        .iter()
        .filter_map(|entry| SectionId::from_id(entry.slug))
        .collect();
    let (menu, footer) = pages::navigation_panes(&entries);
    let entry_row =
        |entry: &pages::NavEntry| RealizedNavRow::Item(SectionId::from_id(entry.slug).unwrap());
    let mut realized: Vec<RealizedNavRow> = menu
        .into_iter()
        .map(|slot| match slot {
            pages::NavSlot::Caption(group) => RealizedNavRow::Caption(group.title(&localizer)),
            pages::NavSlot::Entry(entry) => entry_row(entry),
        })
        .collect();
    if !footer.is_empty() {
        realized.push(RealizedNavRow::Separator);
    }
    realized.extend(footer.into_iter().map(entry_row));
    assert_navigation_rows_match(&offered, &localizer, &realized);
}

/// A section an extension registers reaches the navigation, under its group's caption.
#[test]
fn the_navigation_lists_a_contributed_section() {
    use tessera_ui::preferences::PreferencesModel;
    use tessera_ui_test_support::test_support::extension::{
        FAKE_SECTION, offer_fake_page, register_fake_extension,
    };
    let _ = register_fake_extension();
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    let listed = |model: &PreferencesModel| {
        pages::navigation_entries(&localizer, model)
            .iter()
            .any(|entry| entry.slug == FAKE_SECTION.id())
    };
    assert!(!listed(&model), "a section without its grant is not listed");
    offer_fake_page(&mut model);
    let entries = pages::navigation_entries(&localizer, &model);
    let (menu, footer) = pages::navigation_panes(&entries);
    assert!(
        menu.contains(&pages::NavSlot::Caption(FAKE_SECTION.group())),
        "the contributed group has its caption"
    );
    assert!(
        menu.iter().any(
            |slot| matches!(slot, pages::NavSlot::Entry(entry) if entry.slug == FAKE_SECTION.id())
        ),
        "the contributed section has its menu item"
    );
    assert!(footer.iter().all(|entry| entry.slug != FAKE_SECTION.id()));
}
