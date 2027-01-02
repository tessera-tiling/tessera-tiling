// SPDX-License-Identifier: GPL-3.0-or-later
//! The search field of the Shortcuts page fills the content column, as the core declares
//! (`SizeRule::Fill`) and the prototype draws it. In the narrow and the wide window, light and
//! dark, for the GTK and the libadwaita look.
use crate::appearance::{HEIGHT, WIDTHS, force_scheme};
use crate::support::{looks, new_pages, section_stack, settle_layout, settle_until};
use tessera_ui_linux_test_support::gtk::assert_shortcuts_search_fills_column;

use gtk4::prelude::*;
use tessera_ui::SectionId;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_shortcuts_search_field_fills_the_content_column() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        for (style, look) in looks() {
            for width in WIDTHS {
                for dark in [false, true] {
                    let open = new_pages(look.clone())
                        .id(&format!("shortcuts-search-{width}-{dark}"))
                        .size(width, HEIGHT)
                        .open();
                    force_scheme(&open.window, dark);
                    section_stack(open.window.upcast_ref())
                        .set_visible_child_name(SectionId::Shortcuts.id());
                    let page = open.page(SectionId::Shortcuts);
                    settle_until("the page to be allocated", || page.width() > 0);
                    settle_layout();
                    assert_shortcuts_search_fills_column(
                        &page,
                        &format!("{style} {width}px dark={dark}"),
                    );
                    drop(open);
                }
            }
        }
    });
}
