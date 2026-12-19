// SPDX-License-Identifier: GPL-3.0-or-later
//! UI parity inventory of the libadwaita preferences chrome (`AdwLook`).
//!
//! Every section the neutral model declares (`SECTIONS`) is built, reachable
//! through the sidebar, dispatches its edits, and a refused edit surfaces in
//! the `AdwBanner` without losing the section.
//!
//! The inventory is `SECTIONS` itself; the order is pinned in `tessera-ui`
//! (`preferences_model_tabs`), not repeated here.

use crate::support;

use crate::support::session::{
    OnChange, application, banner_retry, banner_text, has_label, is, open,
};
use crate::support::{
    adwaita_look, find_widget, named, section_stack, sidebar, sidebar_rows, wait_until,
};

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_settings::Settings;
use tessera_ui::preferences::navigation::SECTIONS;
use tessera_ui::{PreferencesChange, PreferencesModel};
use tessera_ui_gtk_toolkit::configure_application_with_look;
use tessera_ui_gtk_toolkit::preferences::PreferencesServices;

const APP: &str = "AdwParityInventory";

/// The sections of the neutral model, in display order: the inventory is `SECTIONS`, so a
/// section added or removed there is built and checked here without a second list.
fn inventory() -> Vec<&'static str> {
    SECTIONS.iter().map(|section| section.slug).collect()
}

fn accept_all() -> OnChange {
    Rc::new(|_| Ok(()))
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn adwaita_builds_every_section_as_a_page_with_groups() {
    if !support::require_adwaita_display("adwaita_builds_every_section_as_a_page_with_groups") {
        return;
    }

    crate::support::synced(|| {
        let app = application(APP, "builds");
        let window = open(&app, "en", accept_all());
        assert_eq!(window.type_().name(), "AdwApplicationWindow");
        let root = window.clone().upcast::<gtk4::Widget>();
        let stack = section_stack(&root);

        let inventory = inventory();
        assert_eq!(
            stack.pages().n_items() as usize,
            inventory.len(),
            "no section is missing and none is extra"
        );
        assert_eq!(
            stack.visible_child_name().as_deref(),
            Some(tessera_ui::SectionId::Session.id()),
            "the window opens on Areas and windows, not on the first sidebar entry"
        );
        for slug in inventory {
            let page = stack
                .child_by_name(slug)
                .unwrap_or_else(|| panic!("section {slug} has no page"));
            assert!(
                is(&page, "AdwPreferencesPage"),
                "{slug} is not an AdwPreferencesPage"
            );
            assert!(
                find_widget(&page, &|w| is(w, "AdwPreferencesGroup")).is_some(),
                "{slug} holds no AdwPreferencesGroup: empty section"
            );
        }
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_sidebar_list_switches_across_every_section() {
    if !support::require_adwaita_display("the_sidebar_list_switches_across_every_section") {
        return;
    }

    crate::support::synced(|| {
        let localizer = support::en_localizer();
        let app = application(APP, "sidebar");
        let window = open(&app, "en", accept_all());
        let root = window.clone().upcast::<gtk4::Widget>();
        let stack = section_stack(&root);
        let list = sidebar(&root);
        let buttons = sidebar_rows(&list);
        let offered = support::offered_sections();
        assert_eq!(buttons.len(), offered.len());

        // Forward, then back, so a section is left and re-entered.
        let order: Vec<usize> = (0..buttons.len()).chain((0..buttons.len()).rev()).collect();
        for index in order {
            let section = offered[index];
            buttons[index].emit_activate();
            assert!(
                wait_until(|| stack.visible_child_name().as_deref() == Some(section.id())),
                "the sidebar did not open {}",
                section.id()
            );
            let selected = list.selected_row().expect("a sidebar row is selected");
            assert!(
                has_label(selected.upcast_ref(), &section.title(&localizer)),
                "the selected row is not {}",
                section.id()
            );
        }
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn control_changes_dispatch_from_more_than_one_section() {
    if !support::require_adwaita_display("control_changes_dispatch_from_more_than_one_section") {
        return;
    }

    crate::support::synced(|| {
        let app = application(APP, "dispatch");
        let reported = Rc::new(RefCell::new(Vec::new()));
        let sink = Rc::clone(&reported);
        let window = open(
            &app,
            "en",
            Rc::new(move |change| {
                sink.borrow_mut().push(change);
                Ok(())
            }),
        );
        let root = window.clone().upcast::<gtk4::Widget>();
        // The window sends the edits of the page it shows: each switch is flipped on its page.
        let stack = section_stack(&root);
        stack.set_visible_child_name("spacing");
        named::<gtk4::Widget>(&root, "spacing.smart-margins").set_property("active", true);
        assert!(
            wait_until(|| reported
                .borrow()
                .contains(&PreferencesChange::SetSmartWindowMargins(true))),
            "the General switch dispatched nothing"
        );

        let before = reported.borrow().len();
        stack.set_visible_child_name("mouse");
        named::<gtk4::Widget>(&root, "general.focus-follows-mouse").set_property("active", true);
        assert!(
            wait_until(|| reported.borrow().len() > before),
            "the Mouse switch dispatched nothing"
        );
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_refused_edit_surfaces_in_the_banner_without_losing_the_section() {
    if !support::require_adwaita_display(
        "a_refused_edit_surfaces_in_the_banner_without_losing_the_section",
    ) {
        return;
    }

    crate::support::synced(|| {
        let app = application(APP, "banner");
        let accepting = Rc::new(Cell::new(false));
        let attempts = Rc::new(Cell::new(0_u32));
        let window = open(&app, "en", {
            let accepting = Rc::clone(&accepting);
            let attempts = Rc::clone(&attempts);
            Rc::new(move |_| {
                attempts.set(attempts.get() + 1);
                if accepting.get() {
                    Ok(())
                } else {
                    Err(tessera_ui::ChangeFailure::Rejected(
                        "refused by the inventory".to_owned(),
                    ))
                }
            })
        });
        let root = window.clone().upcast::<gtk4::Widget>();
        let stack = section_stack(&root);
        assert!(banner_text(&root).is_none(), "no feedback before an edit");

        // Leave General, then edit a General control: the selection is the
        // reader's, the refusal must not move it.
        let other = support::offered_sections()
            .iter()
            .position(|section| section.id() == "spacing")
            .expect("the model has an Appearance section");
        sidebar_rows(&sidebar(&root))[other].emit_activate();
        assert!(wait_until(
            || stack.visible_child_name().as_deref() == Some("spacing")
        ));
        named::<gtk4::Widget>(&root, "spacing.smart-margins").set_property("active", true);

        assert!(
            wait_until(|| banner_text(&root).is_some()),
            "a refused edit left no banner"
        );
        assert!(
            banner_text(&root)
                .expect("the banner shows")
                .contains("refused by the inventory"),
            "the banner does not say why the edit was refused"
        );
        assert_eq!(
            stack.visible_child_name().as_deref(),
            Some("spacing"),
            "the refusal moved the section"
        );

        // Retry dispatches the refused edit again, and the section holds.
        let before = attempts.get();
        accepting.set(true);
        banner_retry(&root).emit_clicked();
        assert!(
            attempts.get() > before,
            "the retry button dispatched nothing"
        );
        assert_eq!(stack.visible_child_name().as_deref(), Some("spacing"));
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn with_two_monitors_layouts_has_the_per_monitor_switch_and_follow_lives_on_areas() {
    if !support::require_adwaita_display(
        "with_two_monitors_layouts_has_the_per_monitor_switch_and_follow_lives_on_areas",
    ) {
        return;
    }

    crate::support::synced(|| {
        let app = application(APP, "areas-monitors");
        let mut model =
            PreferencesModel::from_config(Settings::default(), &support::en_localizer());
        model.outputs = vec!["DP-1".to_owned(), "HDMI-1".to_owned()];
        let snapshot = model.clone();
        let reported = Rc::new(RefCell::new(Vec::new()));
        let sink = Rc::clone(&reported);
        configure_application_with_look(
            &app,
            adwaita_look(),
            model,
            PreferencesServices::new(
                Rc::new(move || snapshot.clone()),
                Rc::new(move |change| {
                    sink.borrow_mut().push(change);
                    Ok(())
                }),
            ),
        );
        app.activate_action("preferences", None);
        assert!(wait_until(|| app.windows().len() == 1));
        let window = app.windows()[0].clone();
        window.present();
        let root = window.clone().upcast::<gtk4::Widget>();
        section_stack(&root).set_visible_child_name("layouts");

        // The page lists every monitor through the per-monitor switch; the one-monitor
        // Scope and Output choices are gone.
        named::<gtk4::Widget>(&root, "session.arrangement");
        assert!(
            find_widget(&root, &|widget| widget.widget_name() == "session.output").is_none(),
            "Layouts no longer carries the single-output selector"
        );
        assert!(
            find_widget(&root, &|widget| widget.widget_name()
                == "layouts.follow-space")
            .is_none(),
            "Layouts no longer carries the follow switch"
        );
        section_stack(&root).set_visible_child_name("session");
        named::<gtk4::Widget>(&root, "workspaces.follow-thrown").set_property("active", false);
        assert!(
            wait_until(|| reported
                .borrow()
                .contains(&PreferencesChange::SetFollowSpaceThrownWindows(false))),
            "the Areas follow switch dispatched nothing"
        );
        window.destroy();
    });
}
