// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;

use std::rc::Rc;

use gtk4::prelude::*;
use support::accessible::accessible_label_is;
use support::{settle, wait_until};
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, build_search_index};
use tessera_ui_gtk_toolkit::preferences::NavigationShell;

/// A shell opened on the first section, with the index the localizer's locale gives.
fn shell(localizer: &Rc<Localizer>) -> NavigationShell {
    gtk4::init().expect("GTK display is available");
    let index = build_search_index(localizer);
    NavigationShell::build(
        Rc::clone(localizer),
        index,
        SectionId::all()[0],
        |_| {},
        |_| {},
    )
}

/// The children of `widget` whose visibility flag is set.
fn visible_children(widget: &impl IsA<gtk4::Widget>) -> Vec<gtk4::Widget> {
    let mut out = Vec::new();
    let mut child = widget.first_child();
    while let Some(node) = child {
        if node.is_visible() {
            out.push(node.clone());
        }
        child = node.next_sibling();
    }
    out
}

/// The texts of every label in the subtree of `widget`.
fn label_texts_under(widget: &impl IsA<gtk4::Widget>) -> Vec<String> {
    let mut texts = Vec::new();
    let mut child = widget.first_child();
    while let Some(node) = child {
        if let Some(label) = node.downcast_ref::<gtk4::Label>() {
            texts.push(label.text().to_string());
        }
        texts.extend(label_texts_under(&node));
        child = node.next_sibling();
    }
    texts
}

/// The bar shows the field and nothing beside it. No visible label sits above the field, and
/// the field offers only the placeholder the catalog gives.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_search_bar_has_no_visible_label_and_the_field_shows_only_the_placeholder() {
    gtk4::test_synced(|| {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let shell = shell(&localizer);

        let visible = visible_children(&shell.search_bar);
        assert_eq!(visible.len(), 1, "the bar holds the field alone");
        assert!(
            visible[0].downcast_ref::<gtk4::Label>().is_none(),
            "no visible label sits in the bar"
        );
        assert_eq!(
            visible[0].first_child().as_ref(),
            Some(shell.search.upcast_ref()),
            "the field leads the bar"
        );
        assert_eq!(
            shell.search.placeholder_text().as_deref(),
            Some(localizer.text("ui-nav-search-placeholder").as_str()),
            "the field prompts with the placeholder alone"
        );
    });
}

/// The field names itself for a screen reader with the search label of the catalog.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_search_field_carries_the_search_label_as_its_accessible_name() {
    gtk4::test_synced(|| {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let shell = shell(&localizer);

        assert!(
            accessible_label_is(&shell.search, &localizer.text("ui-nav-search-label")),
            "the accessible name of the field is the search label"
        );
    });
}

/// The shortcut hint sits inside the field at the right, not in a box beside it. It overlays
/// the entry at its right edge and lets the clicks reach the field under it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_shortcut_hint_sits_inside_the_field_at_the_right() {
    gtk4::test_synced(|| {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let shell = shell(&localizer);

        let overlay = shell.search.parent().expect("the entry sits in an overlay");
        assert_eq!(
            overlay.first_child().as_ref(),
            Some(shell.search.upcast_ref()),
            "the entry is the overlay's child"
        );
        let hint = overlay.last_child().expect("the overlay carries the hint");
        assert_eq!(hint.parent().as_ref(), Some(overlay.as_ref()));
        assert_eq!(
            hint.downcast_ref::<gtk4::Label>()
                .map(|l| l.text().to_string()),
            Some(localizer.text("ui-nav-search-shortcut")),
            "the hint shows the shortcut of the catalog"
        );
        assert_eq!(
            hint.halign(),
            gtk4::Align::End,
            "the hint sits at the right"
        );
        assert!(
            !hint.can_target(),
            "the clicks land on the field, not the hint"
        );
        let bar_children = visible_children(&shell.search_bar);
        assert!(
            bar_children.iter().all(|child| child != &hint),
            "the hint is not a widget beside the field"
        );
    });
}

/// The sidebar starts at the first section with no brand row above the list, and no glyph
/// marks the product anywhere in it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_sidebar_starts_at_the_first_section_without_a_brand_glyph() {
    gtk4::test_synced(|| {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let shell = shell(&localizer);

        assert_eq!(
            shell.root.first_child().as_ref(),
            Some(shell.list.upcast_ref()),
            "the list is the first thing in the sidebar"
        );
        assert_eq!(
            shell.root.last_child().as_ref(),
            Some(shell.list.upcast_ref()),
            "nothing frames the list"
        );
        let first = shell.list.row_at_index(0).expect("the first row");
        assert_eq!(
            first.widget_name().as_str(),
            SectionId::all()[0].id(),
            "the first row is the first section"
        );
        let glyphs = label_texts_under(&shell.root)
            .into_iter()
            .filter(|text| text.contains('\u{25E7}'))
            .collect::<Vec<String>>();
        assert!(
            glyphs.is_empty(),
            "no brand glyph marks the sidebar: {glyphs:?}"
        );
    });
}

/// The keyboard focus of the window that holds `widget`, as the window itself names it.
fn focus_of(widget: &impl IsA<gtk4::Widget>) -> Option<gtk4::Widget> {
    widget.root().and_then(|root| root.focus())
}

/// The popover the field parents, as the widget tree holds it.
fn popover_of(field: &gtk4::SearchEntry) -> gtk4::Widget {
    let mut child = field.first_child();
    while let Some(node) = child {
        if node.downcast_ref::<gtk4::Popover>().is_some() {
            return node;
        }
        child = node.next_sibling();
    }
    panic!("the field parents the results popover");
}

/// `widget` is `root` or sits anywhere under it in the widget tree.
fn is_in_subtree(widget: &impl IsA<gtk4::Widget>, root: &impl IsA<gtk4::Widget>) -> bool {
    let root = root.upcast_ref::<gtk4::Widget>();
    let mut node = Some(widget.upcast_ref::<gtk4::Widget>().clone());
    while let Some(current) = node {
        if current == *root {
            return true;
        }
        node = current.parent();
    }
    false
}

/// The keyboard focus sits in the field's own subtree, outside the popover. A search entry
/// hands the focus to its inner text. The popover that floats the results hangs under the entry
/// and is never the field's own content.
fn field_keeps_the_focus(field: &gtk4::SearchEntry, popover: &gtk4::Widget) -> bool {
    let field_widget = field.upcast_ref::<gtk4::Widget>();
    let Some(focused) = focus_of(field_widget) else {
        return false;
    };
    if is_in_subtree(&focused, popover) {
        return false;
    }
    is_in_subtree(&focused, field_widget)
}

/// The results float in a popover anchored under the field, over the page. The field keeps the
/// keyboard focus while the popover is open.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_results_float_in_a_popover_under_the_field_keeping_its_focus() {
    gtk4::test_synced(|| {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let shell = shell(&localizer);
        let window = gtk4::Window::new();
        window.set_child(Some(&shell.search_bar));
        window.present();
        assert!(wait_until(|| window.is_mapped()), "the window maps");

        assert!(shell.search.grab_focus(), "the field accepts the focus");
        let popover = popover_of(&shell.search);
        assert!(
            wait_until(|| field_keeps_the_focus(&shell.search, &popover)),
            "the window gives the field the focus"
        );
        shell.search.set_text("a");
        assert!(
            wait_until(|| shell.results.is_visible()),
            "a real query shows its results"
        );
        settle();

        let opened = popover
            .downcast_ref::<gtk4::Popover>()
            .expect("the results float in a popover, not in the bar's layout");
        assert!(
            is_in_subtree(&shell.results, &popover),
            "the results live inside the popover"
        );
        assert_eq!(
            opened.parent().as_ref(),
            Some(shell.search.upcast_ref()),
            "the popover anchors on the field"
        );
        assert!(opened.is_visible(), "the popover is open over the page");
        assert!(
            field_keeps_the_focus(&shell.search, &popover),
            "the popover leaves the field its focus"
        );
    });
}
