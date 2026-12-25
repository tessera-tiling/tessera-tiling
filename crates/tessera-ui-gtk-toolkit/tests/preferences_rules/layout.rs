// SPDX-License-Identifier: GPL-3.0-or-later
//! The size of the rule editor card, through the real Rules page: its width is the one the core
//! declares (`Measure::FormDialogWidth`, read from the table of the look) in the four states of
//! the form, and its height does not move when the reason line empties.

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::Measure;
use tessera_ui_tables::gtk::GnomeHig;

use crate::support::{self, settle, wait_until};
use crate::window::section_window;

/// One state of the form: whether the rule floats, whether it names an application.
struct Shot {
    state: &'static str,
    width: i32,
    height: i32,
    /// The reason line says why Save is off.
    reason: bool,
}

fn english(id: &str) -> String {
    Localizer::with_locale("en").text(id)
}

fn floating_checkbox(form: &gtk4::Widget) -> gtk4::CheckButton {
    let labels = [
        english("ui-rules-effect-float"),
        english("ui-rules-effect-tile"),
    ];
    support::find_widget(form, &|widget| {
        widget
            .downcast_ref::<gtk4::CheckButton>()
            .is_some_and(|check| {
                check
                    .label()
                    .is_some_and(|label| labels.iter().any(|text| text == label.as_str()))
            })
    })
    .and_then(|widget| widget.downcast().ok())
    .expect("the editor has the checkbox that floats windows")
}

/// The editor of the Rules page, opened with the "New rule" button: the plain look shows it in
/// a modal window of its own.
fn open_editor(window: &gtk4::ApplicationWindow) -> gtk4::Widget {
    let new: gtk4::Button = support::named(window.upcast_ref(), &support::rules_node(&["new"]));
    new.emit_clicked();
    settle();
    support::find_named_or_in_dialogs(window.upcast_ref(), "rules.editor")
        .filter(gtk4::Widget::is_mapped)
        .map(support::with_footer)
        .expect("the editor opens as a sheet over the window")
}

/// The size of `form` once its layout has stopped moving: a dialog that opens or grows animates.
fn settled_size(form: &gtk4::Widget) -> (i32, i32) {
    let mut last = (form.width(), form.height());
    for _ in 0..10 {
        support::settle_layout();
        let now = (form.width(), form.height());
        if now == last {
            break;
        }
        last = now;
    }
    last
}

/// Whether the reason line reads a reason Save is off for.
fn reason_shown(form: &gtk4::Widget) -> bool {
    let reasons = [
        english("ui-rule-editor-needs-app"),
        english("ui-rule-editor-needs-effect"),
    ];
    support::find_widget(form, &|widget| {
        widget.is_mapped()
            && widget
                .downcast_ref::<gtk4::Label>()
                .is_some_and(|label| reasons.iter().any(|reason| *reason == label.text()))
    })
    .is_some()
}

/// The editor in its four states, in the order a reader gets to them: the form opens floating
/// and empty; the reader names the application, unchecks "float", and clears the application.
fn four_states(id: &str) -> Vec<Shot> {
    let (_app, window) = section_window(id, "rules", Rc::new(|_| Ok(())));
    assert!(
        wait_until(|| window.is_active()),
        "the preferences window is active"
    );
    let form = open_editor(&window);
    let app: gtk4::Entry = support::named(window.upcast_ref(), "rules.editor.app");
    let float = floating_checkbox(&form);
    assert!(float.is_active(), "a new rule opens floating");

    let mut shots = Vec::new();
    let mut shoot = |state: &'static str| {
        let (width, height) = settled_size(&form);
        shots.push(Shot {
            state,
            width,
            height,
            reason: reason_shown(&form),
        });
    };
    shoot("floating on, app empty");
    app.set_text("firefox");
    shoot("floating on, app named");
    float.set_active(false);
    shoot("floating off, app named");
    app.set_text("");
    shoot("floating off, app empty");
    window.destroy();
    shots
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_card_is_as_wide_as_the_core_declares_in_every_state() {
    gtk4::test_synced(|| {
        let declared = GnomeHig.metric(Measure::FormDialogWidth) as i32;
        for shot in four_states("rules-layout-width") {
            assert_eq!(
                shot.width, declared,
                "gtk, {}: the card is the declared width",
                shot.state
            );
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_card_height_does_not_change_when_the_reason_line_empties() {
    gtk4::test_synced(|| {
        let least = GnomeHig.metric(Measure::FormDialogMinHeight) as i32;
        let shots = four_states("rules-layout-height");
        let reasons: Vec<bool> = shots.iter().map(|shot| shot.reason).collect();
        assert_eq!(
            reasons,
            [true, false, true, true],
            "the reason line is empty only for a floating rule with an application"
        );
        let heights: Vec<(&str, i32)> = shots.iter().map(|s| (s.state, s.height)).collect();
        // Same application, only the effect differs: the reason line goes from a sentence to nothing.
        assert_eq!(
            shots[1].height, shots[2].height,
            "gtk: the card keeps its height when the reason line empties: {heights:?}"
        );
        assert!(
            shots.iter().all(|shot| shot.height >= least),
            "gtk: the card is at least the declared least height {least}: {heights:?}"
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_dialog_size_does_not_change_when_toggling_keep_floating() {
    gtk4::test_synced(|| {
        let (_app, window) =
            section_window("rules-layout-toggle-floating", "rules", Rc::new(|_| Ok(())));
        assert!(
            wait_until(|| window.is_active()),
            "the preferences window is active"
        );
        let form = open_editor(&window);
        let dialog = form
            .root()
            .map(|root| root.upcast::<gtk4::Widget>())
            .expect("the rule editor sits in its dialog window");
        let app: gtk4::Entry = support::named(window.upcast_ref(), "rules.editor.app");
        let float = floating_checkbox(&form);
        assert!(float.is_active(), "a new rule opens floating");

        let before = settled_size(&dialog);
        let form_before = settled_size(&form);
        assert!(
            before.0 > 0 && before.1 > 0,
            "dialog has non-zero size: {before:?}"
        );

        float.set_active(false);
        assert_eq!(
            settled_size(&dialog),
            before,
            "gtk: dialog width and height stay unchanged when unchecking Keep floating (empty app)"
        );
        assert_eq!(
            settled_size(&form),
            form_before,
            "gtk: form width and height stay unchanged when unchecking Keep floating (empty app)"
        );

        float.set_active(true);
        assert_eq!(
            settled_size(&dialog),
            before,
            "gtk: dialog width and height stay unchanged when re-checking Keep floating (empty app)"
        );

        app.set_text("firefox");
        let named_before = settled_size(&dialog);
        assert_eq!(
            named_before, before,
            "gtk: dialog width and height stay unchanged after naming the app"
        );

        float.set_active(false);
        assert_eq!(
            settled_size(&dialog),
            before,
            "gtk: dialog width and height stay unchanged when unchecking Keep floating (named app)"
        );

        float.set_active(true);
        assert_eq!(
            settled_size(&dialog),
            before,
            "gtk: dialog width and height stay unchanged when re-checking Keep floating (named app)"
        );

        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_order_keys_are_key_caps_in_one_row() {
    gtk4::test_synced(|| {
        let (_app, window) = section_window("rules-order-hint", "rules", Rc::new(|_| Ok(())));
        assert!(wait_until(|| window.is_active()));
        let hint = english("ui-rules-area-hint");
        let sentence = support::find_widget(window.upcast_ref(), &|widget| {
            widget
                .downcast_ref::<gtk4::Label>()
                .is_some_and(|label| label.text().starts_with(hint.as_str()))
        })
        .expect("the order hint is drawn on the page");
        // A wrapping group holds each child in a flow child of its own.
        let at = match sentence.parent() {
            Some(parent) if parent.is::<gtk4::FlowBoxChild>() => parent,
            _ => sentence.clone().upcast::<gtk4::Widget>(),
        };
        let row = at
            .next_sibling()
            .and_then(|next| {
                next.clone()
                    .downcast::<gtk4::FlowBoxChild>()
                    .ok()
                    .and_then(|slot| slot.child())
                    .unwrap_or(next)
                    .downcast::<gtk4::Box>()
                    .ok()
            })
            .expect("the keys of the order hint are one box beside the sentence");
        let mut parts = Vec::new();
        let mut child = row.first_child();
        while let Some(widget) = child {
            let label = widget.downcast_ref::<gtk4::Label>().expect("a label");
            parts.push((label.text().to_string(), label.has_css_class("keycap")));
            // Half a pixel is lost above, never below, when the row is an odd number taller.
            let part = label.compute_bounds(&row).expect("allocated");
            let below = row.height() as f32 - part.y() - part.height();
            assert!(
                (0.0..=1.0).contains(&(below - part.y())),
                "{:?} is not in the middle of its row: {} above, {below} below",
                label.text(),
                part.y()
            );
            child = widget.next_sibling();
        }
        let localizer = Rc::new(Localizer::with_locale("en"));
        let order_hint = tessera_ui::preferences::RulesState::new(
            tessera_ui::PreferencesModel::new(&localizer),
            Rc::clone(&localizer),
            Rc::new(|| tessera_ui::preferences::OpenWindows::Unsupported),
            None,
        )
        .order_hint();
        let chord_start = order_hint
            .iter()
            .position(|part| matches!(part, tessera_ui::preferences::Segment::Key(_)))
            .expect("the order hint has a key cap");
        let chord = &order_hint[chord_start..];
        let expected_caps = chord
            .iter()
            .filter(|part| matches!(part, tessera_ui::preferences::Segment::Key(_)))
            .count();
        let expected_words = chord
            .iter()
            .filter(|part| matches!(part, tessera_ui::preferences::Segment::Text(_)))
            .count();
        let caps = parts.iter().filter(|part| part.1).count();
        let words: Vec<&str> = parts
            .iter()
            .filter(|p| !p.1)
            .map(|p| p.0.as_str())
            .collect();
        assert_eq!(
            caps, expected_caps,
            "key caps follow core order hint: {parts:?}"
        );
        assert_eq!(
            words.len(),
            expected_words,
            "words follow core order hint: {parts:?}"
        );
        window.destroy();
    });
}

/// At 430 px the controls of a rule row share one line: the switch is centred on the same
/// line as the edit button, not below it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_switch_of_a_rule_is_centred_with_its_buttons_at_430_px() {
    gtk4::test_synced(|| {
        let open = support::new_pages(Rc::new(tessera_ui_gtk_toolkit::preferences::PlainLook))
            .id("gtkPages.rules-controls-430")
            .size(430, 900)
            .open();
        support::section_stack(open.window.upcast_ref()).set_visible_child_name("rules");
        settle();
        let root = open.window.upcast_ref::<gtk4::Widget>();
        let rows = support::rule_rows(root);
        assert!(!rows.is_empty(), "the page lists rules");
        let center = |widget: &gtk4::Widget| {
            let bounds = widget.compute_bounds(root).expect("bounds");
            bounds.y() + bounds.height() / 2.0
        };
        for row in &rows {
            let switch = support::rule_row_control(root, row, "enabled");
            let edit = support::rule_row_control(root, row, "edit");
            support::settle_until("the row controls are laid out", || switch.height() > 0);
            let (a, b) = (center(&switch), center(&edit));
            assert!(
                (a - b).abs() <= 1.0,
                "{}: switch centre {a} vs edit button centre {b}",
                row.widget_name()
            );
        }
    });
}

/// A list of the Rules page with no rule says so in the `.empty` block: the block keeps the
/// core's look-box padding around its lines, in a card drawn as the one of a list with rows.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_empty_list_is_a_padded_block_in_a_list_card() {
    for (width, height) in [(1120, 900), (430, 900)] {
        // Each list empty in turn, the other one keeping its rules.
        for (empty, full) in [
            ("rules.list", "rules.area-order"),
            ("rules.area-order", "rules.list"),
        ] {
            gtk4::test_synced(move || {
                let open =
                    support::new_pages(Rc::new(tessera_ui_gtk_toolkit::preferences::PlainLook))
                        .id(&format!("gtkPages.rules-empty-{width}-{empty}"))
                        .model(move |model| {
                            if empty == "rules.list" {
                                model.floating.applications.clear();
                            } else {
                                model.workspace_assignment_rows.clear();
                            }
                        })
                        .size(width, height)
                        .open();
                support::section_stack(open.window.upcast_ref()).set_visible_child_name("rules");
                settle();
                support::assert_empty_list_card(
                    open.window.upcast_ref(),
                    empty,
                    Some(full),
                    &format!("{width} px"),
                );
                open.window.close();
            });
        }
    }
}
