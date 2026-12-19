// SPDX-License-Identifier: GPL-3.0-or-later
//! Choosing a search result puts the keyboard focus on the control it names, for every entry of
//! the index and not only the first hit of a few queries (WCAG 2.4.3). An anchor that cannot take
//! the focus (a plain label) left the focus on the result button in the sidebar, so the reader
//! was not taken to what they searched for.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test a11y_search_focus_anchors`.

use crate::support;

use std::rc::Rc;

use crate::support::{
    en_localizer, find_named, find_stack_with, looks, search_results_list, settle,
};
use gtk4::prelude::*;
use tessera_ui::PreferencesModel;
use tessera_ui::preferences::navigation::build_search_index;
use tessera_ui_gtk_toolkit::present_preferences;

/// The buttons of the open results, in list order.
fn result_buttons(list: &gtk4::ListBox) -> Vec<gtk4::Button> {
    let mut buttons = Vec::new();
    let mut row = list.first_child();
    while let Some(widget) = row {
        support::walk(&widget, &mut |inner| {
            if let Some(button) = inner.downcast_ref::<gtk4::Button>() {
                buttons.push(button.clone());
            }
        });
        row = widget.next_sibling();
    }
    buttons
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn choosing_any_search_result_moves_the_focus_to_its_anchor() {
    if !crate::support::test_env::require_profile(
        "choosing_any_search_result_moves_the_focus_to_its_anchor",
        crate::support::test_env::WM_PROFILES,
    ) {
        return;
    }
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = support::application("app.tesseratiling.test.a11y_search_focus_anchors");
        let localizer = en_localizer();
        // The index the window offers: the switch to the monitor a window was moved to is on
        // the page only while the page moves windows to monitors.
        let model =
            PreferencesModel::from_config(tessera_settings::Settings::default(), &localizer);
        let index = build_search_index(&localizer).offered(&model);
        for (name, look) in looks() {
            let window = present_preferences(&app, look.as_ref(), &model, Rc::new(|_| {}));
            window.present();
            settle();
            let root: gtk4::Widget = window.clone().upcast();
            let placeholder = localizer.text("ui-nav-search-placeholder");
            let search: gtk4::SearchEntry = support::widgets_under(&root)
                .into_iter()
                .filter_map(|widget| widget.downcast::<gtk4::SearchEntry>().ok())
                .find(|entry| {
                    entry.widget_name() == "navigation-search"
                        && entry.placeholder_text().as_deref() == Some(placeholder.as_str())
                })
                .expect("the window has the navigation search entry");
            let results = search_results_list(&root).expect("the window has the results list");

            let mut unfocused = Vec::new();
            for entry in index.entries() {
                gtk4::prelude::GtkWindowExt::set_focus(&window, None::<&gtk4::Widget>);
                // The index shows at most `SEARCH_RESULT_LIMIT` hits in index order, so a short
                // label ("Top") is cut off by earlier sections: the section name, which every
                // entry also answers to, keeps the query on its own entry.
                let query = format!("{} {}", entry.label, entry.section.title(&localizer));
                search.set_text(&query);
                search.emit_by_name::<()>("search-changed", &[]);
                settle();

                let hits = index.search(&query);
                let position = hits
                    .iter()
                    .position(|hit| hit.entry.key == entry.key)
                    .unwrap_or_else(|| panic!("[{name}] {:?} finds its own entry", entry.label));
                let buttons = result_buttons(&results);
                assert_eq!(
                    buttons.len(),
                    hits.len(),
                    "[{name}] one button per hit for {:?}; results visible={} search text={:?}",
                    entry.label,
                    results.is_visible(),
                    search.text()
                );
                buttons[position].emit_clicked();
                settle();

                let anchor = find_named(&root, &entry.anchor).unwrap_or_else(|| {
                    panic!(
                        "[{name}] the anchor {:?} exists in the window",
                        entry.anchor
                    )
                });
                let focus = gtk4::prelude::RootExt::focus(&window);
                // The focus lands on the anchor or inside it. Only an anchor where nothing can
                // hold the focus (a disabled control, a label that only introduces controls, the
                // where-to-use table while it has no row) may hand it to the control before it on
                // the page, never back to the sidebar (`focus_anchor`, e5673acc).
                let page = find_stack_with(&root, entry.section.id())
                    .and_then(|stack| stack.visible_child())
                    .expect("the result opened its section");
                let in_anchor = focus
                    .as_ref()
                    .is_some_and(|focus| *focus == anchor || focus.is_ancestor(&anchor));
                let on_page = focus.as_ref().is_some_and(|focus| focus.is_ancestor(&page));
                // Probed once the focus was read: an anchor that takes it now should have had it.
                let lands = in_anchor
                    || (on_page
                        && !(anchor.grab_focus()
                            || anchor.child_focus(gtk4::DirectionType::TabForward)));
                if !lands {
                    unfocused.push(format!(
                        "{} ({}): focus on {:?}",
                        entry.key,
                        entry.anchor,
                        focus.map(|focus| focus.type_().name())
                    ));
                }
            }
            assert!(
                unfocused.is_empty(),
                "[{name}] results whose anchor did not get the focus: {unfocused:#?}"
            );
            window.destroy();
        }
    });
}
