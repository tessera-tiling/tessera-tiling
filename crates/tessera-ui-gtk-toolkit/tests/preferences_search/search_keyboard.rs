// SPDX-License-Identifier: GPL-3.0-or-later
//! Isolated widget coverage for localized preference search and keyboard focus.
//!
//! Needs a display:
//! the `broadway` live session runs `cargo test -p tessera-ui-gtk --test preferences_search search_keyboard:: -- --nocapture`.

use crate::support;
use crate::test_env;

use crate::support::{find_named, find_typed, nav_buttons, sections_list, sidebar_rows};

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_core::layout::LayoutId;
use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::preferences::navigation::{SectionId, build_search_index};
use tessera_ui::{PreferencesChange, PreferencesModel};

use crate::support::wait_until;

/// How many section rows the navigation list shows: a section row is itself the
/// focus stop and is activatable, a result row wraps a button and is not.
fn nav_section_rows(list: &gtk4::ListBox) -> usize {
    sidebar_rows(list)
        .iter()
        .filter(|row| row.is_activatable())
        .count()
}

/// How many sections `model` offers: the sidebar lists only those.
fn offered_sections(model: &PreferencesModel) -> usize {
    SectionId::all()
        .iter()
        .copied()
        .filter(|section| section.offered(model))
        .count()
}

static TEST_COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Verifies localized search query resolution, navigation narrowing, keyboard focus handover,
/// and control activation for the given locale.
fn verify_localized_search_and_keyboard_focus(locale: &str, query: &str) {
    let localizer = Localizer::with_locale(locale);
    let config = tessera_settings::Settings::default();
    let mut model = PreferencesModel::from_config(config, &localizer);
    model.selected_layout = LayoutId::Tall;

    let test_id = TEST_COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let app = support::application(format!(
        "app.tesseratiling.Tessera.SearchKeyboardTest.{}_{test_id}",
        locale.replace('-', "")
    ));
    let window = tessera_ui_gtk_toolkit::present_preferences(
        &app,
        &tessera_ui_gtk_toolkit::preferences::PlainLook,
        &model,
        Rc::new(|_| {}),
    );
    window.present();
    support::settle_layout();

    let root = window.child().expect("preferences window has a root");
    let nav_list = sections_list(&root).expect("navigation sidebar list");
    let results_list = support::search_results_list(&root).expect("search results list");

    // 1. Initial State: every offered section is listed
    assert_eq!(
        nav_section_rows(&nav_list),
        offered_sections(&model),
        "initial navigation list displays all sections in locale '{locale}'"
    );

    // 2. Perform Localized Search
    let search: gtk4::SearchEntry = find_typed(&root).expect("preferences contain search entry");
    search.set_text(query);
    support::settle_layout();

    let results = nav_buttons(&results_list);
    assert!(
        !results.is_empty(),
        "search query '{query}' in locale '{locale}' must return at least one result"
    );

    let index = build_search_index(&localizer);
    let hits = index.search(query);
    assert!(
        !hits.is_empty(),
        "search index for locale '{locale}' returns matches for '{query}'"
    );
    let hit = &hits[0];

    // 3. Move keyboard focus to the first search result button. grab_focus() on an
    // unmapped widget is a silent no-op, so wait for the mapping before grabbing.
    let result_button = &results[0];
    let button_widget = result_button.upcast_ref::<gtk4::Widget>();
    assert!(
        wait_until(|| result_button.is_mapped()),
        "search result button in locale '{locale}' is mapped"
    );
    assert!(
        wait_until(|| {
            result_button.grab_focus();
            gtk4::prelude::RootExt::focus(&window).as_ref() == Some(button_widget)
        }),
        "search result button in locale '{locale}' is the active keyboard focus target in window"
    );

    // 4. Activate the focused search result via keyboard (Enter / Space activation path)
    assert!(
        result_button.activate(),
        "focused search result button activates via keyboard in locale '{locale}'"
    );
    support::settle_layout();

    // 5. Verify the stack navigated to the target section
    let stack: gtk4::Stack = find_typed(&root).expect("preferences contain section stack");
    assert_eq!(
        stack.visible_child_name().as_deref(),
        Some(hit.entry.section.id()),
        "activating result must switch stack to section '{}'",
        hit.entry.section.id()
    );

    // 6. Verify keyboard focus transferred to the corresponding control anchor
    let target = find_named(&root, &hit.entry.anchor)
        .unwrap_or_else(|| panic!("result anchor '{}' exists in window", hit.entry.anchor));
    let post_activation_focus = gtk4::prelude::RootExt::focus(&window);
    assert!(
        target.has_focus()
            || target.is_focus()
            || post_activation_focus.as_ref().is_some_and(|widget| {
                widget == &target || widget.is_ancestor(&target) || target.is_ancestor(widget)
            }),
        "activating search result transfers keyboard focus to control anchor '{}'",
        hit.entry.anchor
    );

    // 7. Clearing query hides the results and keeps the section navigation
    search.set_text("");
    support::settle_layout();
    assert!(
        nav_buttons(&results_list).is_empty() && !results_list.is_visible(),
        "clearing search empties and hides the results in locale '{locale}'"
    );
    assert_eq!(
        nav_section_rows(&nav_list),
        offered_sections(&model),
        "the section navigation rows are still listed in locale '{locale}'"
    );

    // 8. Non-matching query yields zero button results and displays empty state message
    search.set_text("zzzzz-sem-resultado-inexistente");
    support::settle_layout();
    assert!(
        nav_buttons(&results_list).is_empty(),
        "query with zero matches produces no buttons in list in locale '{locale}'"
    );
    let empty_label: Option<gtk4::Label> = find_typed(results_list.upcast_ref());
    assert!(
        empty_label.is_some(),
        "empty state message label is displayed when query has no matches in locale '{locale}'"
    );
}

/// The preferences window currently presented by `app`, if any.
fn preferences_window(app: &gtk4::Application) -> Option<gtk4::ApplicationWindow> {
    app.windows()
        .into_iter()
        .find_map(|window| window.downcast::<gtk4::ApplicationWindow>().ok())
}

/// Verifies that `app.set-language` asks the application's sink for the language: the sink
/// is told, the next snapshot is built in the new language, and an open preferences window is
/// rebuilt in it.
fn verify_runtime_language_switch() {
    let config = tessera_settings::Settings::default();
    let snapshot_config = config.clone();
    let model = PreferencesModel::from_config(config, &Localizer::with_locale("en"));

    let app = support::application("app.tesseratiling.Tessera.RuntimeLanguageTest");
    let sent = support::SentChanges::default();

    // The sink records the language the window asks for and the snapshot is rebuilt per
    // presentation in it, like the composition root does from its session localizer.
    let language = Rc::new(std::cell::Cell::new("en"));
    let record = sent.sink();
    crate::support::configure_with_snapshot(
        &app,
        std::rc::Rc::new(tessera_ui_gtk_toolkit::preferences::PlainLook),
        model,
        {
            let language = Rc::clone(&language);
            move || {
                PreferencesModel::from_config(
                    snapshot_config.clone(),
                    &Localizer::with_locale(language.get()),
                )
            }
        },
        {
            let language = Rc::clone(&language);
            move |change| {
                if let PreferencesChange::SetLanguage(Some(tag)) = change {
                    language.set(tag);
                }
                record(change)
            }
        },
    );

    let english = Localizer::with_locale("en");
    let portuguese = Localizer::with_locale("pt-BR");
    let english_title = english.text("ui-preferences-title");
    let portuguese_title = portuguese.text("ui-preferences-title");
    assert_ne!(english_title, portuguese_title);

    assert!(
        app.lookup_action(tessera_ui::SET_LANGUAGE_ACTION).is_some(),
        "the application exposes app.set-language"
    );

    app.activate_action("preferences", None);
    support::settle_layout();
    let window = preferences_window(&app).expect("preferences window is open");
    assert_eq!(
        window.title().as_deref(),
        Some(english_title.as_str()),
        "the window starts in English"
    );

    app.activate_action(tessera_ui::SET_LANGUAGE_ACTION, Some(&"pt-BR".to_variant()));
    support::settle_layout();

    assert_eq!(
        sent.all(),
        [PreferencesChange::SetLanguage(Some("pt-BR"))],
        "the sink is asked for the language"
    );
    let rebuilt = preferences_window(&app).expect("preferences window is rebuilt");
    assert_eq!(
        rebuilt.title().as_deref(),
        Some(portuguese_title.as_str()),
        "the open preferences window is recreated in the new language"
    );

    app.activate_action(tessera_ui::SET_LANGUAGE_ACTION, Some(&"en".to_variant()));
    support::settle_layout();
    assert_eq!(sent.all().len(), 2, "the second switch is reported too");
    let restored = preferences_window(&app).expect("preferences window is rebuilt again");
    assert_eq!(restored.title().as_deref(), Some(english_title.as_str()));

    // A choice on the page reaches the sink once more, as the tag the reader picked.
    for tag in ["pt-BR", "en"] {
        choose_language(&preferences_window(&app).expect("the window is open"), tag);
    }
    assert_eq!(
        sent.all()[2..],
        [
            PreferencesChange::SetLanguage(Some("pt-BR")),
            PreferencesChange::SetLanguage(Some("en"))
        ],
        "each choice on the page is sent once"
    );
}

/// Picks `tag` in the language selector of `window`, as the reader does with the pointer.
fn choose_language(window: &gtk4::ApplicationWindow, tag: &str) {
    // `auto` is the first choice, then every shipped locale.
    let position = shipped_locales()
        .iter()
        .position(|locale| *locale == tag)
        .expect("the locale is shipped")
        + 1;
    // The window draws only the section on screen: the reader goes to the language first.
    support::section_stack(window.upcast_ref())
        .set_visible_child_name(tessera_ui::SectionId::Application.id());
    support::settle_layout();
    find_named(window.upcast_ref(), "application.language")
        .expect("the language selector is in the window")
        .set_property("selected", u32::try_from(position).expect("a small list"));
    support::settle_layout();
}

/// Opens the preferences window in English on a fresh application id.
fn open_english_preferences() -> (gtk4::Application, gtk4::ApplicationWindow, gtk4::Widget) {
    let localizer = Localizer::with_locale("en");
    let model = PreferencesModel::from_config(tessera_settings::Settings::default(), &localizer);
    let test_id = TEST_COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let app = support::application(format!(
        "app.tesseratiling.Tessera.SearchNavTest.run{test_id}"
    ));
    let window = tessera_ui_gtk_toolkit::present_preferences(
        &app,
        &tessera_ui_gtk_toolkit::preferences::PlainLook,
        &model,
        Rc::new(|_| {}),
    );
    window.present();
    support::settle_layout();
    let root = window.child().expect("preferences window has a root");
    (app, window, root)
}

/// Typing in the search keeps every section row in the sidebar and fills a
/// second list, named `search-results`, with the hits.
fn the_sections_stay_visible_while_searching() {
    let (_app, window, root) = open_english_preferences();
    let sections = sections_list(&root).expect("navigation sidebar list");
    let results = support::search_results_list(&root).expect("a list named search-results");
    assert!(
        !results.is_visible(),
        "no query: the results list is hidden"
    );

    let search: gtk4::SearchEntry = find_typed(&root).expect("preferences contain search entry");
    search.set_text("spacing");
    assert!(
        wait_until(|| !nav_buttons(&results).is_empty()),
        "the query fills the results list"
    );

    assert!(results.is_visible(), "a query shows the results list");
    assert!(
        results
            .ancestor(gtk4::Popover::static_type())
            .is_some_and(|popover| popover.is_visible()),
        "the results float in a popover that opens with the query"
    );
    assert_ne!(
        results, sections,
        "the results are a second list, not the section list"
    );
    assert_eq!(
        nav_section_rows(&sections),
        offered_sections(&PreferencesModel::from_config(
            tessera_settings::Settings::default(),
            &Localizer::with_locale("en"),
        )),
        "every section row stays in the sidebar while a query is typed"
    );
    assert!(sections.is_visible(), "the section list stays visible");
    window.destroy();
}

/// Every result in the core's index fits before scrolling at the normal text size.
fn layout_search_allocates_all_indexed_rows() {
    let expected_rows = build_search_index(&Localizer::with_locale("en"))
        .search("layout")
        .len();
    assert!(expected_rows > 0, "layout search has results");
    let (_app, window, root) = open_english_preferences();
    let search: gtk4::SearchEntry = find_typed(&root).expect("navigation search");
    let results = support::search_results_list(&root).expect("search results");
    search.set_text("layout");
    assert!(wait_until(|| results
        .row_at_index(expected_rows as i32 - 1)
        .is_some()));
    assert!(results.row_at_index(expected_rows as i32).is_none());
    support::settle_layout();
    let scroller = results
        .ancestor(gtk4::ScrolledWindow::static_type())
        .and_downcast::<gtk4::ScrolledWindow>()
        .expect("native search scroller");
    for index in 0..expected_rows as i32 {
        let row = results.row_at_index(index).expect("search result");
        let bounds = row.compute_bounds(&scroller).expect("result bounds");
        assert!(
            bounds.y() >= 0.0 && bounds.y() + bounds.height() <= scroller.height() as f32 + 1.0,
            "result {index} clipped: {bounds:?}, viewport height {}",
            scroller.height()
        );
    }
    window.destroy();
}

/// Activating a result opens the section that owns the control and moves the
/// keyboard focus to the control, named by its anchor.
fn a_result_opens_its_group_and_focuses_the_control() {
    let (_app, window, root) = open_english_preferences();
    let results = support::search_results_list(&root).expect("a list named search-results");
    let stack: gtk4::Stack = find_typed(&root).expect("preferences contain section stack");
    let search: gtk4::SearchEntry = find_typed(&root).expect("preferences contain search entry");
    // Start away from the target section so the switch is observable.
    stack.set_visible_child_name(tessera_ui::preferences::navigation::SectionId::Mouse.id());
    support::settle_layout();

    search.set_text("top screen padding");
    assert!(
        wait_until(|| !nav_buttons(&results).is_empty()),
        "the query fills the results list"
    );
    let hit = build_search_index(&Localizer::with_locale("en"))
        .search("top screen padding")
        .swap_remove(0);
    assert_eq!(hit.entry.anchor, ControlId::TilingPadding.id());
    assert_ne!(
        stack.visible_child_name().as_deref(),
        Some(hit.entry.section.id())
    );

    nav_buttons(&results)[0].emit_clicked();
    support::settle_layout();
    assert_eq!(
        stack.visible_child_name().as_deref(),
        Some(hit.entry.section.id()),
        "the result opens the group that owns the control"
    );
    let focused = gtk4::prelude::RootExt::focus(&window).expect("a widget holds the focus");
    let target = find_named(&root, &hit.entry.anchor).expect("the padding control exists");
    assert!(
        focused == target || focused.is_ancestor(&target),
        "the focus lands on the control the result names"
    );
    window.destroy();
}

/// Activating a result inside About's closed fold opens it, realizes its controls and focuses
/// the target.
fn a_result_inside_a_closed_fold_opens_it_and_focuses_the_control() {
    let localizer = Localizer::with_locale("en");
    let index = build_search_index(&localizer);
    let anchor = "debug.show-info";
    let (_app, window, root) = open_english_preferences();
    let results = support::search_results_list(&root).expect("a list named search-results");
    let search: gtk4::SearchEntry = find_typed(&root).expect("preferences contain search entry");
    assert!(
        support::find_present(&root, anchor).is_none(),
        "{anchor}: the control lies in a closed fold, so it has no widget yet"
    );
    let label = index
        .entries()
        .iter()
        .find(|entry| entry.anchor == anchor)
        .unwrap_or_else(|| panic!("{anchor} is searchable"))
        .label
        .clone();
    let hits = index.search(&label);
    let position = hits
        .iter()
        .position(|hit| hit.entry.anchor == anchor)
        .expect("the label finds its own entry");
    search.set_text(&label);
    assert!(
        wait_until(|| nav_buttons(&results).len() == hits.len()),
        "{anchor}: the query fills the results list"
    );
    nav_buttons(&results)[position].emit_clicked();
    support::settle_layout();
    let target = support::find_present(&root, anchor)
        .unwrap_or_else(|| panic!("{anchor}: the control exists once the result is opened"));
    let focused = gtk4::prelude::RootExt::focus(&window).expect("a widget holds the focus");
    assert!(
        focused == target || focused.is_ancestor(&target) || target.is_ancestor(&focused),
        "{anchor}: the focus lands on the control the result names"
    );
    window.destroy();
}

/// A query without a hit says so and suggests trying another word.
fn no_result_suggests_another_word() {
    let (_app, window, root) = open_english_preferences();
    let results = support::search_results_list(&root).expect("a list named search-results");
    let search: gtk4::SearchEntry = find_typed(&root).expect("preferences contain search entry");
    let localizer = Localizer::with_locale("en");

    search.set_text("zzzz");
    let mut texts = Vec::new();
    assert!(
        wait_until(|| {
            texts.clear();
            support::texts_under(results.upcast_ref(), &mut texts);
            !texts.is_empty()
        }),
        "the empty state is drawn in the results list"
    );
    assert_eq!(
        texts,
        [format!(
            "{} {}",
            localizer.text("ui-nav-search-no-results"),
            localizer.text("ui-nav-search-no-results-hint")
        )],
        "the empty state is one paragraph"
    );
    window.destroy();
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn localized_search_and_keyboard_focus_work_in_english_and_brazilian_portuguese() {
    if !test_env::require_profile(
        "localized_search_and_keyboard_focus_work_in_english_and_brazilian_portuguese",
        &["broadway", "x11", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| {
        if !gtk4::is_initialized() {
            gtk4::init().expect("isolated Broadway display must initialize");
        }

        the_sections_stay_visible_while_searching();
        layout_search_allocates_all_indexed_rows();
        a_result_opens_its_group_and_focuses_the_control();
        a_result_inside_a_closed_fold_opens_it_and_focuses_the_control();
        no_result_suggests_another_word();

        // English search: query 'spacing' -> navigates to General and focuses window margins / padding
        verify_localized_search_and_keyboard_focus("en", "spacing");

        // Brazilian Portuguese search: query 'espaçamento' -> navigates to General and focuses margin / padding
        verify_localized_search_and_keyboard_focus("pt-BR", "espaçamento");

        // Additional Portuguese check for another section: query 'atalhos' -> navigates to Shortcuts
        verify_localized_search_and_keyboard_focus("pt-BR", "atalhos");

        // Runs last: switching the language at runtime outranks the environment for
        // the rest of the process.
        verify_runtime_language_switch();
    });
}
