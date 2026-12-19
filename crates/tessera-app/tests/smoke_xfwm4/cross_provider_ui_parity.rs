// SPDX-License-Identifier: GPL-3.0-or-later
//! Cross-provider equivalence of the preferences window.
//!
//! The same neutral `PreferencesModel`, driven through the same sequence of
//! section selections, control edits (one of them refused), search queries and
//! language switches (`en` <-> `pt-BR`), must leave the GTK provider
//! (`PlainLook`) and the libadwaita provider (`AdwLook`) in the same model
//! state, with the same emitted `PreferencesChange` sequence and the same
//! observable navigation. The toolkit needs a display, so the test is
//! `#[ignore]`d and runs under the `x11-bare` profile of the live-session harness.

#[allow(unused_imports)]
use crate::common;

use crate::gtk_loop;

use gtk_loop::{
    find_widget, search_results_list, section_stack, settle, settle_until, sidebar_rows,
    texts_under,
};
use std::cell::RefCell;
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_config::AppConfig;
use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::preferences::navigation::{SectionId, build_search_index};
use tessera_ui::{PreferencesChange, PreferencesModel};
use tessera_ui_gtk_toolkit::configure_application_with_look;
use tessera_ui_gtk_toolkit::preferences::PreferencesServices;
use tessera_ui_gtk_toolkit::preferences::{GtkLook, PlainLook};

const REFUSAL: &str = "refused by the equivalence script";

/// What the application would have stored after the confirmed edits.
#[derive(Default)]
struct Stored {
    language: Option<&'static str>,
    window_margins: bool,
    smart_margins: bool,
    focus_follows_mouse: bool,
}

/// The model the application hands the window: the default configuration in the
/// stored language, with the stored edits applied.
fn snapshot_of(stored: &Stored) -> PreferencesModel {
    let locale = stored.language.unwrap_or("en");
    let mut model =
        PreferencesModel::from_config(&AppConfig::default(), &Localizer::with_locale(locale));
    model.general.language = stored.language;
    model.general.window_margins = stored.window_margins;
    model.general.smart_window_margins = stored.smart_margins;
    model.mouse.focus_follows_mouse = stored.focus_follows_mouse;
    model
}

/// Everything the script observes from one provider.
#[derive(Debug, PartialEq)]
struct Outcome {
    changes: Vec<PreferencesChange>,
    trace: Vec<String>,
    model: PreferencesModel,
}

/// The control called `name`, once the page rebuilt by the last edit or language switch shows it.
fn named(root: &gtk4::Widget, name: &str) -> gtk4::Widget {
    let find = || find_widget(root, &|widget| widget.widget_name() == name);
    settle_until(&format!("the window to show the control {name}"), || {
        find().is_some()
    });
    find().unwrap_or_else(|| panic!("the window has the control {name}"))
}

fn sidebar(root: &gtk4::Widget) -> gtk4::ListBox {
    find_widget(root, &|widget| widget.has_css_class("navigation-sidebar"))
        .expect("the window has its navigation sidebar")
        .downcast()
        .expect("the navigation sidebar is a ListBox")
}

/// The button of the first search result.
fn first_result_button(root: &gtk4::Widget) -> gtk4::Button {
    let results = search_results_list(root).expect("the window has its search results");
    find_widget(&results.upcast::<gtk4::Widget>(), &|w| {
        w.is::<gtk4::Button>()
    })
    .expect("the search shows a result button")
    .downcast()
    .expect("the widget is a Button")
}

/// The navigation field, picked by its placeholder: the popovers of the choice
/// rows carry their own search entries.
fn search_entry(root: &gtk4::Widget, localizer: &Localizer) -> gtk4::SearchEntry {
    let placeholder = localizer.text("ui-nav-search-placeholder");
    find_widget(root, &|widget| {
        widget
            .downcast_ref::<gtk4::SearchEntry>()
            .is_some_and(|entry| {
                entry.widget_name() == "navigation-search"
                    && entry.placeholder_text().as_deref() == Some(placeholder.as_str())
            })
    })
    .expect("the window has the navigation search entry")
    .downcast()
    .expect("the navigation field is a SearchEntry")
}

fn application(style: &str) -> gtk4::Application {
    gtk4::init().expect("GTK display is available");
    let app = gtk4::Application::builder()
        .application_id(format!(
            "app.tesseratiling.test.CrossProviderParity.{style}"
        ))
        .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
        .build();
    app.register(None::<&gtk4::gio::Cancellable>)
        .expect("the test application registers");
    app
}

/// Runs the whole script against the preferences window drawn by `look`.
///
/// Returns the outcome and the type name of the window, which proves the two
/// runs were drawn by different toolkits.
fn drive(style: &str, look: Rc<dyn GtkLook>) -> (Outcome, String) {
    let app = application(style);
    let stored = Rc::new(RefCell::new(Stored::default()));
    let changes = Rc::new(RefCell::new(Vec::new()));

    let snapshot: Rc<dyn Fn() -> PreferencesModel> = {
        let stored = Rc::clone(&stored);
        Rc::new(move || snapshot_of(&stored.borrow()))
    };
    let on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), tessera_ui::ChangeFailure>> = {
        let stored = Rc::clone(&stored);
        let changes = Rc::clone(&changes);
        Rc::new(move |change| {
            changes.borrow_mut().push(change.clone());
            match change {
                PreferencesChange::SetWindowMargins(on) => {
                    stored.borrow_mut().window_margins = on;
                }
                PreferencesChange::SetSmartWindowMargins(on) => {
                    stored.borrow_mut().smart_margins = on;
                }
                PreferencesChange::SetFocusFollowsMouse(on) => {
                    stored.borrow_mut().focus_follows_mouse = on;
                }
                PreferencesChange::SetMouseSwapsWindows(_) => {
                    return Err(tessera_ui::ChangeFailure::Rejected(REFUSAL.to_owned()));
                }
                PreferencesChange::SetLanguage(choice) => {
                    // The borrow ends before the switch: its listeners read the snapshot.
                    stored.borrow_mut().language = choice;
                }
                _ => {}
            }
            Ok(())
        })
    };
    configure_application_with_look(
        &app,
        look,
        snapshot(),
        PreferencesServices::new(Rc::clone(&snapshot), on_change),
    );

    let mut trace = Vec::new();
    let observe = |trace: &mut Vec<String>, tag: &str, window: &gtk4::Window| {
        let root = window.clone().upcast::<gtk4::Widget>();
        let mut sidebar_texts = Vec::new();
        texts_under(&sidebar(&root).upcast::<gtk4::Widget>(), &mut sidebar_texts);
        trace.push(format!(
            "{tag}: title={:?} section={:?} sidebar={sidebar_texts:?}",
            window.title().map(|title| title.to_string()),
            section_stack(&root).visible_child_name(),
        ));
    };
    let wait_for_changes = |count: usize| {
        settle_until("the edit to be reported", || {
            changes.borrow().len() >= count
        });
    };

    app.activate_action("preferences", None);
    settle_until("the preferences window", || app.windows().len() == 1);
    let mut window = app.windows()[0].clone();
    window.present();
    let window_type = window.type_().name().to_owned();
    observe(&mut trace, "opened", &window);

    // Section selection: every section of the model, through the sidebar.
    let root = window.clone().upcast::<gtk4::Widget>();
    let rows = sidebar_rows(&sidebar(&root));
    // The sidebar lists only the sections the model offers, in table order.
    let model = snapshot();
    let offered: Vec<_> = SectionId::all()
        .iter()
        .copied()
        .filter(|section| section.offered(&model))
        .collect();
    assert_eq!(
        rows.iter()
            .map(|row| row.widget_name().to_string())
            .collect::<Vec<_>>(),
        offered
            .iter()
            .map(|section| section.id().to_owned())
            .collect::<Vec<_>>()
    );
    let row_of = |id: &str| {
        rows.iter()
            .find(|row| row.widget_name() == id)
            .unwrap_or_else(|| panic!("the sidebar lists the {id} section"))
    };
    // A page is built when its section opens: its controls are reached only once it is shown.
    let open = |id: &str| {
        row_of(id).emit_activate();
        let stack = section_stack(&root);
        settle_until("the section to open", || {
            stack.visible_child_name().as_deref() == Some(id)
        });
    };
    for (row, section) in rows.iter().zip(offered) {
        row.emit_activate();
        let stack = section_stack(&root);
        settle_until("the section to open", || {
            stack.visible_child_name().as_deref() == Some(section.id())
        });
        observe(&mut trace, &format!("select {}", section.id()), &window);
    }

    // Control edits: two confirmed ones in Appearance (the smart margins wait for the
    // window margins, so the core drops an edit of them while those are off), a confirmed
    // and a refused one in Mouse.
    open("spacing");
    named(&root, "tiling.outer-margins").set_property("active", true);
    wait_for_changes(1);
    named(&root, "spacing.smart-margins").set_property("active", true);
    wait_for_changes(2);
    open("mouse");
    named(&root, "general.focus-follows-mouse").set_property("active", true);
    wait_for_changes(3);
    // The refused edit flips the switch from whatever the model holds.
    let swaps = named(&root, "mouse.swaps-windows");
    swaps.set_property("active", !swaps.property::<bool>("active"));
    wait_for_changes(4);
    settle();
    observe(&mut trace, "after edits", &window);

    // Search, in English: a hit opens its section, a miss says so, clearing restores.
    let english = Localizer::with_locale("en");
    let entry = search_entry(&root, &english);
    let query = english.text("ui-search-entry-window-margins");
    let hit = build_search_index(&english)
        .search(&query)
        .into_iter()
        .next()
        .expect("the localized label matches a control");
    entry.set_text(&query);
    settle_until("search results to render", || {
        let mut texts = Vec::new();
        let results = search_results_list(&root).expect("the window has its search results");
        texts_under(&results.upcast::<gtk4::Widget>(), &mut texts);
        texts.iter().any(|t| t == &hit.entry.label)
    });
    observe(&mut trace, "search hit", &window);
    let hit_button = first_result_button(&root);
    hit_button.emit_clicked();
    let stack = section_stack(&root);
    settle_until("the hit to open its section", || {
        stack.visible_child_name().as_deref() == Some(hit.entry.section.id())
    });
    observe(&mut trace, "hit opened", &window);
    entry.set_text("zzqxjv");
    settle();
    observe(&mut trace, "search miss", &window);
    entry.set_text("");
    settle();
    observe(&mut trace, "search cleared", &window);

    // Language switches: the window is rebuilt in the new language, and the
    // edits keep working in it.
    let position = shipped_locales()
        .iter()
        .position(|locale| *locale == "pt-BR")
        .expect("pt-BR is shipped")
        + 1;
    let switch = |window: &gtk4::Window, selected: u32| -> gtk4::Window {
        let root = window.clone().upcast::<gtk4::Widget>();
        named(&root, "application.language").set_property("selected", selected);
        settle_until("the window to be rebuilt", || {
            app.windows().len() == 1 && app.windows()[0] != *window
        });
        let rebuilt = app.windows()[0].clone();
        rebuilt.present();
        rebuilt
    };
    sidebar_rows(&sidebar(&root))[0].emit_activate();
    window = switch(&window, u32::try_from(position).expect("a small index"));
    wait_for_changes(5);
    observe(&mut trace, "pt-BR", &window);

    let root = window.clone().upcast::<gtk4::Widget>();
    let portuguese = Localizer::with_locale("pt-BR");
    let entry = search_entry(&root, &portuguese);
    entry.set_text(&portuguese.text("ui-search-entry-window-margins"));
    settle();
    observe(&mut trace, "pt-BR search hit", &window);
    entry.set_text("");
    settle();
    // The rebuilt window builds the Appearance page when its section opens.
    sidebar_rows(&sidebar(&root))
        .into_iter()
        .find(|row| row.widget_name() == "spacing")
        .expect("the rebuilt sidebar lists the spacing section")
        .emit_activate();
    named(&root, "spacing.smart-margins").set_property("active", false);
    wait_for_changes(6);

    // The language selector sits on the Application page, as before the first switch.
    sidebar_rows(&sidebar(&root))[0].emit_activate();
    let stack = section_stack(&root);
    settle_until("the Application section to open", || {
        stack.visible_child_name().as_deref() == Some("application")
    });
    window = switch(&window, 0);
    wait_for_changes(7);
    observe(&mut trace, "back to en", &window);

    for open in app.windows() {
        open.destroy();
    }
    let outcome = Outcome {
        changes: changes.borrow().clone(),
        trace,
        model: snapshot(),
    };
    (outcome, window_type)
}

#[test]
#[ignore = "needs x11-bare: GTK and libadwaita widgets need a display"]
fn gtk_and_adwaita_agree_on_state_changes_and_navigation() {
    gtk4::test_synced(|| {
        let adwaita = tessera_ui_linux_test_support::adwaita::widget_suite_look()
            .expect("libadwaita 1.5 or newer is installed: the equivalence needs both providers");
        adwaita.adw().init().expect("libadwaita initializes");

        let (gtk, gtk_window) = drive("gtk", Rc::new(PlainLook));
        let (adw, adw_window) = drive("adwaita", Rc::new(adwaita));

        // The two runs were drawn by different toolkits.
        assert_eq!(adw_window, "AdwApplicationWindow");
        assert_ne!(gtk_window, adw_window);

        // The script did what it claims, so equality is not vacuous.
        let expected = vec![
            PreferencesChange::SetWindowMargins(true),
            PreferencesChange::SetSmartWindowMargins(true),
            PreferencesChange::SetFocusFollowsMouse(true),
            // Swapping is on by default: the refused edit turns it off.
            PreferencesChange::SetMouseSwapsWindows(false),
            PreferencesChange::SetLanguage(Some("pt-BR")),
            PreferencesChange::SetSmartWindowMargins(false),
            PreferencesChange::SetLanguage(None),
        ];
        assert_eq!(gtk.changes, expected, "gtk emitted an unexpected sequence");
        assert_eq!(
            adw.changes, expected,
            "adwaita emitted an unexpected sequence"
        );
        assert!(!gtk.model.general.smart_window_margins);
        assert!(gtk.model.mouse.focus_follows_mouse);
        assert_eq!(gtk.model.general.language, None);

        for (i, (g, a)) in gtk.trace.iter().zip(adw.trace.iter()).enumerate() {
            assert_eq!(g, a, "step {i} diverges");
        }
        assert_eq!(gtk.trace.len(), adw.trace.len());
    });
}
