// SPDX-License-Identifier: GPL-3.0-or-later
//! Two commands on one chord: the Shortcuts page lists just their two rows under Conflicts, each
//! naming the command that holds the combination, and the About "Issues" card counts them with
//! "View in Shortcuts" under the count at both narrow and wide widths.

use super::*;

use tessera_ui::preferences::ShortcutCollisionRow;

const CHORD: &str = "<Alt>k";

/// The first two commands and the label of each, which the other one holds the chord against.
fn colliding() -> [(String, String); 2] {
    let localizer = crate::support::en_localizer();
    let rows = describe_command_shortcuts(
        &localizer,
        &PreferencesModel::from_config(Settings::default(), &localizer),
    );
    [
        (rows[0].command.clone(), rows[1].label.clone()),
        (rows[1].command.clone(), rows[0].label.clone()),
    ]
}

/// The session reported that two commands hold one chord.
fn one_chord_on_two_commands(model: &mut PreferencesModel) {
    for (command, owner) in colliding() {
        model
            .shortcuts
            .command_accelerators
            .insert(command.clone(), CHORD.to_owned());
        model.shortcuts.collisions.push(ShortcutCollisionRow {
            command,
            accelerator: CHORD.to_owned(),
            owner,
        });
    }
}

fn count_text(id: &str) -> String {
    en_with(id, &[("count", "2")])
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn two_commands_on_one_chord_make_a_conflict_list() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let open = OpenPreferences::builder(look)
                .id(&format!("shortcuts.conflicts.{style}"))
                .model(one_chord_on_two_commands)
                .open();
            let page = support::show_section(&open.window, SectionId::Shortcuts, style);
            let tab = support::find_widget(&page, &|w| {
                w.downcast_ref::<gtk4::ToggleButton>().is_some()
                    && texts(w).contains(&count_text("ui-shortcuts-filter-conflicts"))
            })
            .unwrap_or_else(|| panic!("{style}: the page counts two conflicts in its tabs"))
            .downcast::<gtk4::ToggleButton>()
            .expect("a tab");
            tab.emit_clicked();
            settle();

            let mut rows = Vec::new();
            support::walk(&page, &mut |w| {
                if w.has_css_class("tessera-shortcut-row") && w.is_mapped() {
                    rows.push(w.clone());
                }
            });
            assert_eq!(
                rows.len(),
                2,
                "{style}: the list is the two commands of the chord"
            );
            for (_, owner) in colliding() {
                let note = en_with("ui-shortcut-collision-occupied", &[("owner", &owner)]);
                assert!(
                    rows.iter().any(|row| texts(row).contains(&note)),
                    "{style}: no row says who holds the chord: {note:?}"
                );
            }
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_notices_card_counts_the_conflicts_with_see_in_shortcuts_under_the_count() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            for width in [430, 680] {
                let open = OpenPreferences::builder(look.clone())
                    .id(&format!("about.notices.{style}.w{width}"))
                    .model(one_chord_on_two_commands)
                    .size(width, 900)
                    .open();
                let page = support::show_section(&open.window, SectionId::About, style);
                settle();
                let at = |w: &gtk4::Widget| w.compute_bounds(&page).expect("bounds");
                let page_texts = texts(&page);
                assert!(
                    page_texts.contains(&en("ui-section-debug-problems")),
                    "{style} {width}: the card is titled {:?}: {page_texts:?}",
                    en("ui-section-debug-problems")
                );
                assert_eq!(en("ui-section-debug-problems"), "Issues");
                let count = support::find_widget(&page, &|w| {
                    w.downcast_ref::<gtk4::Label>()
                        .is_some_and(|l| l.text() == count_text("ui-debug-conflicts-count"))
                })
                .unwrap_or_else(|| panic!("{style} {width}: the card counts two conflicts"));
                let see: gtk4::Button = support::named(&page, &support::open_shortcuts_node());
                assert!(
                    texts(see.upcast_ref()).contains(&en("ui-button-debug-open-shortcuts")),
                    "{style} {width}: the action is \"View in Shortcuts\""
                );
                let (count, see) = (at(&count), at(see.upcast_ref()));
                assert!(
                    see.y() >= count.y() + count.height() - 1.0,
                    "{style} {width}: \"View in Shortcuts\" sits at {} under a count that ends at {}",
                    see.y(),
                    count.y() + count.height()
                );
            }
        }
    });
}
