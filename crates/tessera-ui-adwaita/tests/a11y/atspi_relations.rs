// SPDX-License-Identifier: GPL-3.0-or-later
//! What a screen reader reads over AT-SPI, not what GTK stores: the search entry
//! controls the results list; a rejected
//! floating entry is `INVALID_ENTRY` and points at its message, and both go away;
//! the outcome of the debug copy is announced, not drawn (`announced_outcomes`); a decorative
//! picture is not in the tree while its page is on the screen.
//! The speech itself (Orca) is not exercised.
//!
//! Needs the registry of the `all` live session; without it each test prints `UNRUN`.

use crate::support;

use std::rc::Rc;
use std::time::Duration;

use crate::support::atspi::{Node, RELATION_CONTROLLER_FOR, registry_or_unrun, tree_when};
use crate::support::{en_localizer, find_typed, looks, settle};
use gtk4::prelude::*;
use tessera_ui::{PreferencesModel, SectionId};
use tessera_ui_gtk_toolkit::preferences::GtkLook;
use tessera_ui_gtk_toolkit::{preferences::show_section, present_preferences};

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

/// GTK clears the hidden state of a widget each time it maps it, so the tree is read while the
/// page is on the screen. The pictures and a button of the same page carry a description that
/// tells them apart in the tree: the button must be there, the pictures must not.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_decorative_picture_on_the_open_page_is_not_in_the_tree() {
    const PICTURE: &str = "decorative picture under test";
    const BUTTON: &str = "button under test";
    if !registry_or_unrun("a_decorative_picture_on_the_open_page_is_not_in_the_tree") {
        return;
    }
    crate::support::synced(|| {
        let describe = |widget: &gtk4::Widget, text: &str| {
            widget.update_property(&[gtk4::accessible::Property::Description(text)]);
        };
        for (style, look) in looks() {
            for (section, class) in [
                (SectionId::About, "tessera-about-mark"),
                (SectionId::Layouts, "tessera-preview"),
            ] {
                let (_app, window) = window(style, look.as_ref(), section.id());
                show_section(&window, section);
                let mut pictures = 0;
                let shown = support::wait_until(|| {
                    support::walk(window.upcast_ref(), &mut |widget| {
                        if widget.has_css_class(class) && widget.is_mapped() {
                            // The icon of the mark lies over the picture that carries the role.
                            let picture = if widget.is::<gtk4::Image>() {
                                widget.parent().and_then(|over| over.first_child())
                            } else {
                                Some(widget.clone())
                            };
                            describe(&picture.expect("the picture"), PICTURE);
                            pictures += 1;
                        }
                    });
                    pictures > 0
                });
                assert!(shown, "{style}: the {section:?} page shows its picture");
                settle();
                let page = support::find_stack_with(window.upcast_ref(), section.id())
                    .and_then(|stack| stack.visible_child())
                    .expect("the open page");
                let mut button = None;
                support::walk(&page, &mut |widget| {
                    if button.is_none() && widget.is::<gtk4::Button>() && widget.is_mapped() {
                        button = Some(widget.clone());
                    }
                });
                describe(&button.expect("the page has a button"), BUTTON);

                let tree = tree(|t| nodes(t).iter().any(|n| n.description == BUTTON));
                let read = nodes(&tree)
                    .into_iter()
                    .filter(|n| n.description == PICTURE)
                    .map(|n| format!("{} {:?}", n.role, n.name))
                    .collect::<Vec<_>>();
                assert!(
                    read.is_empty(),
                    "{style}: a screen reader finds decorative pictures on the {section:?} page: \
                     {read:?}"
                );
                window.destroy();
            }
        }
    });
}
