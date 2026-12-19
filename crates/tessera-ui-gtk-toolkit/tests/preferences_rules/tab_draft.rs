// SPDX-License-Identifier: GPL-3.0-or-later
//! A preferences window keeps an unconfirmed entry across a tab switch, carries no permanent
//! saved badge and shows its list headers without one.

use std::cell::Cell;
use std::rc::Rc;

use crate::support::{self, find_named_as, find_widget};
use crate::window::{model_window, section_window};
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::{PreferencesChange, PreferencesModel};
use tessera_ui_gtk_toolkit::present_preferences;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn switching_tabs_preserves_unconfirmed_appearance_entry() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = support::application("app.tesseratiling.test.preferences_tab_draft");
        let model = PreferencesModel::new(&Localizer::with_locale("en"));
        let changes = Rc::new(Cell::new(0));
        let count = Rc::clone(&changes);
        let window = present_preferences(
            &app,
            &tessera_ui_gtk_toolkit::preferences::PlainLook,
            &model,
            Rc::new(move |_: PreferencesChange| count.set(count.get() + 1)),
        );
        let root = window.upcast::<gtk4::Widget>();
        let stack = support::section_stack(&root);
        stack.set_visible_child_name("spacing");
        let appearance = stack.child_by_name("spacing").expect("appearance tab");
        let entry = find_named_as::<gtk4::SpinButton>(&appearance, "tiling.padding")
            .expect("appearance padding entry");

        entry.set_text("invalid draft");
        assert_eq!(changes.get(), 0, "invalid input must remain unconfirmed");
        stack.set_visible_child_name("layouts");
        assert_eq!(stack.visible_child_name().as_deref(), Some("layouts"));
        stack.set_visible_child_name("spacing");
        assert_eq!(stack.visible_child_name().as_deref(), Some("spacing"));
        assert_eq!(entry.text().as_str(), "invalid draft");
        assert_eq!(changes.get(), 0);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_saved_control_has_no_permanent_badge() {
    gtk4::test_synced(|| {
        let (_app, window) = section_window("no-badge", "rules", Rc::new(|_| Ok(())));
        let saved = Localizer::with_locale("en").text("ui-destination-saved");
        let switch = find_widget(window.upcast_ref(), &|widget| widget.is::<gtk4::Switch>())
            .expect("a listed switch");
        let beside = switch.parent().expect("the control area");
        let mut sibling = beside.first_child();
        while let Some(widget) = sibling {
            assert!(
                widget
                    .downcast_ref::<gtk4::Label>()
                    .is_none_or(|label| label.text() != saved),
                "the saved badge is not repeated beside every control"
            );
            sibling = widget.next_sibling();
        }
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn list_headers_carry_no_saved_badge() {
    gtk4::test_synced(|| {
        let localizer = Localizer::with_locale("en");
        let saved_badge = localizer.text("ui-destination-saved");

        let model = PreferencesModel::new(&localizer);
        let (_app, window) = model_window("layouts-badges", "layouts", model, Rc::new(|_| Ok(())));

        // The cycle list header carries no saved badge.
        let cycle_heading_text = localizer.text("ui-section-layouts-cycle");
        let cycle_widget = find_widget(window.upcast_ref(), &|widget| {
            widget
                .downcast_ref::<gtk4::Label>()
                .is_some_and(|l| l.text() == cycle_heading_text)
        })
        .expect("cycle heading found");
        let parent = cycle_widget.parent().expect("cycle heading has parent");
        let mut sibling = parent.first_child();
        while let Some(w) = sibling {
            if let Some(label) = w.downcast_ref::<gtk4::Label>() {
                assert_ne!(
                    label.text(),
                    saved_badge,
                    "cycle header carries saved badge"
                );
            }
            sibling = w.next_sibling();
        }

        window.destroy();
    });
}
