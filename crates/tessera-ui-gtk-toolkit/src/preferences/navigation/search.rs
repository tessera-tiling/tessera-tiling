// SPDX-License-Identifier: GPL-3.0-or-later
//! The search bar of the navigation: its entry, arrow keys and the characters it counts.

use super::*;

/// Up/Down move the focus between the rows of a list without opening a
/// section: GTK's own cursor movement would select the row, and the
/// selection must keep naming the section that is open.
pub(super) fn vertical_arrows(lists: &[gtk4::ListBox]) -> gtk4::EventControllerKey {
    let keys = gtk4::EventControllerKey::new();
    keys.set_propagation_phase(gtk4::PropagationPhase::Capture);
    let lists: Vec<_> = lists.iter().map(|list| list.downgrade()).collect();
    keys.connect_key_pressed(move |_, keyval, _, _| {
        if keyval != gtk4::gdk::Key::Down && keyval != gtk4::gdk::Key::Up {
            return gtk4::glib::Propagation::Proceed;
        }

        let step: i32 = if keyval == gtk4::gdk::Key::Down {
            1
        } else {
            -1
        };
        for list in lists.iter().filter_map(|list| list.upgrade()) {
            let Some(current) = focused_row_index(&list) else {
                continue;
            };
            let target = list.row_at_index(current + step);
            let Some(target) = target.as_ref().and_then(focus_target) else {
                return gtk4::glib::Propagation::Proceed;
            };
            target.grab_focus();
            return gtk4::glib::Propagation::Stop;
        }
        gtk4::glib::Propagation::Proceed
    });
    keys
}

/// The search bar: the field with its shortcut hint inside it, on the right. The
/// results are not part of the bar's layout: they float in a popover under the field,
/// over the page, and are capped in height so a long list scrolls.
pub(super) fn build_search_bar(
    localizer: &Localizer,
    search: &gtk4::SearchEntry,
    status: &gtk4::Label,
    results: &gtk4::ListBox,
    state: &Rc<RefCell<NavigationSearch>>,
) -> (gtk4::Box, gtk4::Label) {
    let bar = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    bar.add_css_class("tessera-search-bar");

    // The entry carries the accessible name; the placeholder only prompts.
    search.set_hexpand(true);
    let hint = gtk4::Label::new(Some(&localizer.text("ui-nav-search-shortcut")));
    hint.add_css_class("caption");
    hint.add_css_class("monospace");
    hint.add_css_class("tessera-kbd");
    hint.set_halign(gtk4::Align::End);
    hint.set_valign(gtk4::Align::Center);
    hint.set_margin_end(gap(Spacing::Tight));
    // The clicks reach the field under it.
    hint.set_can_target(false);
    hint.set_visible(state.borrow().overlay_hint_visible());
    // The typed text is an edit of the core query; a typed query shows the field's own clear
    // icon where the hint sits, and the core says when.
    search.connect_changed({
        let hint = hint.clone();
        let state = Rc::clone(state);
        move |entry| {
            update_query(&state, &hint, &entry.text());
        }
    });
    let overlay = gtk4::Overlay::new();
    overlay.set_child(Some(search));
    overlay.add_overlay(&hint);
    bar.append(&overlay);

    let scroller = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vscrollbar_policy(gtk4::PolicyType::Automatic)
        .propagate_natural_height(true)
        .max_content_height({
            let (rows, height) = SearchPresentation::POPUP_HEIGHT_METRICS;
            SearchPresentation::popup_height(px(GnomeHig.metric(rows)), px(GnomeHig.metric(height)))
        })
        .child(results)
        .build();
    // Outside the scroller, so the line under a cut list stays in view.
    status.set_visible(false);
    status.set_wrap(true);
    status.add_css_class("dim-label");
    status.set_margin_top(gap(Spacing::Tight));
    status.set_margin_bottom(gap(Spacing::Tight));
    status.set_margin_start(gap(Spacing::Related));
    status.set_margin_end(gap(Spacing::Related));
    let content = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    content.append(&scroller);
    content.append(status);
    // Under the field and over the page. The field keeps focus while the box is open.
    let popover = gtk4::Popover::builder()
        .autohide(false)
        .has_arrow(false)
        .position(gtk4::PositionType::Bottom)
        .halign(gtk4::Align::Start)
        .child(&content)
        .build();
    popover.add_css_class("tessera-search-results");
    popover.set_parent(search);
    search.connect_destroy({
        let popover = popover.clone();
        move |_| popover.unparent()
    });
    results.connect_visible_notify({
        let search = search.downgrade();
        // Weak: the popover holds the results, so a strong handle here is a cycle.
        let popover = popover.downgrade();
        move |results| {
            if let (Some(search), Some(popover)) = (search.upgrade(), popover.upgrade()) {
                // Inside the window, with the field's left margin on the right too: a popup
                // that reaches the window's edge is closed at once on some backends
                // (Broadway), and the plain look's field spans the window.
                let cap = px(GnomeHig.metric(SearchPresentation::POPUP_WIDTH_METRIC));
                let width = search.root().map_or(cap, |root| {
                    let window = root.upcast_ref::<gtk4::Widget>();
                    let left = search.compute_bounds(window).map_or(0.0, |b| b.x());
                    SearchPresentation::popup_width(cap, window.width(), left as i32)
                });
                popover.set_width_request(width);
                // The property, not `is_visible`: that one also asks the popover. A field
                // outside a window has no surface to parent the popup: GTK crashes there.
                popover.set_visible(results.property("visible") && search.root().is_some());
            }
        }
    });
    (bar, hint)
}

pub(super) fn update_query(state: &RefCell<NavigationSearch>, hint: &gtk4::Label, query: &str) {
    state.borrow_mut().set_query(query);
    let visible = state.borrow().overlay_hint_visible();
    hint.set_visible(visible);
}

/// The `max_width_chars` of a label whose cap the table names.
pub(super) fn chars(name: Measure) -> i32 {
    px(GnomeHig.metric(name))
}
