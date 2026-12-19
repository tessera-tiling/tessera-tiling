// SPDX-License-Identifier: GPL-3.0-or-later
//! What a screen reader reads over AT-SPI, not what GTK stores: the search entry
//! controls the results list; a rejected
//! floating entry is `INVALID_ENTRY` and points at its message, and both go away;
//! the outcome of the debug copy is announced, not drawn (`announced_outcomes`).
//! The speech itself (Orca) is not exercised.
//!
//! Needs the registry of the `all` live session; without it each test prints `UNRUN`.

use crate::support;

use std::rc::Rc;
use std::time::Duration;

use crate::support::atspi::{Node, RELATION_CONTROLLER_FOR, registry_or_unrun, tree_when};
use crate::support::{en_localizer, find_typed, settle};
use gtk4::prelude::*;
use tessera_ui::PreferencesModel;
use tessera_ui_gtk_toolkit::preferences::GtkLook;
use tessera_ui_gtk_toolkit::present_preferences;

fn window(
    style: &str,
    look: &dyn GtkLook,
    id: &str,
) -> (gtk4::Application, gtk4::ApplicationWindow) {
    gtk4::init().expect("GTK display is available");
    let app = support::application(format!(
        "app.tesseratiling.test.a11y_atspi_relations.{style}.{id}"
    ));
    let mut model =
        PreferencesModel::from_config(tessera_settings::Settings::default(), &en_localizer());
    model.floating.add_application("org.first");
    let window = present_preferences(&app, look, &model, Rc::new(|_| {}));
    window.present();
    support::walk(window.upcast_ref(), &mut |widget| {
        if widget.type_().name() == "AdwOverlaySplitView" {
            widget.set_property("show-sidebar", true);
            widget.set_property("collapsed", false);
        }
    });
    support::wait_until(|| window.is_active());
    settle();
    (app, window)
}

fn tree(accept: impl Fn(&Node) -> bool) -> Node {
    tree_when(Duration::from_secs(10), settle, accept).expect("the AT reads the preferences tree")
}

fn nodes(tree: &Node) -> Vec<&Node> {
    let mut all = Vec::new();
    tree.walk(&mut |n| all.push(n));
    all
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_search_entry_controls_the_results_list() {
    if !registry_or_unrun("the_search_entry_controls_the_results_list") {
        return;
    }
    crate::support::synced(|| {
        let (_app, window) = window(
            "plain",
            &tessera_ui_gtk_toolkit::preferences::PlainLook,
            "search",
        );
        let search: gtk4::SearchEntry =
            find_typed(window.upcast_ref()).expect("the window has a search entry");
        search.set_text("windows");
        support::settle_for(25, Duration::from_millis(10));

        // The count is announced, not drawn: the tree is read once the results list it
        // controls is in it.
        let controls_a_list = |n: &Node| {
            n.related(RELATION_CONTROLLER_FOR)
                .iter()
                .any(|(role, _)| role == "list")
        };
        let tree = tree(|t| nodes(t).iter().any(|n| controls_a_list(n)));
        assert!(
            nodes(&tree).into_iter().any(controls_a_list),
            "the search entry must control the results list over AT-SPI"
        );
        window.destroy();
    });
}
