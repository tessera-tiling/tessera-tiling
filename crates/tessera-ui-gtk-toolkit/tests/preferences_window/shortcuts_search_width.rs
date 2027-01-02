// SPDX-License-Identifier: GPL-3.0-or-later
//! The search field of the Shortcuts page fills the content column, as the core declares
//! (`SizeRule::Fill`) and the prototype draws it, in the wide window of the GNOME and Xfce looks.
use std::rc::Rc;

use crate::support;
use gtk4::prelude::*;
use tessera_ui::SectionId;
use tessera_ui_gtk_toolkit::preferences::{GtkLook, PlainLook};
use tessera_ui_linux_test_support::gtk::assert_shortcuts_search_fills_column;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_shortcuts_search_field_fills_the_content_column_at_1120_px() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let looks: [(&str, Rc<dyn GtkLook>); 2] = [
            ("gnome", Rc::new(PlainLook)),
            ("xfce", Rc::new(PlainLook::xfce())),
        ];
        for (style, look) in looks {
            let open = support::new_pages(look)
                .id(&format!("shortcutsSearchWidth.{style}"))
                .size(1120, 780)
                .open();
            support::section_stack(open.window.upcast_ref())
                .set_visible_child_name(SectionId::Shortcuts.id());
            let page = open.page(SectionId::Shortcuts);
            support::settle_until("the page to be allocated", || page.width() > 0);
            support::settle_layout();
            assert_shortcuts_search_fills_column(&page, &format!("{style} 1120px"));
            drop(open);
        }
    });
}
