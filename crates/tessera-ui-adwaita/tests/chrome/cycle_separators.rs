// SPDX-License-Identifier: GPL-3.0-or-later
//! The layout cycle of Layouts draws a separator between its rows (`.cycle-row { border-top }`,
//! none over the first), in both looks, both widths and both appearances.
use crate::appearance::{HEIGHT, WIDTHS, force_scheme};
use crate::support::{looks, new_pages, section_stack, settle_until};
use tessera_ui_linux_test_support::gtk::descendants;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::SectionId;
use tessera_ui_gtk_toolkit::preferences::GtkLook;

fn check(style: &str, look: &Rc<dyn GtkLook>, width: i32, dark: bool) {
    let open = new_pages(look.clone())
        .id(&format!("cycle-separators-{width}-{dark}"))
        .size(width, HEIGHT)
        .open();
    force_scheme(&open.window, dark);
    let at = format!("{style} {width}px dark={dark}");
    let page = open.page(SectionId::Layouts);
    section_stack(open.window.upcast_ref()).set_visible_child_name(SectionId::Layouts.id());
    settle_until("the page to be allocated", || page.width() > 0);
    let rows: Vec<gtk4::Widget> = descendants(&page)
        .into_iter()
        .filter(|widget| widget.has_css_class("tessera-cycle-row") && widget.is_mapped())
        .collect();
    assert!(rows.len() > 1, "{at}: the cycle holds {} rows", rows.len());
    let lines = crate::support::lines_across(&rows);
    let mut expected = vec![vec![0]; rows.len()];
    expected[0].clear();
    assert_eq!(lines, expected, "{at}: painted separators");
    #[allow(deprecated)]
    let border = |row: &gtk4::Widget| row.style_context().border();
    assert_eq!(
        border(&rows[0]).top(),
        0,
        "{at}: the first row has a rule over it"
    );
    for (place, pair) in rows.windows(2).enumerate() {
        let (above, below) = (border(&pair[0]), border(&pair[1]));
        assert!(
            above.bottom() > 0 || below.top() > 0,
            "{at}: no separator between rows {} and {}",
            place + 1,
            place + 2
        );
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_cycle_rows_are_separated() {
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
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
#[should_panic(expected = "frame wait timed out")]
fn waiting_for_frames_on_an_unmapped_window_fails() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let window = gtk4::Window::new();
        tessera_ui_linux_test_support::gtk::pump_frames(&window, 2);
    });
}
