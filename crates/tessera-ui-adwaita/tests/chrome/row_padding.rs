// SPDX-License-Identifier: GPL-3.0-or-later
//! Every list row of every page keeps the core's row padding above and below its title and
//! description, also when the description wraps to a second line. In the narrow and the wide
//! window, light and dark.
use crate::appearance::{HEIGHT, WIDTHS, force_scheme};
use crate::support::{looks, new_pages, section_stack, settle_layout, settle_until};
use tessera_ui_gtk_toolkit::preferences::GtkLook;
use tessera_ui_linux_test_support::gtk::assert_row_padding;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::SectionId;

fn check(style: &str, look: &Rc<dyn GtkLook>, width: i32, dark: bool) {
    let open = new_pages(look.clone())
        .id(&format!("row-padding-{width}-{dark}"))
        .size(width, HEIGHT)
        .open();
    force_scheme(&open.window, dark);
    let mut rows = 0;
    for section in SectionId::all().iter().copied() {
        let case = format!("{style} {width}px dark={dark} {}", section.id());
        let page = open.page(section);
        let stack = section_stack(open.window.upcast_ref());
        stack.set_visible_child_name(section.id());
        let shown = stack.visible_child().expect("the stack shows a page");
        assert!(
            page == shown || page.is_ancestor(&shown),
            "{case}: the page is the shown page or inside it"
        );
        settle_until(&format!("the page of {case} to be allocated"), || {
            page.width() > 0
        });
        settle_layout();
        rows += assert_row_padding(&page, &case);
    }
    drop(open);
    assert!(
        rows > 0,
        "{style} {width}px dark={dark}: the pages show list rows"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_row_keeps_its_padding_around_wrapped_text() {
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
