// SPDX-License-Identifier: GPL-3.0-or-later
//! A gallery grid wraps into the columns the core's rule gives its width, light and dark, in the
//! compact and in the wide window.

use crate::appearance::{HEIGHT, WIDTHS, force_scheme};
use crate::support::{
    find_widget, looks, new_pages, section_stack, settle_layout, settle_until, walk,
};

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::SectionId;
use tessera_ui::toolkit::layout::{TranslationTable, grid_columns};
use tessera_ui::toolkit::names::Measure;
use tessera_ui_gtk_toolkit::preferences::GtkLook;
use tessera_ui_tables::gtk::GnomeHig;

/// The health strip's cards per line the core allows.
const STRIP_MAX: u32 = 4;

/// The children of the flow, in order.
fn cards(flow: &gtk4::Widget) -> Vec<gtk4::Widget> {
    let mut cards = Vec::new();
    let mut child = flow.first_child();
    while let Some(widget) = child {
        child = widget.next_sibling();
        cards.push(widget);
    }
    cards
}

/// How many cards share the first line, read from where the cards sit.
fn first_line(flow: &gtk4::Widget) -> usize {
    let top = |card: &gtk4::Widget| card.compute_bounds(flow).expect("card bounds").y();
    let cards = cards(flow);
    let first = top(&cards[0]);
    cards
        .iter()
        .take_while(|card| (top(card) - first).abs() < 1.0)
        .count()
}

/// The strip of the About page, opened at `width` in the given appearance, holds the columns
/// the core declares and clips no card.
pub(crate) fn check(style: &str, look: &Rc<dyn GtkLook>, width: i32, dark: bool) {
    let open = new_pages(look.clone())
        .id(&format!("gallery-grid-{width}-{dark}"))
        .size(width, HEIGHT)
        .open();
    let page = open.page(SectionId::About);
    section_stack(open.window.upcast_ref()).set_visible_child_name(SectionId::About.id());
    settle_until("the page to be allocated", || page.width() > 0);
    force_scheme(&open.window, dark);
    settle_layout();
    let strip = find_widget(&page, &|w| {
        w.downcast_ref::<gtk4::FlowBox>().is_some() && w.has_css_class("tessera-board")
    })
    .unwrap_or_else(|| panic!("{style}: the health strip"));
    let flow = strip.downcast_ref::<gtk4::FlowBox>().expect("a flow");
    let cards = cards(&strip);
    let least = cards
        .iter()
        // The core's track: the widest card with its texts on one line, its natural width.
        // The card is the child of its flow item, which reports the card's least width.
        .filter_map(gtk4::Widget::first_child)
        .map(|card| card.measure(gtk4::Orientation::Horizontal, -1).1)
        .max()
        .unwrap_or(0)
        .max(GnomeHig.metric(Measure::GalleryCardMinWidth) as i32);
    let want = grid_columns(
        u32::try_from(strip.width()).unwrap_or(0),
        flow.column_spacing(),
        u32::try_from(least).unwrap_or(0),
        STRIP_MAX,
        cards.len(),
    ) as usize;
    assert_eq!(
        first_line(&strip),
        want,
        "{style} {width}px dark={dark}: the strip's first line holds the core's columns"
    );
    // Every card is on a line of its own width: none is cut at the right edge.
    walk(&strip, &mut |card| {
        if card.parent().as_ref() == Some(&strip) {
            let right = card.compute_bounds(&strip).expect("bounds").x() + card.width() as f32;
            assert!(
                right <= strip.width() as f32 + 1.0,
                "{style} {width}px: a card overflows"
            );
        }
    });
    drop(open);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_health_strip_wraps_into_the_columns_the_core_declares() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        for (style, look) in looks() {
            for width in WIDTHS {
                for dark in [false, true] {
                    check(style, &look, width, dark);
                }
            }
        }
    });
}
