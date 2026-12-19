// SPDX-License-Identifier: GPL-3.0-or-later
//! Every row title of the Shortcuts, Mouse and Layouts pages reads in the size and weight the
//! core declares for a row title, whether a plain row, a shortcut row or a row with a stacked
//! control holds it. In the narrow and the wide window, light and dark.
use crate::appearance::{HEIGHT, WIDTHS, force_scheme};
use crate::support::{looks, new_pages, section_stack, settle_layout, settle_until};
use tessera_ui_gtk_toolkit::preferences::GtkLook;
use tessera_ui_linux_test_support::gtk::assert_row_titles;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::SectionId;

fn check(style: &str, look: &Rc<dyn GtkLook>, width: i32, dark: bool) {
    let open = new_pages(look.clone())
        .id(&format!("row-titles-{width}-{dark}"))
        .size(width, HEIGHT)
        .open();
    force_scheme(&open.window, dark);
    for section in [SectionId::Shortcuts, SectionId::Mouse, SectionId::Layouts] {
        let page = open.page(section);
        section_stack(open.window.upcast_ref()).set_visible_child_name(section.id());
        settle_until("the page to be allocated", || page.width() > 0);
        settle_layout();
        assert_row_titles(
            &page,
            section,
            &format!("{style} {width}px dark={dark} {}", section.id()),
        );
    }
    drop(open);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_row_title_reads_in_the_row_title_size_and_weight() {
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
