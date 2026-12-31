// SPDX-License-Identifier: GPL-3.0-or-later
//! The line over the help and the button that restores a page has the room the core declares, in
//! the narrow and the wide window, and the button leaves the line of the help at the width the core
//! declares.
use gtk4::prelude::*;
use tessera_ui::SectionId;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::{Measure, Spacing};
use tessera_ui_linux_test_support::gtk::{assert_restore_foot, assert_restore_foot_limit};
use tessera_ui_tables::adwaita::Libadwaita;

use crate::appearance::HEIGHT;
use crate::support::{
    adwaita_look, libadwaita_or_unrun, new_pages, section_stack, settle_layout, settle_until,
};

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_foot_of_a_page_stands_under_its_line_as_the_core_declares() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        if !libadwaita_or_unrun("the_foot_of_a_page_stands_under_its_line_as_the_core_declares") {
            return;
        }
        let room = Libadwaita.metric(Measure::Hairline) + Libadwaita.spacing(Spacing::FilterRow);
        for (width, one_line) in [(1120, true), (430, false)] {
            let open = new_pages(adwaita_look())
                .id(&format!("adwRestoreFoot{width}"))
                .size(width, HEIGHT)
                .open();
            let page = open.page(SectionId::Application);
            section_stack(open.window.upcast_ref())
                .set_visible_child_name(SectionId::Application.id());
            settle_until("the page to be allocated", || page.width() > 0);
            settle_layout();
            assert_restore_foot(&page, room, one_line, &format!("adwaita {width}px"));
            if !one_line {
                let least = Libadwaita.metric(Measure::FootHelpMinWidth);
                let gap = Libadwaita.spacing(Spacing::PageFoot);
                assert_restore_foot_limit(&open.window, &page, least, gap, "adwaita");
            }
        }
    });
}
