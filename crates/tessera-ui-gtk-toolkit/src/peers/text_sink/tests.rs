// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_ui_linux_test_support::gtk::audit::stop_labels;

use super::*;

fn wrap() -> (gtk4::FlowBox, Slots) {
    let flow = gtk4::FlowBox::builder().focusable(false).build();
    (flow.clone(), Slots::Wrap(flow))
}

fn column() -> (gtk4::Box, Slots) {
    let column = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
    (column.clone(), Slots::Flow(column))
}

/// Places `widget` after the others, as a realized child is placed.
fn put(slots: &Slots, widget: &impl IsA<gtk4::Widget>) -> gtk4::Widget {
    let after = match slots {
        Slots::Flow(flow) => flow.last_child(),
        _ => None,
    };
    slots.put(
        Slot::Content,
        widget.upcast_ref(),
        after.as_ref(),
        usize::MAX,
        false,
    )
}

/// `"before"`, `middle` and `"after"` in a window.
fn window_around(middle: &impl IsA<gtk4::Widget>) -> gtk4::Window {
    let column = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    column.append(&gtk4::Button::with_label("before"));
    column.append(middle);
    column.append(&gtk4::Button::with_label("after"));
    let window = gtk4::Window::builder().child(&column).build();
    window.present();
    window
}

/// Tab meets `expected` all the way through, and Shift+Tab the same the other way round.
fn assert_stops(window: &gtk4::Window, expected: &[&str], when: &str) {
    while gtk4::glib::MainContext::default().iteration(false) {}
    let mut expected = expected.to_vec();
    assert_eq!(
        stop_labels(window, gtk4::DirectionType::TabForward),
        expected,
        "Tab, {when}"
    );
    expected.reverse();
    assert_eq!(
        stop_labels(window, gtk4::DirectionType::TabBackward),
        expected,
        "Shift+Tab, {when}"
    );
}

/// For a cell of text that is a stop: Tab meets `expected`, and Shift+Tab gets all the way
/// back. It may pass over a later cell, because a `GtkFlowBox` is entered backwards at the
/// last cell that had the focus.
fn assert_no_trap(window: &gtk4::Window, expected: &[&str], when: &str) {
    while gtk4::glib::MainContext::default().iteration(false) {}
    assert_eq!(
        stop_labels(window, gtk4::DirectionType::TabForward),
        expected,
        "Tab, {when}"
    );
    let back = stop_labels(window, gtk4::DirectionType::TabBackward);
    assert_eq!(
        (back.first(), back.last()),
        (Some(&"after".to_owned()), Some(&"before".to_owned())),
        "Shift+Tab, {when}: {back:?}"
    );
}

fn live(test: &str, body: impl FnOnce() + Send + std::panic::UnwindSafe + 'static) {
    if crate::preferences::display_available(test) {
        gtk4::test_synced(body);
    }
}

/// A wrapping box is passed while it holds text alone, and its stops follow each control
/// that arrives, goes, is hidden or is off.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_wrapping_box_keeps_its_stops_as_its_controls_change() {
    live(
        "a_wrapping_box_keeps_its_stops_as_its_controls_change",
        || {
            let (flow, items) = wrap();
            let (line, parts) = column();
            put(&parts, &gtk4::Label::new(Some("Alt")));
            put(&items, &line);
            let window = window_around(&flow);
            assert_stops(&window, &["before", "after"], "text alone");

            let keep = gtk4::Button::with_label("keep");
            put(&items, &keep);
            let copy = gtk4::Button::with_label("copy");
            put(&parts, &copy);
            let both = ["before", "copy", "keep", "after"];
            let one = ["before", "Alt", "keep", "after"];
            assert_stops(&window, &both, "a control arrives");
            parts.take(Slot::Content, copy.upcast_ref());
            assert_no_trap(&window, &one, "the control goes");
            put(&parts, &copy);
            assert_no_trap(&window, &both, "it comes back");
            copy.set_visible(false);
            assert_no_trap(&window, &one, "it is hidden");
            copy.set_visible(true);
            assert_no_trap(&window, &both, "it is shown");
            copy.set_sensitive(false);
            assert_no_trap(&window, &one, "it is off");
            copy.set_sensitive(true);
            assert_no_trap(&window, &both, "it is on");
            keep.set_visible(false);
            assert_stops(
                &window,
                &["before", "copy", "after"],
                "a whole child is hidden",
            );
            copy.set_visible(false);
            assert_stops(&window, &["before", "after"], "no control is shown");
            window.destroy();
        },
    );
}

/// The segments of a filter: a wrapping box in a child of another, filled after it is placed.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_nested_wrapping_box_adds_no_stop() {
    live("a_nested_wrapping_box_adds_no_stop", || {
        let (flow, items) = wrap();
        let (segments, inner) = wrap();
        put(&items, &segments);
        put(&inner, &gtk4::Button::with_label("All"));
        let window = window_around(&flow);
        assert_stops(&window, &["before", "All", "after"], "a nested box");
        window.destroy();
    });
}

/// A list row moves Tab on only when it takes the focus or a control in it does.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_list_keeps_its_stops_as_a_control_is_hidden() {
    live("a_list_keeps_its_stops_as_a_control_is_hidden", || {
        let list = gtk4::ListBox::builder()
            .selection_mode(gtk4::SelectionMode::None)
            .focusable(false)
            .build();
        let rows = Slots::Rows(list.clone());
        let (line, parts) = column();
        put(&parts, &gtk4::Label::new(Some("Alt")));
        let copy = gtk4::Button::with_label("copy");
        put(&parts, &copy);
        put(&rows, &line);
        put(&rows, &gtk4::Button::with_label("keep"));
        let window = window_around(&list);
        let both = ["before", "copy", "keep", "after"];
        assert_stops(&window, &both, "two controls");
        copy.set_visible(false);
        assert_stops(
            &window,
            &["before", "Alt", "keep", "after"],
            "one is hidden",
        );
        copy.set_visible(true);
        assert_stops(&window, &both, "it is shown");
        line.set_visible(false);
        assert_stops(&window, &["before", "keep", "after"], "its row is hidden");
        window.destroy();
    });
}

/// A control that arrives in a later row changes what a row of text before it must do.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_later_control_frees_tab_from_the_rows_before_it() {
    live("a_later_control_frees_tab_from_the_rows_before_it", || {
        let list = gtk4::ListBox::builder()
            .selection_mode(gtk4::SelectionMode::None)
            .focusable(false)
            .build();
        let rows = Slots::Rows(list.clone());
        let (line, parts) = column();
        put(&parts, &gtk4::Label::new(Some("Alt")));
        put(&rows, &line);
        let window = window_around(&list);
        assert_stops(&window, &["before", "after"], "text alone");
        put(&rows, &gtk4::Button::with_label("keep"));
        assert_stops(
            &window,
            &["before", "Alt", "keep", "after"],
            "a control arrives below",
        );
        window.destroy();
    });
}
