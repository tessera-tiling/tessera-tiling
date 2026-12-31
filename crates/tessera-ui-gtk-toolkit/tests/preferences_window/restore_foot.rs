// SPDX-License-Identifier: GPL-3.0-or-later
//! The line over the help and the button that restores a page has the room the core declares, and
//! the button leaves the line of the help at the width the core declares.
use std::rc::Rc;

use crate::support;
use gtk4::prelude::*;
use tessera_ui::SectionId;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::{Measure, Spacing};
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_tables::gtk::GnomeHig;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_foot_of_a_page_stands_under_its_line_as_the_core_declares() {
    gtk4::test_synced(|| {
        let room = GnomeHig.metric(Measure::Hairline) + GnomeHig.spacing(Spacing::FilterRow);
        for (width, one_line) in [(1120, true), (430, false)] {
            let open = support::new_pages(Rc::new(PlainLook))
                .id(&format!("gtkRestoreFoot{width}"))
                .size(width, 780)
                .open();
            let stack = support::section_stack(open.window.upcast_ref());
            stack.set_visible_child_name(SectionId::Application.id());
            support::settle_layout();
            let page = stack.visible_child().expect("the section shows its page");
            support::assert_restore_foot(&page, room, one_line, &format!("gtk {width}px"));
            if !one_line {
                let least = GnomeHig.metric(Measure::FootHelpMinWidth);
                let gap = GnomeHig.spacing(Spacing::PageFoot);
                support::assert_restore_foot_limit(&open.window, &page, least, gap, "gtk");
            }
            open.window.close();
        }
    });
}
