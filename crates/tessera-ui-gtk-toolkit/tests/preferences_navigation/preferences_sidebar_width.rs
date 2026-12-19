// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

use gtk4::glib;
use gtk4::prelude::*;
use tessera_ui_gtk_toolkit::preferences::PlainLook;

use support::{OpenPreferences, sidebar, sidebar_rows};

/// The fixed width of the preferences window.
const WIDTH: i32 = tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.width() as i32;

/// The section-name labels of the sidebar list: the child before the badge pill of each row's box.
fn section_labels(window: &gtk4::ApplicationWindow) -> Vec<gtk4::Label> {
    sidebar_rows(&sidebar(window.upcast_ref()))
        .iter()
        .map(|row| {
            row.child()
                .and_then(|row_box| row_box.last_child())
                .and_then(|pill| pill.prev_sibling())
                .and_downcast::<gtk4::Label>()
                .expect("the row holds the name label before its badge pill")
        })
        .collect()
}

fn check(locale: &'static str) {
    let open = OpenPreferences::builder(Rc::new(PlainLook))
        .id("preferences_sidebar_width")
        .locale(locale)
        .open();
    let window = &open.window;
    assert!(
        support::wait_until(|| window.is_mapped() && window.width() == WIDTH),
        "locale '{locale}': window mapped={}, width={}, expected {WIDTH}",
        window.is_mapped(),
        window.width(),
    );
    let context = glib::MainContext::default();
    // The sidebar reaches its natural width over the next frames (178 px, then 180 px for "de"), so
    // pump frame-clock ticks until the label widths hold for 5 consecutive frames.
    let timed_out = Rc::new(Cell::new(false));
    let timeout_flag = Rc::clone(&timed_out);
    let timer = glib::timeout_add_local_once(Duration::from_secs(2), move || {
        timeout_flag.set(true);
    });
    let settled = Rc::new(Cell::new(false));
    let settled_flag = Rc::clone(&settled);
    let last_widths = Rc::new(RefCell::new(Vec::<i32>::new()));
    let last_ref = Rc::clone(&last_widths);
    let win_ref = window.clone();
    let stable = Cell::new(0usize);
    let tick = window.add_tick_callback(move |widget, _| {
        let widths: Vec<i32> = section_labels(&win_ref).iter().map(|l| l.width()).collect();
        let mut last = last_ref.borrow_mut();
        let next = if widths == *last { stable.get() + 1 } else { 0 };
        stable.set(next);
        *last = widths;
        if next >= 5 {
            settled_flag.set(true);
            glib::ControlFlow::Break
        } else {
            widget.queue_draw();
            glib::ControlFlow::Continue
        }
    });
    window.queue_draw();
    while !settled.get() && !timed_out.get() {
        context.iteration(true);
    }
    if !settled.get() {
        tick.remove();
    }
    if !timed_out.get() {
        timer.remove();
    }
    assert!(
        settled.get(),
        "locale '{locale}': the sidebar width did not settle, last widths {:?}",
        last_widths.borrow()
    );

    let labels = section_labels(window);
    assert!(!labels.is_empty(), "locale '{locale}': no section labels");
    // A row's label is as tall as its row lets it be, so the one-line height is the height of the
    // shortest label, a name that cannot wrap; a wrapped name is taller than that.
    let one_line = labels
        .iter()
        .map(|label| label.height())
        .min()
        .expect("at least one label");
    let wrapped: Vec<String> = labels
        .iter()
        .filter(|label| {
            let (at_width, _, _, _) = label.measure(gtk4::Orientation::Vertical, label.width());
            let (unbounded, _, _, _) = label.measure(gtk4::Orientation::Vertical, -1);
            label.layout().line_count() != 1 || label.height() != one_line || at_width != unbounded
        })
        .map(|label| {
            format!(
                "'{}' ({} lines, {} px high, one line is {one_line} px, {} px wide)",
                label.text(),
                label.layout().line_count(),
                label.height(),
                label.width()
            )
        })
        .collect();
    assert!(
        wrapped.is_empty(),
        "locale '{locale}': section names wrap in the sidebar: {wrapped:?}"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn section_names_stay_on_one_line_in_de_ru_ja() {
    gtk4::test_synced(|| {
        let _exclusive = support::exclusive();
        for locale in ["de", "ru", "ja"] {
            check(locale);
        }
    });
}
