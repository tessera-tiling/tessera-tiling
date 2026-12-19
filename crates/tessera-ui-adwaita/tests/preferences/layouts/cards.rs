// SPDX-License-Identifier: GPL-3.0-or-later
//! The "My layouts" cards sit in one row for the core's default cycle,
//! and the "Preview" group names the layout, describes it and says where it is
//! in use, in both the GTK and the libadwaita look.
//!
//! Needs a display:
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test preferences_layouts_cards`.

use super::add_button;
use crate::support;

use gtk4::prelude::*;
use tessera_ui::preferences::WorkspaceLayoutRow;
use tessera_ui::preferences::navigation::SectionId;

use crate::support::{
    OpenPreferences, collect_labels, en, en_with, find_named, looks, open_on_section, settle,
};

fn labels(widget: &gtk4::Widget) -> Vec<gtk4::Label> {
    let mut found = Vec::new();
    collect_labels(widget, &mut found);
    found
}

/// Opens the Layouts page for the core's default cycle with its second layout in use and
/// assigned to the workspace "Work", which is the one the reader is in, for every look, and runs
/// `body` on the page scope and the changes the page emits.
fn each_page(
    body: impl Fn(&gtk4::Widget) + Send + std::panic::UnwindSafe + std::panic::RefUnwindSafe + 'static,
) {
    crate::support::synced(move || {
        gtk4::init().expect("GTK display is available");
        for (style, look) in looks() {
            let cycle = crate::common::default_layout_cycle();
            let (shown, other) = (cycle[1], cycle[0]);
            let (open, scope) = open_on_section(
                OpenPreferences::builder(look)
                    .id(&format!("layouts_cards.{style}"))
                    .model(move |model| {
                        model.layouts.active_cycle = cycle.to_vec();
                        model.selected_layout = shown;
                        model.per_workspace_layouts = true;
                        model.active_workspace = 1;
                        model.workspace_layout_rows = vec![
                            WorkspaceLayoutRow {
                                workspace: 1,
                                name: "Work".to_owned(),
                                layout: shown,
                            },
                            WorkspaceLayoutRow {
                                workspace: 2,
                                name: "Home".to_owned(),
                                layout: other,
                            },
                        ];
                    }),
                SectionId::Layouts,
                style,
            );
            body(&scope);
            open.window.destroy();
        }
    });
}

/// The rows of the cycle, in order: the gallery is a list of `CycleRow` items.
fn cards(scope: &gtk4::Widget) -> Vec<gtk4::Widget> {
    let gallery = find_named(scope, "layouts.gallery").expect("the page has a gallery");
    support::widgets_under(&gallery)
        .into_iter()
        .filter(|widget| widget.has_css_class("tessera-cycle-row"))
        .collect()
}

/// The detail card of the layout shown, beside the gallery.
fn shown(scope: &gtk4::Widget) -> gtk4::Widget {
    let gallery = find_named(scope, "layouts.gallery").expect("the page has a gallery");
    super::detail_card(&gallery)
}

/// The cycle is a gallery: each layout is one card of its own, in the order of the cycle.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn each_layout_of_the_cycle_has_its_own_card() {
    each_page(|scope| {
        let board = find_named(scope, "layouts.gallery").expect("the page has a gallery");
        let cards = cards(scope);
        assert_eq!(cards.len(), crate::common::default_layout_cycle().len());
        // GTK CSS has no `:has()`: the list holding the cycle rows is styled by its own class.
        let adwaita = scope.root().is_some_and(|root| {
            root.upcast_ref::<gtk4::Widget>()
                .has_css_class("tessera-adw")
        });
        assert!(
            !adwaita
                || cards.iter().all(|card| card
                    .parent()
                    .is_some_and(|list| list.has_css_class("tessera-cycle-list"))),
            "the list of cycle rows has the cycle-list class"
        );
        // The gallery wraps: a later card sits on a lower line or to the right on the same one.
        let places: Vec<(i32, i32)> = cards
            .iter()
            .map(|card| {
                let bounds = card.compute_bounds(&board).expect("the card has bounds");
                (bounds.y() as i32, bounds.x() as i32)
            })
            .collect();
        assert!(
            places.windows(2).all(|pair| pair[0] < pair[1]),
            "{places:?}"
        );
    });
}

/// What adds a layout to the cycle is a choice of the layouts outside it, in a group of its own
/// under the gallery.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_add_row_follows_the_cards_of_the_cycle() {
    each_page(|scope| {
        let last = cards(scope).pop().expect("a card");
        let add = add_button(scope).expect("the add button is on the page");
        let top = |widget: &gtk4::Widget| widget.compute_bounds(scope).expect("bounds").y();
        assert!(top(&add) > top(&last), "the add choice follows the cards");
    });
}

/// The shown card names the layout, describes it and, on the layout in use, says where; on
/// another layout it offers "Use on {area}" instead.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_shown_card_names_describes_and_marks_the_layout() {
    let cycle = crate::common::default_layout_cycle();
    let shown_layout = cycle[1];
    let other_layout = cycle[2];
    let shown_name = en(tessera_ui::preferences::layout_message(shown_layout).as_str());
    let other_name = en(tessera_ui::preferences::layout_message(other_layout).as_str());
    each_page(move |scope| {
        let shown_text = |wanted: &str| {
            labels(&shown(scope))
                .iter()
                .any(|l| support::is_shown(l.upcast_ref()) && l.text().contains(wanted))
        };
        // The core's second layout is in use, in "Work".
        assert!(shown_text(&shown_name), "title names the layout");
        assert!(
            shown_text(&en_with("ui-layouts-in-use-in", &[("areas", "Work")])),
            "badge says where it is in use"
        );
        let other_index = cycle
            .iter()
            .position(|layout| *layout == other_layout)
            .expect("the default cycle contains the other layout");
        support::press_card(&cards(scope)[other_index]);
        settle();
        assert!(
            !shown_text(&en_with("ui-layouts-in-use-in", &[("areas", "")])),
            "no badge on another layout"
        );
        assert!(shown_text(&other_name), "title follows the card");
        let use_button = support::find_by(&shown(scope), |b: &gtk4::Button| {
            b.label().as_deref()
                == Some(en_with("ui-layouts-use-in", &[("place", "Work")]).as_str())
        })
        .expect("the use button");
        assert!(use_button.is_visible());
    });
}
