// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;

use std::rc::Rc;
use std::time::Duration;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::PreferencesModel;
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::present_preferences;

use support::{find_typed, section_stack, settle, wait_until, wait_until_within};

/// Whether the results list shows search results: it is hidden and empty without a query.
fn shows_results(results: &gtk4::ListBox) -> bool {
    results.is_visible() && results.row_at_index(0).is_some()
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn destroying_the_window_releases_it_and_its_navigation() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = support::application("app.tesseratiling.test.preferences_navigation_release");
        let model =
            PreferencesModel::from_config(Settings::default(), &Localizer::with_locale("en"));
        let window = present_preferences(&app, &PlainLook, &model, Rc::new(|_| {}));
        window.present();
        settle();

        let root = window.clone().upcast::<gtk4::Widget>();
        let list = support::sections_list(&root).expect("the window has its navigation list");
        let results = support::search_results_list(&root).expect("the window has its results list");
        let search: gtk4::SearchEntry = find_typed(&root).expect("the window has its search entry");

        // The search draws result rows, then clears them again: each redraw
        // wires new buttons to the results list.
        search.set_text("a");
        assert!(
            wait_until(|| shows_results(&results)),
            "the search must draw result rows, or the redraw path is not exercised"
        );
        search.set_text("");
        assert!(
            wait_until(|| !shows_results(&results)),
            "ending the search must hide the results again"
        );
        assert!(
            list.row_at_index(0).is_some_and(|row| row.is_activatable()),
            "the sections stay in their list"
        );

        let weak_list = list.downgrade();
        let weak_results = results.downgrade();
        let weak_stack = section_stack(&root).downgrade();
        let weak_window = window.downgrade();
        drop((list, results, search, root));
        window.destroy();
        drop(window);

        assert!(
            wait_until_within(Duration::from_secs(2), || {
                weak_window.upgrade().is_none()
                    && weak_list.upgrade().is_none()
                    && weak_results.upgrade().is_none()
            }),
            "a destroyed preferences window must not stay alive or keep its navigation list \
             (window released: {}, list released: {})",
            weak_window.upgrade().is_none(),
            weak_list.upgrade().is_none()
        );
        assert!(
            weak_stack.upgrade().is_none(),
            "the navigation handlers must not keep the section stack alive"
        );
    });
}
