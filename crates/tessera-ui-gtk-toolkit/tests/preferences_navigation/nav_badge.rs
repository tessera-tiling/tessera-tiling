// SPDX-License-Identifier: GPL-3.0-or-later
//! The Shortcuts row of the sidebar carries the count of the conflicts the Shortcuts page shows,
//! from the core's `section_badges`; the other rows carry none, and the pill hides with the last
//! conflict.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test preferences_navigation nav_badge`.

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::navigation::{SectionId, build_search_index};
use tessera_ui::preferences::pages::shell::section_badges;
use tessera_ui::{ShortcutAction, ShortcutCollisionRow};
use tessera_ui_gtk_toolkit::preferences::NavigationShell;

/// The visible pill texts of the sidebar, by row.
fn pills(shell: &NavigationShell) -> Vec<(String, String)> {
    let mut pills = Vec::new();
    let mut child = shell.list.first_child();
    while let Some(row) = child {
        child = row.next_sibling();
        let Some(pill) = row
            .downcast_ref::<gtk4::ListBoxRow>()
            .and_then(|row| row.child())
            .and_then(|content| content.last_child())
            .and_downcast::<gtk4::Label>()
            .filter(|pill| pill.is_visible())
        else {
            continue;
        };
        pills.push((row.widget_name().to_string(), pill.text().to_string()));
    }
    pills
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_shortcuts_row_shows_the_conflict_count_and_hides_without_one() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let localizer = Rc::new(Localizer::with_locale("en"));
        let index = build_search_index(&localizer);
        let shell = NavigationShell::build(
            Rc::clone(&localizer),
            index,
            SectionId::Application,
            |_| {},
            |_| {},
        );
        let mut model = PreferencesModel::new(&localizer);

        shell.set_badges(&localizer, &section_badges(&model));
        assert!(pills(&shell).is_empty(), "no conflict, no pill");

        model.shortcuts.collisions.push(ShortcutCollisionRow {
            command: ShortcutAction::CycleLayoutForward.action_id().into(),
            accelerator: "<Super>space".to_owned(),
            owner: "org.example.Owner".to_owned(),
        });
        shell.set_badges(&localizer, &section_badges(&model));
        assert_eq!(
            pills(&shell),
            vec![(SectionId::Shortcuts.id().to_owned(), "1".to_owned())]
        );

        model.shortcuts.collisions.clear();
        shell.set_badges(&localizer, &section_badges(&model));
        assert!(pills(&shell).is_empty(), "the last conflict takes the pill");
    });
}
