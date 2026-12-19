// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

use crate::rules::type_into;
use tessera_ui::preferences::sections::describe_command_shortcuts;

/// The "More options" control of `command`: the menu button the core declares for the row,
/// named for the action the command changes.
fn more_row(page: &gtk4::Widget, command: &str) -> gtk4::MenuButton {
    let localizer = crate::support::en_localizer();
    let action = describe_shortcuts(&localizer)
        .into_iter()
        .find(|row| row.key == format!("shortcuts.{command}"))
        .expect("the command has a shortcut row")
        .label;
    let name = en_with("ui-shortcut-more-for", &[("action", action.as_str())]);
    find_widget(page, &|widget| {
        widget.is::<gtk4::MenuButton>() && support::accessible_label_is(widget, &name)
    })
    .and_downcast()
    .expect("the command has its \"More options\" control")
}

/// The field that filters the commands: the one text field of the page under its chips.
fn filter(page: &gtk4::Widget) -> gtk4::Editable {
    let name = en("ui-shortcuts-filter");
    find_widget(page, &|widget| {
        widget.is::<gtk4::Editable>() && support::accessible_label_is(widget, &name)
    })
    .and_downcast()
    .expect("the page has its filter")
}

/// The filter, the toggle of the base combinations and the recorder of a command carry the names
/// the search lands on; the "More options" menu of the command is the combo row of the look.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_page_names_the_controls_the_search_lands_on() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, page) = open(style, look, None);
            let (command, action) = first_command();

            assert!(
                find_named(&page, "shortcuts.command")
                    .is_some_and(|filter| filter.is::<gtk4::Editable>()),
                "{style}: the filter that stands for every command is named"
            );
            assert!(
                support::find_named_as::<gtk4::ToggleButton>(&page, "shortcuts.modifier-group")
                    .is_some(),
                "{style}: the toggle of the base combinations is named"
            );
            let _ = recorder(&page, &command);

            let more = en_with("ui-shortcut-more-for", &[("action", action.as_str())]);
            let row = more_row(&page, &command);
            assert!(
                support::accessible_label_is(&row, &more),
                "{style}: the \"More options\" control is named for the action"
            );
            let second = describe_shortcuts(&crate::support::en_localizer())
                .into_iter()
                .nth(1)
                .expect("the shortcut page has a second command");
            let second_command = second
                .key
                .strip_prefix("shortcuts.")
                .expect("shortcut keys have a page prefix");
            let second_row = more_row(&page, second_command);
            assert!(
                support::accessible_label_is(
                    &second_row,
                    &en_with("ui-shortcut-more-for", &[("action", second.label.as_str())])
                ),
                "{style}: the second command's menu is named for its action"
            );
            drop(open);
        }
    });
}

/// The closed base fold note for the configuration the page renders, in English.
fn bases_summary() -> String {
    tessera_ui::preferences::pages::shortcuts::active_bases_summary(&PreferencesModel::from_config(
        Settings::default(),
        &crate::support::en_localizer(),
    ))
    .unwrap_or_else(|| en("ui-shortcuts-bases-summary"))
}

/// The chevron icon names inside `line`, in tree order.
fn chevrons(line: &gtk4::Widget) -> Vec<String> {
    let mut names = Vec::new();
    support::walk(line, &mut |widget| {
        if let Some(image) = widget.downcast_ref::<gtk4::Image>() {
            names.extend(image.icon_name().map(Into::into));
        }
    });
    names
}

/// The base combinations stay closed until their toggle opens them, and the closed card says
/// what is inside.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_base_combinations_open_on_their_toggle_only() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (_open, page) = open(style, look, None);
            let toggle =
                support::find_named_as::<gtk4::ToggleButton>(&page, "shortcuts.modifier-group")
                    .expect("the base combinations have a toggle");
            let hint = en("ui-shortcuts-bases-hint");
            let summary = bases_summary();

            assert!(!toggle.is_active(), "{style}: the card opens closed");
            assert!(texts(&page).contains(&summary), "{style}");
            assert!(
                !texts(&page).contains(&hint),
                "{style}: nothing listed while closed"
            );

            toggle.emit_clicked();
            settle();
            assert!(
                texts(&page).contains(&hint),
                "{style}: the toggle opens them"
            );
            toggle.emit_clicked();
            settle();
            assert!(
                !texts(&page).contains(&hint),
                "{style}: the toggle closes them again"
            );
        }
    });
}

/// The closed base fold names the combinations it holds: the active summary while shut.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_base_combinations_fold_has_a_summary() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (_open, page) = open(style, look, None);
            assert!(
                texts(&page).contains(&bases_summary()),
                "{style}: the closed fold names its bases"
            );
        }
    });
}

/// The fold header is one line (title, its note at the right, a chevron down) and the chevron
/// turns up while the card is open.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_base_card_header_is_one_line_with_a_chevron_that_turns_up_when_open() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (_open, page) = open(style, look, None);
            let toggle =
                support::find_named_as::<gtk4::ToggleButton>(&page, "shortcuts.modifier-group")
                    .expect("the base combinations have a toggle");
            let summary = bases_summary();
            let line = toggle.child().expect("the header line");
            let mut shown = Vec::new();
            support::walk(&line, &mut |widget| {
                if let Some(label) = widget.downcast_ref::<gtk4::Label>() {
                    shown.push((
                        label.text().to_string(),
                        label.compute_bounds(&line).map_or(0.0, |bounds| bounds.y()),
                    ));
                }
            });
            let note = shown
                .iter()
                .find(|(text, _)| *text == summary)
                .expect("the note");
            let title = shown
                .iter()
                .find(|(text, _)| text != &summary && !text.is_empty());
            assert!(
                title.is_none_or(|(_, y)| *y == note.1),
                "{style}: title and note share one line"
            );
            assert_eq!(
                chevrons(&line),
                ["pan-down-symbolic"],
                "{style}: closed: chevron down"
            );
            toggle.emit_clicked();
            settle();
            assert_eq!(
                chevrons(&line),
                ["pan-up-symbolic"],
                "{style}: open: chevron up"
            );
        }
    });
}

/// A search looks through every group: the command the main group hides is listed once it is
/// typed, and the page that has none says so.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_filter_finds_a_command_the_group_hides() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (_open, page) = open(style, look, None);
            let localizer = crate::support::en_localizer();
            let model = tessera_ui::PreferencesModel::from_config(
                tessera_settings::Settings::default(),
                &localizer,
            );
            let hidden = describe_command_shortcuts(&localizer, &model)
                .into_iter()
                .find(|row| find_named(&page, &format!("shortcuts.{}", row.command)).is_none())
                .expect("the main group does not list every command");
            let (key, label) = (format!("shortcuts.{}", hidden.command), hidden.label);
            let search = filter(&page);

            type_into(&search, &label);
            assert!(
                find_named(&page, &key).is_some(),
                "{style}: {label} is listed by the search"
            );

            type_into(&search, "no such command");
            assert!(
                texts(&page).contains(&en("ui-shortcuts-empty-title")),
                "{style}: the empty page says so"
            );
            assert!(find_named(&page, &key).is_none(), "{style}");
        }
    });
}

/// "Restore default" and "Disable" of the "More options" control send the default combination of
/// the command and an empty one. Both looks pick an entry by its position in the menu.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_more_menu_restores_the_default_and_disables() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, page) = open(style, look, None);
            let (command, _) = first_command();
            let row = more_row(&page, &command);
            let menu = row.menu_model().expect("the control opens a menu");
            let texts: Vec<String> = (0..menu.n_items())
                .filter_map(|at| {
                    menu.item_attribute_value(at, "label", None)
                        .and_then(|label| label.get::<String>())
                })
                .collect();
            assert_eq!(
                texts,
                [en("ui-shortcut-dialog-restore"), en("ui-shortcut-disable")],
                "{style}"
            );

            // Each entry is picked by its position in the menu.
            let pick = |at: u32| {
                row.activate_action("menu.pick", Some(&at.to_variant()))
                    .expect("the menu has its pick action");
                settle();
            };
            pick(1);
            pick(0);

            let default = tessera_ui::default_shortcuts()
                .into_iter()
                .find(|shortcut| shortcut.action.action_id() == command)
                .expect("every main action has a default")
                .accelerator;
            assert_eq!(
                *open.changes.borrow(),
                [changed(&command, ""), changed(&command, &default)],
                "{style}: Disable sends an empty combination, Restore default the default"
            );
        }
    });
}
