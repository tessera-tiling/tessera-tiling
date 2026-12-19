// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The Mouse page, realized from the core's tree.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test preferences_mouse -- --test-threads=1`.

#[path = "../support/mod.rs"]
mod support;

use gtk4::prelude::*;
use tessera_ui::preferences::navigation::SectionId;

/// The drag modifier names itself at the start of its row and the link to Shortcuts stays at
/// the end: the keycaps group fills the line, so it is not pushed beside the link.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_drag_modifier_starts_its_row_and_the_link_ends_it() {
    gtk4::test_synced(|| {
        let open = support::OpenPreferences::builder(std::rc::Rc::new(
            tessera_ui_gtk_toolkit::preferences::PlainLook,
        ))
        .id("gtkPages.mouse-drag-modifier")
        .size(1120, 780)
        .open();
        let page = open.page(SectionId::Mouse);
        support::section_stack(open.window.upcast_ref())
            .set_visible_child_name(SectionId::Mouse.id());
        support::settle_page_layout();
        let label = support::find_widget(&page, &|widget| {
            widget
                .downcast_ref::<gtk4::Label>()
                .is_some_and(|label| label.label().to_lowercase().contains("drag modifier"))
        })
        .expect("the row names the drag modifier");
        let row = label
            .ancestor(gtk4::ListBoxRow::static_type())
            .expect("the label sits in a row");
        let start = label.compute_bounds(&row).expect("laid out").x();
        assert!(
            start < 40.0,
            "the label starts {start}px into the row, beside the link instead of at its start"
        );
    });
}

/// A row diagram keeps the core size (72 x 48) at the wide size: the row's free width is not
/// given to the drawing.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn row_diagrams_keep_the_core_size() {
    gtk4::test_synced(|| {
        let open = support::OpenPreferences::builder(std::rc::Rc::new(
            tessera_ui_gtk_toolkit::preferences::PlainLook,
        ))
        .id("gtkPages.mouse-diagram-size")
        .size(1120, 780)
        .open();
        let page = open.page(SectionId::Mouse);
        support::section_stack(open.window.upcast_ref())
            .set_visible_child_name(SectionId::Mouse.id());
        support::settle_page_layout();
        let sizes: Vec<(i32, i32)> = support::descendants(&page)
            .iter()
            .filter(|widget| widget.has_css_class("row-diagram"))
            .map(|widget| (widget.width(), widget.height()))
            .collect();
        assert!(
            sizes.len() >= 4,
            "the Mouse page has its diagrams, found {sizes:?}"
        );
        for (width, height) in &sizes {
            assert!(
                (width - 72).abs() <= 1 && (height - 48).abs() <= 1,
                "a row diagram is {width}x{height}, not 72x48: {sizes:?}"
            );
        }
        // The words of every diagram row start at one column, whatever their length.
        let starts: Vec<f32> = support::descendants(&page)
            .iter()
            .filter(|widget| widget.has_css_class("row-diagram"))
            .filter_map(|widget| widget.next_sibling())
            .filter_map(|texts| texts.compute_bounds(&page).map(|bounds| bounds.x()))
            .collect();
        assert_eq!(
            starts.len(),
            sizes.len(),
            "every diagram has its words beside it"
        );
        assert!(
            starts.iter().all(|x| (x - starts[0]).abs() <= 1.0),
            "the words of the diagram rows start at {starts:?}"
        );
    });
}
