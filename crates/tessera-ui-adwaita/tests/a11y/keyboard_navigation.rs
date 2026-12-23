// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;
use crate::support::DISPLAY_PROFILES;
use crate::support::test_env;

use crate::support::{adwaita_look, find_stack, find_widget};

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::SectionId;
use tessera_ui::{PreferencesChange, PreferencesModel};
use tessera_ui_gtk_toolkit::configure_application_with_look;
use tessera_ui_gtk_toolkit::preferences::PreferencesServices;

use crate::support::wait_until;

/// A screen narrower than the breakpoint collapses the split view and hides the
/// sidebar; open it as the overlay the toggle would show.
fn show_sidebar(root: &gtk4::Widget) {
    assert!(
        wait_until(|| root.width() > 0 && root.height() > 0),
        "window is allocated before the sidebar is shown"
    );
    let split = find_widget(root, &|widget| {
        widget.type_().name() == "AdwOverlaySplitView"
    })
    .expect("the sidebar is in an overlay split view");
    if split.property::<bool>("collapsed") {
        split.set_property("show-sidebar", true);
    }
}

fn open_with_changes(
    app_id: &str,
    locale: &'static str,
    changes: Rc<RefCell<Vec<PreferencesChange>>>,
) -> (gtk4::Application, gtk4::ApplicationWindow) {
    open_with_settings(app_id, locale, Settings::default(), changes)
}

/// The model the window opens on: Pro offered and licensed, so no section is withheld by access.
fn licensed_model(settings: Settings, locale: &str) -> PreferencesModel {
    let mut model = PreferencesModel::from_config(settings, &Localizer::with_locale(locale));
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    model
}

/// [`open_with_changes`] over the configuration `settings`.
fn open_with_settings(
    app_id: &str,
    locale: &'static str,
    settings: Settings,
    changes: Rc<RefCell<Vec<PreferencesChange>>>,
) -> (gtk4::Application, gtk4::ApplicationWindow) {
    gtk4::init().expect("GTK display is available");
    let app = support::application(format!("app.tesseratiling.AdwKeyboard.{app_id}"));
    let model = licensed_model(settings, locale);
    let snapshot = model.clone();
    let recorded = Rc::clone(&changes);
    configure_application_with_look(
        &app,
        adwaita_look(),
        model,
        PreferencesServices::new(
            Rc::new(move || snapshot.clone()),
            Rc::new(move |change| {
                recorded.borrow_mut().push(change);
                Ok(())
            }),
        ),
    );
    app.activate_action("preferences", None);
    assert!(wait_until(|| app.windows().len() == 1));
    let window = app.windows()[0]
        .clone()
        .downcast::<gtk4::ApplicationWindow>()
        .unwrap();
    window.present();
    (app, window)
}

fn trigger_escape(window: &gtk4::ApplicationWindow) -> bool {
    let controllers = window.observe_controllers();
    let mut claimed = false;
    for index in 0..controllers.n_items() {
        let Some(controller) = controllers
            .item(index)
            .and_then(|object| object.downcast::<gtk4::EventControllerKey>().ok())
        else {
            continue;
        };
        let keyval = gtk4::gdk::Key::Escape;
        let keycode = 0u32;
        let state = gtk4::gdk::ModifierType::empty();
        let handled = controller.emit_by_name::<bool>("key-pressed", &[&keyval, &keycode, &state]);
        if handled {
            claimed = true;
        }
    }
    claimed
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn keyboard_traversal_across_all_sections_in_en_and_pt_br() {
    if !test_env::require_profile(
        "keyboard_traversal_across_all_sections_in_en_and_pt_br",
        DISPLAY_PROFILES,
    ) {
        return;
    }
    if !support::libadwaita_or_unrun("keyboard_traversal_across_all_sections_in_en_and_pt_br") {
        return;
    }
    crate::support::synced(|| {
        for locale in ["en", "pt-BR"] {
            let changes = Rc::new(RefCell::new(Vec::new()));
            let (app, window) = open_with_changes(
                &format!("nav-traversal-{}", locale.replace('-', "_")),
                locale,
                changes,
            );
            let root = window.clone().upcast::<gtk4::Widget>();
            let stack = find_stack(&root).expect("preferences stack exists");
            let rows = support::sidebar_rows(&support::sidebar(&root));
            let model = licensed_model(Settings::default(), locale);
            let offered: Vec<_> = SectionId::all()
                .iter()
                .copied()
                .filter(|section| section.offered(&model))
                .collect();
            assert_eq!(
                rows.len(),
                offered.len(),
                "{locale}: sidebar row count matches the offered sections"
            );

            show_sidebar(&root);
            for (index, section) in offered.iter().enumerate() {
                let button = &rows[index];
                assert!(
                    wait_until(|| button.is_mapped()),
                    "{locale}: row for {} is on screen",
                    section.id()
                );
                button.grab_focus();
                assert!(
                    wait_until(|| button.has_focus()
                        || gtk4::prelude::RootExt::focus(&window).as_ref()
                            == Some(button.upcast_ref::<gtk4::Widget>())),
                    "{locale}: row for {} takes focus",
                    section.id()
                );

                // Activate the row with its `activate` signal (what Enter and Space emit)
                button.emit_activate();
                let list = find_widget(&root, &|w| {
                    w.is::<gtk4::ListBox>() && w.has_css_class("navigation-sidebar")
                })
                .and_downcast::<gtk4::ListBox>()
                .expect("section list");
                for position in 0..rows.len() {
                    let row = list.row_at_index(position as i32).expect("section");
                    assert_eq!(row.is_selected(), position == index);
                    assert!(gtk4::test_accessible_has_state(
                        &row,
                        gtk4::AccessibleState::Selected
                    ));
                }
                assert!(
                    wait_until(|| stack.visible_child_name().as_deref() == Some(section.id())),
                    "{locale}: keyboard activating {} button updates visible page to {}",
                    section.id(),
                    section.id()
                );
            }

            window.destroy();
            for win in app.windows() {
                win.destroy();
            }
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_with_search_query_clears_query_and_empty_closes_window() {
    if !test_env::require_profile(
        "escape_with_search_query_clears_query_and_empty_closes_window",
        DISPLAY_PROFILES,
    ) {
        return;
    }
    if !support::libadwaita_or_unrun(
        "escape_with_search_query_clears_query_and_empty_closes_window",
    ) {
        return;
    }
    crate::support::synced(|| {
        for locale in ["en", "pt-BR"] {
            let changes = Rc::new(RefCell::new(Vec::new()));
            let (app, window) = open_with_changes(
                &format!("escape-search-{}", locale.replace('-', "_")),
                locale,
                changes,
            );
            let root = window.clone().upcast::<gtk4::Widget>();
            let localizer = Localizer::with_locale(locale);
            let placeholder = localizer.text("ui-nav-search-placeholder");
            let search = find_widget(&root, &|widget| {
                widget
                    .downcast_ref::<gtk4::SearchEntry>()
                    .is_some_and(|entry| {
                        entry.widget_name() == "navigation-search"
                            && entry.placeholder_text().as_deref() == Some(placeholder.as_str())
                    })
            })
            .expect("navigation search entry found")
            .downcast::<gtk4::SearchEntry>()
            .unwrap();

            assert!(window.is_visible(), "{locale}: window starts visible");

            // Populate the search entry.
            search.set_text("window");
            assert_eq!(
                search.text().as_str(),
                "window",
                "{locale}: search has text"
            );

            // Escape clears a nonempty query without closing the window.
            // GtkSearchEntry turns Escape into `stop-search` and does nothing else with it:
            // only the handler the navigation connects can clear the query.
            search.emit_stop_search();
            assert!(
                search.text().is_empty(),
                "{locale}: Escape clears search query"
            );
            assert!(
                window.is_visible(),
                "{locale}: window remains open after clearing search"
            );

            // Escape with an empty query closes the preferences window.
            let claimed = trigger_escape(&window);
            assert!(claimed, "{locale}: window key controller claims Escape");
            assert!(
                !window.is_visible(),
                "{locale}: Escape with empty query hides preferences window"
            );

            window.destroy();
            for win in app.windows() {
                win.destroy();
            }
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn row_activation_dispatches_preferences_change() {
    if !test_env::require_profile(
        "row_activation_dispatches_preferences_change",
        DISPLAY_PROFILES,
    ) {
        return;
    }
    if !support::libadwaita_or_unrun("row_activation_dispatches_preferences_change") {
        return;
    }
    crate::support::synced(|| {
        let changes = Rc::new(RefCell::new(Vec::new()));
        // The smart margins row waits for the margins switch: the core leaves a disabled row
        // alone, so the page opens with the margins on.
        let settings = Settings {
            window_margins: true,
            ..Settings::default()
        };
        let (app, window) =
            open_with_settings("row-activation", "en", settings, Rc::clone(&changes));
        let root = window.clone().upcast::<gtk4::Widget>();
        let stack = find_stack(&root).expect("stack exists");
        stack.set_visible_child_name("spacing");
        assert!(wait_until(
            || stack.visible_child_name().as_deref() == Some("spacing")
        ));

        // 1. Activate AdwSwitchRow: spacing.smart-margins
        let switch_row = find_widget(&root, &|w| w.widget_name() == "spacing.smart-margins")
            .expect("spacing.smart-margins switch row exists");
        assert_eq!(
            switch_row.type_().name(),
            "AdwSwitchRow",
            "control is an AdwSwitchRow"
        );

        // Activating switch row toggles active state and dispatches change
        switch_row.set_property("active", true);
        assert!(
            wait_until(|| {
                changes
                    .borrow()
                    .contains(&PreferencesChange::SetSmartWindowMargins(true))
            }),
            "activating AdwSwitchRow dispatches PreferencesChange::SetSmartWindowMargins"
        );

        // 2. Activate AdwActionRow: switch to Layouts section and activate custom layouts folder row
        stack.set_visible_child_name("layouts");
        assert!(wait_until(
            || stack.visible_child_name().as_deref() == Some("layouts")
        ));
        // The folder row sits in a closed fold, which has no peer for its body until a reader
        // opens it.
        support::open_folds(&root);

        let action_row = find_widget(&root, &|w| {
            w.widget_name() == "layouts.custom-layouts-folder"
        })
        .or_else(|| {
            // button inside action row has anchor "layouts.custom-layouts-folder"
            let button = find_widget(&root, &|w| {
                w.widget_name() == "layouts.custom-layouts-folder"
            })?;
            button.parent()
        })
        .expect("layouts.custom-layouts-folder action row exists");

        // Action row has an activatable-widget button
        let button = find_widget(&action_row, &|w| w.is::<gtk4::Button>())
            .expect("action row has an activatable button")
            .downcast::<gtk4::Button>()
            .unwrap();

        button.emit_clicked();
        assert!(
            wait_until(|| {
                changes
                    .borrow()
                    .contains(&PreferencesChange::OpenCustomLayoutsFolder)
            }),
            "activating AdwActionRow dispatches PreferencesChange::OpenCustomLayoutsFolder"
        );

        window.destroy();
        for win in app.windows() {
            win.destroy();
        }
    });
}
