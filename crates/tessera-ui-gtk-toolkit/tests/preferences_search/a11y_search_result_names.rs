// SPDX-License-Identifier: GPL-3.0-or-later
//! What a screen reader says for each search result: the control's label is not enough, because
//! the catalog has the same label in different sections ("Language" in General and in About). The
//! section the result opens is its description (WCAG 2.4.6, 1.3.1, 4.1.2), so name plus
//! description is unique for the query "language" in every shipped locale.
//!
//! Needs the registry of the `all` live session; without it the test prints `UNRUN`.

use crate::support;

use std::rc::Rc;
use std::time::Duration;

use crate::support::atspi::{Node, RELATION_DESCRIBED_BY, registry_or_unrun, tree_when};
use crate::support::{settle_layout, wait_until};
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, build_search_index};
use tessera_ui_gtk_toolkit::preferences::NavigationShell;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn search_results_have_unique_names_plus_descriptions_in_every_locale() {
    if !registry_or_unrun("search_results_have_unique_names_plus_descriptions") {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = support::application("app.tesseratiling.test.a11y_search_result_names");
        for locale in tessera_i18n::shipped_locales() {
            let localizer = Localizer::with_locale(locale);
            let index = build_search_index(&localizer);
            // The word the locale gives the setting: General and About both carry it.
            let query = localizer.text("ui-label-language");
            let hits = index.search(&query);
            assert!(
                hits.len() >= 2,
                "[{locale}] the query {query:?} finds the General and the About entries"
            );
            let shell = NavigationShell::build(
                Rc::new(Localizer::with_locale(locale)),
                index,
                SectionId::all()[0],
                |_| {},
                |_| {},
            );
            let window = gtk4::ApplicationWindow::builder()
                .application(&app)
                .title(format!("a11y search result names - {locale}"))
                .child(&{
                    let column = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
                    column.append(&shell.search_bar);
                    column.append(&shell.root);
                    column
                })
                .build();
            window.present();
            assert!(wait_until(|| window.is_visible()));
            shell.search.set_text(&query);

            let expected: Vec<(String, String)> = hits
                .iter()
                .map(|hit| (hit.entry.label.clone(), hit.entry.section.title(&localizer)))
                .collect();
            let names: Vec<String> = expected.iter().map(|(label, _)| label.clone()).collect();
            let result_buttons = |tree: &Node| {
                tree.with_role("button")
                    .into_iter()
                    .filter(|button| names.contains(&button.name))
                    .map(|button| {
                        let described: Vec<String> = button
                            .related(RELATION_DESCRIBED_BY)
                            .iter()
                            .map(|(_, name)| name.clone())
                            .collect();
                        (button.name.clone(), described)
                    })
                    .collect::<Vec<_>>()
            };
            let tree = tree_when(Duration::from_secs(5), settle_layout, |tree| {
                result_buttons(tree).len() == hits.len()
            })
            .expect("the AT reads every search result");
            assert_eq!(
                result_buttons(&tree).len(),
                hits.len(),
                "[{locale}] every result is a button; buttons: {:?}, results: {names:?}",
                tree.with_role("button")
                    .iter()
                    .map(|button| &button.name)
                    .collect::<Vec<_>>()
            );

            let mut spoken: Vec<(String, String)> = Vec::new();
            for (name, described) in result_buttons(&tree) {
                assert_eq!(
                    described.len(),
                    1,
                    "[{locale}] result {name:?} is described by exactly the section it opens"
                );
                spoken.push((name, described[0].clone()));
            }
            let mut sorted_spoken = spoken.clone();
            sorted_spoken.sort();
            let mut sorted_expected = expected.clone();
            sorted_expected.sort();
            assert_eq!(
                sorted_spoken, sorted_expected,
                "[{locale}] each result is read as its label described by its section"
            );
            let mut unique = sorted_spoken;
            unique.dedup();
            assert_eq!(
                unique.len(),
                spoken.len(),
                "[{locale}] name plus description must be unique: {spoken:?}"
            );
            window.destroy();
        }
    });
}
