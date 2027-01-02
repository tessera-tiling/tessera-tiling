// SPDX-License-Identifier: GPL-3.0-or-later
//! Search filtering in the GTK preferences window, in English and Brazilian Portuguese: the
//! search narrows to localized hits and jumps to the hit's section, and clearing it restores the
//! section view. The shortcut edits moved to `preferences_shortcuts`, with the Shortcuts page
//! realized from the core's tree.
//!
//! The widget tests need a display, never the user's session:
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test preferences_search search_and_shortcuts:: -- --test-threads=1`.

use crate::support;

use crate::support::{find_typed, nav_buttons, sidebar, wait_until};

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::preferences::navigation::{SectionId, build_search_index};
use tessera_ui::{PreferencesChange, PreferencesModel};
use tessera_ui_gtk_toolkit::preferences::PlainLook;

/// Opens the preferences window through `app.preferences` in `locale`;
/// `on_change` answers every control change.
fn open_preferences(
    locale: &str,
    on_change: impl Fn(PreferencesChange) -> Result<(), tessera_ui::ChangeFailure> + 'static,
) -> (gtk4::Application, gtk4::ApplicationWindow) {
    gtk4::init().expect("GTK display is available");

    let app = support::application(format!(
        "app.tesseratiling.test.search_shortcuts.{}",
        locale.replace('-', "")
    ));

    let model = PreferencesModel::from_config(Settings::default(), &Localizer::with_locale(locale));
    let snapshot_locale = locale.to_owned();
    crate::support::configure_with_snapshot(
        &app,
        Rc::new(PlainLook),
        model,
        move || {
            PreferencesModel::from_config(
                Settings::default(),
                &Localizer::with_locale(&snapshot_locale),
            )
        },
        on_change,
    );

    app.activate_action("preferences", None);
    support::settle_layout();
    let window = app
        .windows()
        .into_iter()
        .find_map(|window| window.downcast::<gtk4::ApplicationWindow>().ok())
        .expect("the preferences window is open");

    (app, window)
}

/// The list the search fills with its results.
fn results_list(root: &gtk4::Widget) -> gtk4::ListBox {
    support::search_results_list(root).expect("the window has a search results list")
}

fn button_text(button: &gtk4::Button) -> String {
    find_typed::<gtk4::Label>(button.upcast_ref())
        .expect("a navigation button carries a label")
        .text()
        .to_string()
}

/// The titles of the section rows currently in the list, in order: a section row
/// is itself the focus stop and is activatable, a result row is neither.
fn section_titles(list: &gtk4::ListBox) -> Vec<String> {
    let mut titles = Vec::new();
    let mut child = list.first_child();
    while let Some(widget) = child {
        if let Some(row) = widget
            .downcast_ref::<gtk4::ListBoxRow>()
            .filter(|row| row.is_activatable())
        {
            titles.push(
                find_typed::<gtk4::Label>(row.upcast_ref())
                    .expect("a section row carries a label")
                    .text()
                    .to_string(),
            );
        }
        child = widget.next_sibling();
    }
    titles
}

fn stack_of(root: &gtk4::Widget) -> gtk4::Stack {
    find_typed(root).expect("the window has a section stack")
}

fn search_of(root: &gtk4::Widget) -> gtk4::SearchEntry {
    find_typed(root).expect("the window has a search entry")
}

/// A control term and a section term per locale, each with the section that
/// owns the hit.
const SEARCHES: [(&str, &str, SectionId); 4] = [
    ("en", "shortcuts", SectionId::Shortcuts),
    ("en", "spacing", SectionId::Spacing),
    ("pt-BR", "atalhos", SectionId::Shortcuts),
    ("pt-BR", "espaçamento", SectionId::Spacing),
];

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn real_search_shortcut_and_return_open_the_first_result() {
    gtk4::test_synced(|| {
        let (_app, window) = open_preferences("en", |_| Ok(()));
        let root = window.child().expect("the window has a root");
        let stack = stack_of(&root);
        stack.set_visible_child_name(SectionId::Mouse.id());
        let search = search_of(&root);
        let keyboard = support::KeyboardInput::new(&window);
        keyboard.press_held(&["ctrl"], "k");
        assert!(
            wait_until(|| {
                gtk4::prelude::RootExt::focus(&window).is_some_and(|focus| {
                    focus == *search.upcast_ref::<gtk4::Widget>() || focus.is_ancestor(&search)
                })
            }),
            "Ctrl+K focuses the search field"
        );
        for key in ["s", "p", "a", "c", "i", "n", "g"] {
            keyboard.press(key);
        }
        assert!(wait_until(|| search.text() == "spacing"));
        let results = results_list(&root);
        assert!(wait_until(|| !nav_buttons(&results).is_empty()));
        let model =
            PreferencesModel::from_config(Settings::default(), &Localizer::with_locale("en"));
        let expected = build_search_index(&Localizer::with_locale("en"))
            .offered(&model)
            .search("spacing")[0]
            .entry
            .section;
        assert_ne!(expected, SectionId::Mouse);
        keyboard.press("Return");
        assert!(
            wait_until(|| stack.visible_child_name().as_deref() == Some(expected.id())),
            "Return opens the first result"
        );
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_search_key_does_nothing_over_the_restore_question() {
    gtk4::test_synced(|| {
        use gtk4::prelude::RootExt;

        let (app, window) = open_preferences("en", |_| Ok(()));
        let root = window.child().expect("the window has a root");
        let search = search_of(&root);
        app.activate_action(tessera_ui::RESET_LAYOUTS_ACTION, None);
        let question = || {
            gtk4::Window::list_toplevels()
                .into_iter()
                .filter_map(|widget| widget.downcast::<gtk4::Window>().ok())
                .find(|dialog| {
                    dialog.is_visible()
                        && dialog.transient_for().as_ref() == Some(window.upcast_ref())
                })
        };
        assert!(
            wait_until(|| question().is_some()),
            "the restore question opens"
        );
        let question = question().expect("the restore question");
        let keyboard = support::KeyboardInput::new(&question);
        let focus = RootExt::focus(&question).expect("the question has keyboard focus");
        keyboard.press_held(&["ctrl"], "k");

        assert!(question.is_visible() && question.is_active());
        assert_eq!(RootExt::focus(&question), Some(focus));
        assert!(!support::focus_is_inside(&window, &search));
        window.destroy();
    });
}

/// Typing a localized term narrows the list to hits labelled in that
/// language, and choosing the first hit opens the section that owns it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn search_filters_localized_terms_and_jumps_to_the_hit_section() {
    gtk4::test_synced(|| {
        for (locale, query, expected) in SEARCHES {
            let (_app, window) = open_preferences(locale, |_| Ok(()));
            let root = window.child().expect("the window has a root");
            let stack = stack_of(&root);
            let search = search_of(&root);
            let list = results_list(&root);

            // Start away from the target so the jump is observable.
            let start = SectionId::Mouse;
            assert_ne!(start, expected);
            stack.set_visible_child_name(start.id());
            support::settle_layout();

            search.set_text(query);
            assert!(
                wait_until(|| !nav_buttons(&list).is_empty()),
                "the search results populate after debouncing for '{query}' in {locale}"
            );
            // The window searches the index of the controls the model offers: the index lists a
            // row only where the page shows it (the sides of the padding only while the sides
            // are adjusted), so the list holds one button per offered hit.
            let model =
                PreferencesModel::from_config(Settings::default(), &Localizer::with_locale(locale));
            let hits = build_search_index(&Localizer::with_locale(locale))
                .offered(&model)
                .search(query);
            let hit = hits
                .first()
                .unwrap_or_else(|| panic!("'{query}' matches in {locale}"));
            assert_eq!(hit.entry.section, expected, "'{query}' in {locale}");

            let results = nav_buttons(&list);
            assert_eq!(
                results.len(),
                hits.len(),
                "the list shows one button per hit for '{query}' in {locale}"
            );
            assert_eq!(
                button_text(&results[0]),
                hit.entry.label,
                "the first result carries the {locale} label"
            );

            results[0].emit_clicked();
            assert!(
                wait_until(|| stack.visible_child_name().as_deref() == Some(expected.id())),
                "choosing the result for '{query}' in {locale} opens its section"
            );
            assert_eq!(
                stack.visible_child_name().as_deref(),
                Some(expected.id()),
                "choosing the result for '{query}' in {locale} opens its section"
            );
            assert!(window.is_visible(), "the search keeps the window open");
            window.destroy();
        }
    });
}

/// Emptying a non-empty query brings the section list back, keeps the
/// section that was open, and leaves the window open.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn clearing_the_query_restores_the_section_view_with_the_window_open() {
    gtk4::test_synced(|| {
        for (locale, query) in [("en", "mouse"), ("pt-BR", "mouse")] {
            let localizer = Localizer::with_locale(locale);
            let (_app, window) = open_preferences(locale, |_| Ok(()));
            let root = window.child().expect("the window has a root");
            let stack = stack_of(&root);
            let search = search_of(&root);
            let sections = sidebar(&root);
            let results = results_list(&root);

            stack.set_visible_child_name(SectionId::Shortcuts.id());
            search.set_text(query);
            assert!(!search.text().is_empty());
            // As many hits as sections is possible, so compare what the list shows: the sections
            // the model offers.
            let preferences = PreferencesModel::from_config(Settings::default(), &localizer);
            let titles: Vec<String> = SectionId::all()
                .iter()
                .filter(|section| section.offered(&preferences))
                .map(|section| section.title(&localizer))
                .collect();
            assert!(
                wait_until(|| !nav_buttons(&results).is_empty()),
                "'{query}' fills the {locale} results"
            );
            assert_eq!(
                section_titles(&sections),
                titles,
                "the sections stay listed while searching in {locale}"
            );

            search.set_text("");
            support::settle_layout();

            assert!(
                nav_buttons(&results).is_empty() && !results.is_visible(),
                "clearing hides the results in {locale}"
            );
            assert_eq!(section_titles(&sections), titles, "{locale}");
            assert_eq!(
                stack.visible_child_name().as_deref(),
                Some(SectionId::Shortcuts.id()),
                "clearing the query keeps the open section in {locale}"
            );
            assert!(window.is_visible(), "clearing keeps the window open");
            window.destroy();
        }
    });
}
