// SPDX-License-Identifier: GPL-3.0-or-later
//! Every table row is built, visible and of its kind in each look; and every
//! anchor the section page names is in the table or a listed sub-control.

use std::collections::BTreeSet;
use std::rc::Rc;

use gtk4::prelude::*;

use super::controls::CONTROLS;
use super::controls_table::Kind;
use super::session::{NOT_ON_THE_PAGE, offered_keys};
use super::session::{Session, for_each};
use super::table_checks::{SUBCONTROLS, TABLED};

/// The Layouts knobs the core draws only for a shown layout that has a main pane.
/// Anchors of groups the page draws from what the system reports (`about::hidden`), not from the
/// model the table is built with.
const SYSTEM_GROUPS: &[&str] = &["about.hidden"];
const MAIN_PANE_KNOBS: &[&str] = &["session.main-pane-count", "session.main-pane-ratio"];

use crate::support;
use support::find_stack;
pub fn is_type(widget: &gtk4::Widget, name: &str) -> bool {
    widget.type_().name() == name
}

/// The kind of control `widget` is, in the plain GTK or the Adwaita look.
pub fn kind_of(widget: &gtk4::Widget) -> Option<Kind> {
    if widget.has_css_class("tessera-drawn-chip") {
        // A chip states a fact (`Role::Label`) in a toggle button: a read-only label, not a
        // pressable control.
        Some(Kind::Label)
    } else if widget.is::<gtk4::Button>() || widget.is::<gtk4::ColorDialogButton>() {
        Some(Kind::Button)
    } else if widget.is::<gtk4::DropDown>() || is_type(widget, "AdwComboRow") {
        Some(Kind::Choice)
    } else if is_type(widget, "AdwSpinRow") || widget.is::<gtk4::SpinButton>() {
        // The box of a Number node the tree factory realizes is a spin button.
        Some(Kind::Number)
    } else if widget.is::<gtk4::Editable>() {
        let digits =
            widget.property::<gtk4::InputPurpose>("input-purpose") == gtk4::InputPurpose::Digits;
        Some(if digits { Kind::Number } else { Kind::Entry })
    } else if widget.find_property("active").is_some() {
        Some(Kind::Switch)
    } else if widget.is::<gtk4::ListBox>()
        || widget.is::<gtk4::FlowBox>()
        // The Adwaita look titles a list of rows with a group around it.
        || is_type(widget, "AdwPreferencesGroup")
        || (widget.is::<gtk4::Box>()
            && std::iter::successors(widget.first_child(), |child| child.next_sibling())
                .any(|child| child.has_css_class("tessera-group-frame")))
        // A group of radio options is a list of choices in a box.
        || (widget.is::<gtk4::Box>()
            && support::widgets_under(widget)
                .iter()
                .any(|child| child.is::<gtk4::CheckButton>()))
    {
        Some(Kind::List)
    } else if widget.is::<gtk4::Label>() || widget.has_css_class("info-row") || is_fact_row(widget)
    {
        Some(Kind::Label)
    } else if widget.is::<gtk4::ListBoxRow>() {
        // A libadwaita row takes the place of the `ListRow`: it is the control it holds.
        support::widgets_under(widget)
            .iter()
            .skip(1)
            .filter_map(kind_of)
            .find(|kind| !matches!(kind, Kind::Label | Kind::Container))
    } else if widget.is::<gtk4::Box>() {
        Some(Kind::Container)
    } else {
        None
    }
}

/// A read-only row the core declares as a `ListRow` over an `Info`: a plain box that holds text
/// and nothing the reader can act on.
fn is_fact_row(widget: &gtk4::Widget) -> bool {
    let under = support::widgets_under(widget);
    widget.is::<gtk4::Box>()
        && under.iter().any(|w| w.is::<gtk4::Label>())
        && under
            .iter()
            .all(|w| w.is::<gtk4::Box>() || w.is::<gtk4::Label>())
}

/// Every table row is built, visible and of its kind in each look; and every
/// anchor the section page names is in the table or a listed sub-control.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn each_tabled_control_is_built_with_its_kind_in_every_look() {
    for_each(|locale, style, look| {
        let tag = format!("{style}.{locale}.kinds");
        let session = Session::open(&tag, locale, Rc::clone(look), Ok(()));
        let offered = offered_keys(locale);
        for section in TABLED {
            session.show(section.id());
            for control in CONTROLS.iter().filter(|c| {
                c.section == section && offered.contains(c.key) && !NOT_ON_THE_PAGE.contains(&c.key)
            }) {
                let widget = session.named(&tag, control.anchor);
                // A sub-control shown only while its switch is on (the MCP mode) is
                // built but hidden here; the main-pane knobs belong to a layout with a main
                // pane (`pages::layouts::main_pane`), which the shown layout may not be.
                assert!(
                    support::is_shown(&widget)
                        || SUBCONTROLS.contains(control.anchor)
                        || MAIN_PANE_KNOBS.contains(&control.anchor),
                    "{tag}: {} is hidden",
                    control.anchor
                );
                assert_eq!(
                    kind_of(&widget),
                    Some(control.kind),
                    "{tag}: {} is a {}",
                    control.anchor,
                    widget.type_().name()
                );
            }

            let page = find_stack(&session.root())
                .and_then(|stack| stack.child_by_name(section.id()))
                .expect("the section page");
            let prefix = section.id();
            let mut named = BTreeSet::new();
            named.extend(
                support::widgets_under(&page)
                    .iter()
                    .map(|widget| widget.widget_name().to_string())
                    .filter(|name| name.starts_with(&format!("{prefix}."))),
            );
            let listed = |name: &str| {
                CONTROLS.iter().any(|c| c.anchor == name)
                    || SUBCONTROLS.contains(name)
                    || SYSTEM_GROUPS.contains(&name)
            };
            // The peer names a number row's knob `<row anchor>-slider`: listed with its row.
            let unlisted: Vec<_> = named
                .iter()
                .filter(|name| !listed(name) && !name.strip_suffix("-slider").is_some_and(listed))
                .collect();
            assert!(
                unlisted.is_empty(),
                "{tag}/{}: widgets absent from the table: {unlisted:?}",
                section.id()
            );
        }
    });
}
