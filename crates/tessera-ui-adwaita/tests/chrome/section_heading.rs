// SPDX-License-Identifier: GPL-3.0-or-later
//! Every section heading of a page reads in one bold weight and one size, whether or not the
//! section has a hint under its title or an action beside it; the title of a radio group starts
//! where its options start; the key caps of the order hint run on in its sentence; the
//! descriptions of a page share one size. In the narrow and the wide window, light and dark.
use crate::appearance::{HEIGHT, WIDTHS, force_scheme};
use crate::support::{looks, new_pages, section_stack, settle_layout, settle_until};
use tessera_ui_gtk_toolkit::preferences::GtkLook;
use tessera_ui_linux_test_support::gtk::assert_section_text;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::SectionId;

fn check(style: &str, look: &Rc<dyn GtkLook>, width: i32, dark: bool) {
    let open = new_pages(look.clone())
        .id(&format!("section-heading-{width}-{dark}"))
        .size(width, HEIGHT)
        .open();
    force_scheme(&open.window, dark);
    for section in [SectionId::Rules, SectionId::About] {
        let page = open.page(section);
        section_stack(open.window.upcast_ref()).set_visible_child_name(section.id());
        settle_until("the page to be allocated", || page.width() > 0);
        settle_layout();
        assert_section_text(
            &page,
            section,
            &format!("{style} {width}px dark={dark} {}", section.id()),
        );
    }
    drop(open);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_section_heading_reads_in_one_bold_weight() {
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
