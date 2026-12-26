// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

use tessera_ui::PreferencesChange;
use tessera_ui::preferences::edit::ControlId;

/// The "New rule" button, the list, the default radios and the small-window controls carry the
/// names the search lands on: each key is read at the widget its entry moves the focus to (the
/// default for the other windows lands on its first radio).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_page_names_the_controls_the_search_lands_on() {
    crate::support::synced(|| {
        let index = tessera_ui::preferences::navigation::build_search_index(
            &crate::support::en_localizer(),
        );
        for (style, look) in looks() {
            let (_open, page) = open(style, look, false, None);
            for key in [
                "rules.new",
                "rules.test",
                "rules.list",
                "rules.unlisted",
                "rules.mode-tile",
                "rules.mode-float",
                "rules.small-windows",
                "rules.small-window-threshold",
            ] {
                let entry = index
                    .entries()
                    .iter()
                    .find(|entry| entry.key == key)
                    .unwrap_or_else(|| panic!("the search index has {key}"));
                assert!(
                    support::find_named(&page, &entry.anchor).is_some(),
                    "{style}: {key} lands on {}, which is named",
                    entry.anchor
                );
            }
        }
    });
}

/// What a reader changes in the default for the other windows and in the small-window line goes
/// to the state as one change each.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_default_for_the_other_windows_and_the_small_window_line_go_to_the_state() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, page) = open(style, look, false, None);

            // The radio that is not chosen is the one the reader presses.
            let (tile, float): (gtk4::CheckButton, gtk4::CheckButton) = (
                support::named(&page, "rules.mode-tile"),
                support::named(&page, "rules.mode-float"),
            );
            // "Organize" (tile) is the mode on: the exceptions float (`is_blacklist` true).
            let (pressed, blacklist) = if float.is_active() {
                (&tile, true)
            } else {
                (&float, false)
            };
            pressed.set_active(true);
            settle();
            assert_eq!(
                open.changes.borrow().last(),
                Some(&PreferencesChange::SetFloatingIsBlacklist(blacklist)),
                "{style}: the radio the reader presses is the default: {:?}",
                open.changes.borrow()
            );

            let before = open.changes.borrow().len();
            let small =
                support::find_named(&page, ControlId::RuleSmallWindows.id()).expect("the switch");
            // The anchor names the line that holds the switch, or the switch row itself.
            if let Some(switch) = support::find_typed::<gtk4::Switch>(&small) {
                switch.set_active(!switch.is_active());
            } else {
                small.set_property("active", !small.property::<bool>("active"));
            }
            settle();
            assert_eq!(
                open.changes.borrow().len(),
                before + 1,
                "{style}: the small-window switch is one change"
            );
        }
    });
}

/// The switch of a rule sends the rule's own change.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_rule_switch_sends_its_change() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, page) = open(style, look, false, None);
            let active = support::en_with("ui-rules-enabled-for", &[("app", "")]);
            let switch = named_like::<gtk4::Switch>(&page, &active)
                .pop()
                .unwrap_or_else(|| panic!("{style}: the rule has its switch"));

            switch.set_active(false);
            settle();
            assert!(
                matches!(
                    open.changes.borrow().last(),
                    Some(PreferencesChange::SetRuleEnabled { .. })
                ),
                "{style}: {:?}",
                open.changes.borrow()
            );
        }
    });
}

/// A switch the session refuses goes back to the value it confirmed, and the reason is in the
/// feedback band of the window, not under the row.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_refused_switch_goes_back_and_the_band_says_why() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let refusal = ChangeFailure::Rejected("the session refused".to_owned());
            let (open, page) = open(style, look, false, Some(refusal));
            let active = support::en_with("ui-rules-enabled-for", &[("app", "")]);
            let switch = named_like::<gtk4::Switch>(&page, &active)
                .pop()
                .expect("the switch");

            switch.set_active(false);
            settle();

            assert!(
                wait_for_feedback(&open.window, "the session refused"),
                "{style}: the feedback band says why: {:?}",
                feedback(&open.window)
            );
            assert!(
                support::wait_until(|| switch.is_active()),
                "{style}: the refused switch goes back to the confirmed value"
            );
            assert!(
                !texts(&rule_row(&page, "Firefox").upcast())
                    .iter()
                    .any(|text| text.contains("the session refused")),
                "{style}: the refusal is not a line under the row"
            );
        }
    });
}

/// The Edit and Remove buttons of a rule are named for the rule they act on, so that a screen
/// reader tells two rules apart.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_edit_and_remove_buttons_are_named_for_their_rule() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (_open, page) = open(style, look, false, None);
            let edit = support::en_with("ui-rules-edit-for", &[("app", "")]);
            let remove = support::en_with("ui-rules-remove-for", &[("app", "")]);
            for prefix in [edit, remove] {
                assert_eq!(
                    named_like::<gtk4::Button>(&page, &prefix).len(),
                    1,
                    "{style}: {prefix}"
                );
            }
        }
    });
}

/// Removing a rule says so in the look's toast with its Undo, and Undo restores the rule.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_removal_is_said_with_an_undo_that_restores_the_rule() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, page) = open(style, look, false, None);
            rule_row_button(&page, "Firefox", &en("ui-rules-remove")).emit_clicked();
            settle();
            assert!(
                matches!(
                    open.changes.borrow().last(),
                    Some(PreferencesChange::RemoveFloatingRule { .. })
                ),
                "{style}: {:?}",
                open.changes.borrow()
            );
            wait_for_undo(&open.window).emit_clicked();
            settle();
            assert!(
                matches!(
                    open.changes.borrow().last(),
                    Some(PreferencesChange::RestoreFloatingRule { .. })
                ),
                "{style}: {:?}",
                open.changes.borrow()
            );
        }
    });
}

/// The focus never lands on "Remove" of the rule that takes the place: a second Enter would remove
/// that rule too.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_removed_rule_never_hands_the_focus_to_the_next_remove() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let apps = ["Alpha", "Beta", "Gamma"];
            let floating = apps.map(|app| bundle(app, &[])).into();
            let (live, page) = live("removedFocus", style, &look, floating, vec![]);
            // The first rule, the last one, then the only one that is left.
            for (app, left) in [("Alpha", 2), ("Gamma", 1), ("Beta", 0)] {
                let name = support::en_with("ui-rules-remove-for", &[("app", app)]);
                let button = button_of(&page, &name);
                assert!(button.grab_focus(), "{style}: {name:?} takes the focus");
                button.emit_clicked();
                settle();
                assert_listed(&page, left, style);
                settle();
                let holder = gtk4::prelude::GtkWindowExt::focus(&live.open.window)
                    .unwrap_or_else(|| panic!("{style}: nothing has the focus after {name:?}"));
                let holder = name_of(&holder).unwrap_or_default();
                assert!(
                    !holder.starts_with(&en("ui-rules-remove")),
                    "{style}: after {name:?} the focus is on {holder:?}"
                );
            }
        }
    });
}

/// A removal the session refuses keeps the rule listed, offers no Undo and says why in the
/// feedback band.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_refused_removal_keeps_the_rule_and_the_band_says_why() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let refusal = ChangeFailure::Rejected("the session refused".to_owned());
            let (open, page) = open(style, look, false, Some(refusal));

            rule_row_button(&page, "Firefox", &en("ui-rules-remove")).emit_clicked();
            settle();

            assert!(
                wait_for_feedback(&open.window, "the session refused"),
                "{style}: the feedback band says why: {:?}",
                feedback(&open.window)
            );
            assert_eq!(rules_listed(&page), 1, "{style}: the rule stays");
            assert!(
                undo(&open.window).is_none(),
                "{style}: nothing to take back"
            );
        }
    });
}

/// What the other windows do by default is two named choices of one group: one of them is on,
/// choosing the other turns the first off and says so with one change. The session writes the
/// change, as the page reads its model again once a change is saved.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_default_for_the_other_windows_is_two_named_choices_of_one_group() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (live, page) = live(
                "defaultChoices",
                style,
                &look,
                vec![bundle("firefox", &[])],
                vec![],
            );
            let tile: gtk4::CheckButton = support::named(&page, "rules.mode-tile");
            let float: gtk4::CheckButton = support::named(&page, "rules.mode-float");

            for (radio, id) in [
                (&tile, "ui-rules-mode-tile-unlisted"),
                (&float, "ui-rules-mode-float-unlisted"),
            ] {
                assert_eq!(
                    support::accessible_property_text(
                        radio.upcast_ref::<gtk4::Widget>(),
                        gtk4::AccessibleProperty::Label
                    )
                    .as_deref(),
                    Some(en(id).as_str()),
                    "{style}: {id} names its radio"
                );
            }
            assert_ne!(
                tile.is_active(),
                float.is_active(),
                "{style}: exactly one of the two choices is on"
            );

            let (chosen, other) = if tile.is_active() {
                (&float, &tile)
            } else {
                (&tile, &float)
            };
            chosen.set_active(true);
            settle();

            assert!(!other.is_active(), "{style}: the two choices share a group");
            assert_eq!(
                *live.open.changes.borrow(),
                vec![PreferencesChange::SetFloatingIsBlacklist(
                    !float.is_active()
                )],
                "{style}"
            );
        }
    });
}

/// Tab walks every control of the page forward and Shift+Tab walks the same ones back: nothing
/// swallows the key and the reader can reach the default and the rules (WCAG 2.1.1, 2.1.2).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn tab_and_shift_tab_reach_the_default_and_the_controls_of_every_rule() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            let (open, page) = open(style, look, true, None);
            let new: gtk4::Button = support::named(&page, &support::rules_node(&["new"]));
            new.grab_focus();
            settle();

            let forward = focus_walk(&open.window, "Tab");
            new.grab_focus();
            settle();
            let backward = focus_walk(&open.window, "shift+Tab");

            // A control is reached by the stop that is it, sits inside it, or holds it: the row
            // of a list that holds a radio is the stop, and Enter on the row presses the radio.
            let reached = |walk: &[gtk4::Widget], name: &str| {
                let control = support::find_named(&page, name)
                    .unwrap_or_else(|| panic!("{name} is on the page"));
                walk.iter().any(|stop| {
                    *stop == control || stop.is_ancestor(&control) || control.is_ancestor(stop)
                })
            };
            // A radio group takes one stop: the choice that is on.
            let chosen =
                if support::named::<gtk4::CheckButton>(&page, "rules.mode-tile").is_active() {
                    "rules.mode-tile"
                } else {
                    "rules.mode-float"
                };
            let rows = support::rule_rows(&page);
            let enabled = |row: usize| {
                support::rule_row_control(&page, &rows[row], "enabled")
                    .widget_name()
                    .to_string()
            };
            for name in [
                chosen.to_owned(),
                ControlId::RuleSmallWindows.id().to_owned(),
                enabled(0),
                enabled(1),
            ] {
                assert!(
                    reached(&forward, &name),
                    "{style}: Tab reaches {name}: {:?}",
                    forward
                        .iter()
                        .map(|widget| widget.widget_name())
                        .collect::<Vec<_>>()
                );
                assert!(
                    reached(&backward, &name),
                    "{style}: Shift+Tab reaches {name}: {:?}",
                    backward
                        .iter()
                        .map(|widget| widget.widget_name())
                        .collect::<Vec<_>>()
                );
            }
        }
    });
}
