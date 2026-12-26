// SPDX-License-Identifier: GPL-3.0-or-later
//! The Accent color and "Show notices in" rows of the Application page read as the rows beside
//! them: their titles in the row title size, weight and inset, said once, and the colour swatch
//! as wide as the core's swatch width. In the narrow and the wide window, light and dark.
use crate::appearance::{HEIGHT, WIDTHS, force_scheme};
use crate::support::{looks, new_pages, section_stack, settle_layout, settle_until};
use tessera_ui_linux_test_support::gtk::accent_row_divergences;

use gtk4::prelude::*;
use tessera_ui::SectionId;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_accent_row_reads_as_the_rows_beside_it() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        let mut failed = Vec::new();
        for (style, look) in looks() {
            for width in WIDTHS {
                for dark in [false, true] {
                    let open = new_pages(look.clone())
                        .id(&format!("accent-row-{width}-{dark}"))
                        .size(width, HEIGHT)
                        .open();
                    force_scheme(&open.window, dark);
                    let section = SectionId::Application;
                    let page = open.page(section);
                    section_stack(open.window.upcast_ref()).set_visible_child_name(section.id());
                    settle_until("the page to be allocated", || page.width() > 0);
                    settle_layout();
                    failed.extend(
                        accent_row_divergences(&page)
                            .into_iter()
                            .map(|wrong| format!("{style} {width}px dark={dark}: {wrong}")),
                    );
                    drop(open);
                }
            }
        }
        assert!(
            failed.is_empty(),
            "the rows read otherwise:\n{}",
            failed.join("\n")
        );
    });
}
