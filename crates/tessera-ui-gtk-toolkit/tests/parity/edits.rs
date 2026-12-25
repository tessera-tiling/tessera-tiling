// SPDX-License-Identifier: GPL-3.0-or-later
//! The number, entry and button rows report what the reader typed or clicked,
//! and About shows its read-only facts.

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::PreferencesChange;

use super::controls::CONTROLS;
use super::controls_table::Kind;
use super::kinds::is_type;
use super::session::{Session, for_each, model_with_looks};
use crate::support;
use tessera_i18n::Localizer;
use tessera_ui::preferences::AboutState;

use support::settle;

/// A number or entry control and the change that proves it reported.
struct EditRow {
    anchor: &'static str,
    reports: fn(&PreferencesChange, f64) -> bool,
}

const EDIT_ROWS: &[EditRow] = &[
    EditRow {
        anchor: "session.main-pane-count",
        reports: |change, v| *change == PreferencesChange::SetMainPaneCount(v as u32),
    },
    EditRow {
        anchor: "session.main-pane-ratio",
        reports: |change, v| *change == PreferencesChange::SetMainPaneRatio(v as u32),
    },
    EditRow {
        anchor: "layouts.resize-interval",
        reports: |change, v| *change == PreferencesChange::SetWindowResizeStep(v),
    },
    EditRow {
        anchor: "window-rules.small-threshold",
        reports: |change, _| matches!(change, PreferencesChange::SetRules(_)),
    },
];

fn number_of(widget: &gtk4::Widget) -> f64 {
    match widget.downcast_ref::<gtk4::Editable>() {
        Some(editable) if !is_type(widget, "AdwSpinRow") => {
            editable.text().parse().expect("a number in the entry")
        }
        _ => widget.property::<f64>("value"),
    }
}

fn set_number(widget: &gtk4::Widget, value: f64) {
    match widget.downcast_ref::<gtk4::Editable>() {
        Some(_) if !is_type(widget, "AdwSpinRow") => type_into(widget, &value.to_string(), true),
        _ => widget.set_property("value", value),
    }
}

/// Every number and entry row of the table reports the value typed into it;
/// the buttons report their command or show their confirmation.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn number_entry_and_button_rows_dispatch_in_every_look() {
    for row in EDIT_ROWS {
        assert!(
            CONTROLS
                .iter()
                .any(|c| c.anchor == row.anchor && matches!(c.kind, Kind::Number | Kind::Entry)),
            "{} is not a number or entry row of the table",
            row.anchor
        );
    }
    for_each(|locale, style, look| {
        let tag = format!("{style}.{locale}.edit");
        let session = Session::open(&tag, locale, Rc::clone(look), Ok(()));

        for row in EDIT_ROWS {
            // The id of a control no longer starts with the slug of its page: the table says where it is.
            let section = CONTROLS
                .iter()
                .find(|c| c.anchor == row.anchor)
                .expect("the edit row is in the table")
                .section;
            session.show(section.id());
            let widget = session.named(&tag, row.anchor);
            let current = number_of(&widget);
            let next = if row.anchor == "session.main-pane-ratio" {
                tessera_ui::preferences::pages::layouts::MAIN_PANE_SIZES
                    .into_iter()
                    .map(f64::from)
                    .find(|size| *size > current)
                    .expect("a main-pane step follows the initial value")
            } else {
                current + 1.0
            };
            session.reported.borrow_mut().clear();

            set_number(&widget, next);
            settle();

            assert!(
                session
                    .reported
                    .borrow()
                    .iter()
                    .any(|c| (row.reports)(c, next)),
                "{tag}: {} reported {:?} for {next}",
                row.anchor,
                session.reported.borrow()
            );
        }

        let click = |anchor: &str| {
            let widget = session.named(&tag, anchor);
            let button = widget
                .clone()
                .downcast::<gtk4::Button>()
                .ok()
                .or_else(|| {
                    support::widgets_under(&widget)
                        .into_iter()
                        .find_map(|child| child.downcast::<gtk4::Button>().ok())
                })
                .unwrap_or_else(|| panic!("{tag}: {anchor} is a button"));
            button.emit_clicked();
            settle();
        };

        session.show("layouts");
        session.reported.borrow_mut().clear();
        click("layouts.custom-layouts-folder");
        assert!(
            session
                .reported
                .borrow()
                .contains(&PreferencesChange::OpenCustomLayoutsFolder),
            "{tag}: the folder button reported {:?}",
            session.reported.borrow()
        );

        // The copy confirmation is announced (`a11y::announced_outcomes`), not drawn on the page
        // the core's tree describes; a copy changes no setting.
        session.show("about");
        session.reported.borrow_mut().clear();
        click(tessera_ui::preferences::pages::about::DEBUG_COPY);
        assert!(
            session.reported.borrow().is_empty(),
            "{tag}: debug.copy reported {:?}",
            session.reported.borrow()
        );
    });
}

/// About shows the binary's own version and license, read-only, in every
/// locale and look; it reports no change.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn about_shows_the_version_and_license_without_reporting_a_change() {
    for_each(|locale, style, look| {
        let tag = format!("{style}.{locale}.about");
        let session = Session::open(&tag, locale, Rc::clone(look), Ok(()));
        session.show("about");

        // GTK anchors the value label; Adwaita anchors the read-only row, whose
        // subtitle is the value.
        let text_of = |anchor: &str| {
            let widget = session.named(&tag, anchor);
            match widget.downcast_ref::<gtk4::Label>() {
                Some(label) => label.text().to_string(),
                None if widget.find_property("subtitle").is_some() => widget
                    .property::<Option<String>>("subtitle")
                    .unwrap_or_else(|| panic!("{tag}: {anchor} has no subtitle")),
                // A row of the tree factory: the texts it holds.
                None => {
                    let mut said = Vec::new();
                    support::walk(&widget, &mut |inner| {
                        if let Some(label) = inner.downcast_ref::<gtk4::Label>() {
                            said.push(label.text().to_string());
                        }
                    });
                    said.join(" ")
                }
            }
        };
        // The version and the license are one line, "Version 0.1.0 · License MIT"; the license
        // fold holds its summary.
        // Both expectations come from the core report, so a future core/provider
        // disagreement fails here.
        let core = AboutState::new(
            model_with_looks(&Localizer::with_locale(locale)),
            Rc::new(Localizer::with_locale(locale)),
        );
        let version_line = text_of("about.version");
        assert!(
            version_line.contains(core.version()) && version_line.contains(core.license()),
            "{tag}: {version_line}"
        );
        assert!(
            !text_of("about.license").is_empty()
                && text_of("about.license").contains(core.license()),
            "{tag}: the license summary"
        );
        assert!(session.reported.borrow().is_empty(), "{tag}: no change");
    });
}

/// Records `accelerator` on the shortcut row whose Change button is `control`,
/// as the reader would: "Change", then the combination.
pub fn record_chord(control: &gtk4::Widget, accelerator: &str) {
    let (key, state) =
        gtk4::accelerator_parse(accelerator).expect("the table holds a valid accelerator");
    let button = control
        .downcast_ref::<gtk4::Button>()
        .expect("the anchor of a shortcut row is its Change button");
    support::record_shortcut(button, key, state);
}

/// The text of an entry-like control, set as the reader would type it.
pub fn type_into(control: &gtk4::Widget, text: &str, activate: bool) {
    if let Some(entry) = control.downcast_ref::<gtk4::Entry>() {
        entry.set_text(text);
        if activate {
            entry.emit_activate();
        }
    } else if let Some(editable) = control.downcast_ref::<gtk4::Editable>() {
        editable.set_text(text);
        if activate {
            // A spin button takes what was typed on Enter; an entry row has its own signal.
            if let Some(spin) = control.downcast_ref::<gtk4::SpinButton>() {
                spin.update();
                spin.emit_by_name::<()>("activate", &[]);
            } else {
                control.emit_by_name::<()>("entry-activated", &[]);
            }
        }
    } else {
        panic!(
            "{} is neither an Entry nor an Editable",
            control.widget_name()
        );
    }
    settle();
}
