// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The main-area group of the Layouts page, realized from the core's tree: its label stays on
//! one line and the step rows under it take the core knob gap, not a provider padding.
//!
//! Section A pins the heading box (the "Main pane" label: one line, one-line height).
//! Section B pins the knob-row spacing three ways, so a failure names its layer: the
//! provider `Box` spacing (factory gap resolution), the rows' own margins (provider
//! margin/padding), and the painted visual gap between the row boxes.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test preferences_layouts -- --test-threads=1`.

#[path = "../support/mod.rs"]
mod support;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::Look;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_gtk_toolkit::preferences::PlainLook;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_main_area_label_is_one_line_and_the_steps_take_the_core_knob_gap() {
    gtk4::test_synced(|| {
        let open = support::OpenPreferences::builder(Rc::new(PlainLook))
            .id("gtkLayouts.main-area-one-line")
            .size(1120, 780)
            .open();
        let page = open.page(tessera_ui::preferences::navigation::SectionId::Layouts);
        support::section_stack(open.window.upcast_ref())
            .set_visible_child_name(tessera_ui::preferences::navigation::SectionId::Layouts.id());
        support::settle_page_layout();

        // The knob column of the group the core draws the step rows in (`Look::Knobs`).
        let knobs = support::find_widget(&page, &|widget| {
            widget.has_css_class("tessera-knobs-divided")
        })
        .expect("the main-area knob column");
        let expected = DrawnValues::DEFAULT
            .look_box(Look::Knobs)
            .expect("a drawn knob column")
            .gap
            .expect("a core knob gap");

        // Section A: the heading box. The "Main pane" label is one line and one line high,
        // so a tall heading box (wrapping) cannot explain a row-gap failure below.
        let mut labels = Vec::new();
        support::collect_labels(&knobs, &mut labels);
        assert!(!labels.is_empty(), "the knob column shows its label");
        let heading = labels
            .iter()
            .find(|label| label.text() == Localizer::with_locale("en").text("ui-layouts-main-area"))
            .expect("the knob column names the group");
        assert_eq!(
            heading.layout().line_count(),
            1,
            "heading-box: the label {:?} wraps to {} lines, not one",
            heading.text(),
            heading.layout().line_count()
        );
        let (at_width, _, _, _) = heading.measure(gtk4::Orientation::Vertical, heading.width());
        let (unbounded, _, _, _) = heading.measure(gtk4::Orientation::Vertical, -1);
        assert_eq!(
            (
                heading.layout().line_count(),
                heading.height(),
                at_width,
                unbounded
            ),
            (1, heading.height(), unbounded, unbounded),
            "heading-box: the Main pane label wraps ({} lines, {} px high, {} px at width vs {} px unbounded)",
            heading.layout().line_count(),
            heading.height(),
            at_width,
            unbounded
        );

        // Section A2: the name is one line even when the column is narrow, where a wrapping
        // label would break onto several. The measure at a narrow width must match the
        // unbounded (one-line) measure.
        let (narrow, _, _, _) = heading.measure(gtk4::Orientation::Vertical, 24);
        assert_eq!(
            narrow, unbounded,
            "heading-box: the Main pane label wraps to {} px tall at 24 px wide, not one line",
            narrow
        );

        // Section B1: the provider gap decision. A flow column carries no box spacing of
        // its own (its gaps ride on the entry margins `arrange` sets); the first row takes
        // no lead, every later row takes the core knob gap.
        let column = knobs
            .clone()
            .downcast::<gtk4::Box>()
            .expect("the knob column is a vertical box");
        assert_eq!(
            column.spacing(),
            0,
            "knob-row spacing: the knob column box carries spacing {}px, but flow gaps ride on entry margins",
            column.spacing()
        );
        let row_box = |name: &str| {
            let mut widget = support::find_named(&page, name).expect(name);
            loop {
                let parent = widget.parent().expect("a step row inside the knob column");
                if parent.has_css_class("tessera-knobs-divided") {
                    return widget;
                }
                widget = parent;
            }
        };
        let (count, ratio) = (
            row_box("session.main-pane-count"),
            row_box("session.main-pane-ratio"),
        );
        // Every row of the column leads with the gap — the column head ("Main pane") is
        // the one child that takes none, so both step rows carry the core knob gap above.
        for (name, row) in [("count", &count), ("ratio", &ratio)] {
            assert_eq!(
                (row.margin_top(), row.margin_bottom()),
                (expected as i32, 0),
                "knob-row lead: the {name} step row leads with margin {}px, not the core knob gap {}px",
                row.margin_top(),
                expected
            );
        }
        // Section B3: the painted visual gap between the row boxes.
        let place = |widget: &gtk4::Widget| {
            widget
                .compute_bounds(&page)
                .unwrap_or_else(|| panic!("{widget:?} is laid out"))
        };
        // A count at its limit has the line that says so under it, above the ratio.
        let above = ratio.prev_sibling().expect("a row above the ratio");
        let (above, ratio) = (place(&above), place(&ratio));
        let gap = ratio.y() - (above.y() + above.height());
        assert!(
            (gap - expected as f32).abs() <= 2.0,
            "knob-row visual gap: the ratio is {}px under the row above it, not the core knob gap {}px (that row at y={} h={}, ratio at y={})",
            gap,
            expected,
            above.y(),
            above.height(),
            ratio.y()
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_remove_control_uses_the_theme_trash_icon() {
    gtk4::test_synced(|| {
        // `new_pages` seeds windows with a floating rule and area rules, so the Rules
        // page — like the Layouts page — offers removing a row.
        let open = support::new_pages(Rc::new(PlainLook))
            .id("gtk.remove-uses-trash-icon")
            .size(1120, 780)
            .open();
        // Both pages carry a Remove control through the shared factory mapping
        // Icon::Removal -> Symbol::Remove -> user-trash-symbolic. The Layouts control is
        // a labelled "Remove …"; the Rules control is the icon-only "remove" node.
        for section in [
            tessera_ui::preferences::navigation::SectionId::Layouts,
            tessera_ui::preferences::navigation::SectionId::Rules,
        ] {
            let page = open.page(section);
            support::section_stack(open.window.upcast_ref()).set_visible_child_name(section.id());
            support::settle_page_layout();

            let remove = support::find_widget(&page, &|widget| {
                widget.downcast_ref::<gtk4::Button>().is_some_and(|button| {
                    // The Layouts control labels itself "Remove …" (a child Label, since the
                    // button is a custom container); the Rules control is named "remove".
                    support::button_label(button).is_some_and(|label| label.starts_with("Remove"))
                        || button.widget_name().contains("remove")
                })
            })
            .unwrap_or_else(|| panic!("the {} page offers removing a row", section.id()));
            let image = support::find_widget(&remove, &|widget| widget.is::<gtk4::Image>())
                .expect("the Remove button carries an icon");
            let image = image.downcast::<gtk4::Image>().unwrap();
            assert_eq!(
                image.icon_name().as_deref(),
                Some("user-trash-symbolic"),
                "the {} page's Remove button shows the theme's trash icon",
                section.id()
            );
        }
    });
}
/// The prototype pins the detail card at 345 CSS px wide with a 317x198 preview inside it. All of it resolves from the split's Fill columns
/// over the page column the Xfce design caps, so a provider leak that shrinks the column cannot pass.
/// The tolerance is the acceptance's +-2 px.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_detail_column_and_preview_take_the_prototype_geometry() {
    gtk4::test_synced(|| {
        let open = support::OpenPreferences::builder(Rc::new(PlainLook::xfce()))
            .id("gtkLayouts.detail-prototype-geometry")
            .size(1120, 780)
            .open();
        let page = open.page(tessera_ui::preferences::navigation::SectionId::Layouts);
        support::section_stack(open.window.upcast_ref())
            .set_visible_child_name(tessera_ui::preferences::navigation::SectionId::Layouts.id());
        support::settle_page_layout();
        support::settle_rebuild();

        let place = |widget: &gtk4::Widget| {
            widget
                .compute_bounds(&page)
                .unwrap_or_else(|| panic!("{widget:?} is laid out"))
        };
        let within = |what: &str, got: f32, want: f32| {
            assert!(
                (got - want).abs() <= 2.0,
                "{what}: {got} px, the prototype has {want} px (+-2)"
            );
        };

        let detail = support::find_widget(&page, &|widget| widget.has_css_class("tessera-detail"))
            .expect("the detail card must be in the layouts page");
        within("detail card width", place(&detail).width(), 345.0);

        let preview =
            support::find_widget(&detail, &|widget| widget.has_css_class("tessera-preview"))
                .expect("the preview diagram must be in the detail card");
        let preview = place(&preview);
        within("preview width", preview.width(), 317.0);
        within("preview height", preview.height(), 198.0);
    });
}
