// SPDX-License-Identifier: GPL-3.0-or-later
//! The structure of the pages: the groups each one holds, the order of the controls in
//! them, the titles of the groups and the search anchor that reaches a control.

use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::SectionId;
use tessera_ui::build_search_index;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::view_model::PreferencesDraft;

use super::{APPEARANCE, APPLICATION, LAYOUTS, controls};

#[test]
fn the_general_page_holds_the_groups_and_controls_of_the_gtk_tab_in_order() {
    for (section, groups) in [
        (SectionId::Spacing, &APPEARANCE[..]),
        (SectionId::Layouts, &LAYOUTS[..]),
        (SectionId::Application, &APPLICATION[..]),
    ] {
        let mut expected: Vec<(Option<&str>, String)> = groups
            .iter()
            .flat_map(|(group, ids)| ids.iter().map(move |id| (Some(*group), (*id).to_owned())))
            .collect();
        // The organization switch lives in the window header (GTK, libadwaita) and
        // leads the page in the native providers, outside any group.
        match section {
            SectionId::Application => expected.insert(0, (None, "application.tiling".to_owned())),
            // The main pane count and size sit in the layout card, outside any group.
            SectionId::Layouts => {
                expected.insert(0, (None, "session.main-pane-ratio".to_owned()));
                expected.insert(0, (None, "session.main-pane-count".to_owned()));
            }
            _ => {}
        }
        assert_eq!(
            controls(section)
                .into_iter()
                .map(|(g, id)| (g.map(|m| m.as_str()), id))
                .collect::<Vec<_>>(),
            expected,
            "{section:?}"
        );
    }
}

/// Every row of the Shortcuts page is in the group of its subject, the groups in the GTK
/// tab's order (`ShortcutSubject::ORDER`), each shown once, and no row is left out of a group.
#[test]
fn the_shortcuts_page_groups_every_row_by_its_subject_in_gtk_order() {
    use tessera_ui::preferences::sections::{ShortcutSubject, describe_shortcuts};
    let localizer = Localizer::with_locale("en");
    let described = describe_shortcuts(&localizer);
    let controls = PreferencesDraft::for_locale("en").section_controls(SectionId::Shortcuts);
    assert_eq!(controls.len(), described.len(), "one row per action");
    let mut seen: Vec<tessera_i18n::Message> = Vec::new();
    for control in &controls {
        let group = control
            .group
            .as_ref()
            .unwrap_or_else(|| panic!("{} has no group", control.id));
        let action = described
            .iter()
            .find(|desc| desc.key == control.id)
            .unwrap_or_else(|| panic!("{} is no described shortcut", control.id))
            .action;
        let subject = ShortcutSubject::of(action);
        assert_eq!(group.id, subject.title_id(), "{}", control.id);
        assert_eq!(group.title, subject.title_id().text(&localizer));
        if seen.last() != Some(&group.id) {
            assert!(
                !seen.contains(&group.id),
                "{} comes back",
                group.id.as_str()
            );
            seen.push(group.id);
        }
    }
    let order: Vec<tessera_i18n::Message> = ShortcutSubject::ORDER
        .into_iter()
        .map(ShortcutSubject::title_id)
        .filter(|id| seen.contains(id))
        .collect();
    assert_eq!(seen, order);
    // The monitor and area groups belong to the command list; the six-row descriptor leaves them empty.
    assert_eq!(ShortcutSubject::ORDER.len(), 5);
    for empty in [ShortcutSubject::Monitors, ShortcutSubject::Areas] {
        assert!(
            !seen.contains(&empty.title_id()),
            "{} holds a row",
            empty.title_id().as_str()
        );
    }
}

#[test]
fn the_rows_the_gtk_tab_keeps_elsewhere_sit_on_their_own_pages() {
    let ids =
        |section| -> Vec<String> { controls(section).into_iter().map(|(_, id)| id).collect() };

    assert!(ids(SectionId::Mouse).contains(&"general.focus-follows-mouse".to_owned()));
    assert!(ids(SectionId::Mouse).contains(&"general.pointer-warp".to_owned()));
    assert!(ids(SectionId::Layouts).contains(&"general.restore-layouts".to_owned()));
    for moved in ["tiling.gap", "tiling.padding"] {
        assert!(
            !ids(SectionId::Layouts).contains(&moved.to_owned()),
            "{moved} is an Appearance control"
        );
    }
}

/// The workspace assignments left the Rules page: its area rules are the first list.
#[test]
fn the_workspace_assignments_left_the_rules_page() {
    let group = "ui-label-workspace-assignments";
    assert!(
        controls(SectionId::Rules)
            .iter()
            .all(|(grp, id)| grp.map(|g| g.as_str()) != Some(group)
                && id != "workspaces.assignments"),
        "the Rules page has no assignment controls"
    );
    assert!(
        controls(SectionId::Layouts)
            .iter()
            .all(|(_, id)| id != "workspaces.assignments"),
        "Layouts no longer holds the assignments"
    );
}

#[test]
fn every_group_title_is_localized_in_every_locale() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for (group, _) in APPEARANCE
            .iter()
            .chain(APPLICATION.iter())
            .chain(LAYOUTS.iter())
        {
            let title = localizer.text(group);
            assert!(
                !title.trim().is_empty() && title != *group,
                "{locale}: {group} is not in the catalog"
            );
        }
    }
}

/// Every control the General search lists reaches a control of the General
/// page, by the id its anchor names (what the Qt window's `row_of` looks for).
#[test]
fn every_general_anchor_names_a_control_of_the_page() {
    let index = build_search_index(&Localizer::with_locale("en"));
    for section in [SectionId::Spacing, SectionId::Application] {
        let ids: Vec<String> = controls(section).into_iter().map(|(_, id)| id).collect();
        let mut anchors = 0;
        for entry in index.entries() {
            if entry.section != section {
                continue;
            }
            // The decorations choice is drawn only where they can be hidden (`title_bars_offered`).
            if entry.anchor == ControlId::Look.id() {
                continue;
            }
            anchors += 1;
            let id = ControlId::parse(&entry.anchor)
                .unwrap_or_else(|| panic!("{} names no control", entry.anchor))
                .id();
            assert!(
                ids.iter().any(|known| known == id),
                "{}: {id}",
                entry.anchor
            );
        }
        assert!(anchors >= 6, "only {anchors} {section:?} anchors");
    }
}
