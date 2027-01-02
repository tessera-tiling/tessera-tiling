// SPDX-License-Identifier: GPL-3.0-or-later
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::toolkit::design_values::DesignValues;
use tessera_ui_gtk_toolkit::preferences::PlainLook;

use crate::support::{OpenPreferences, descendants, pump_frames, section_stack};

/// The core pads a row by 10 px above and below its text
/// (`DesignValues::LIST_ROW_PAD_BLOCK`) and draws a hairline above every row but
/// the first of a card. The stylesheet adds no height or padding of its own:
/// the Language row, the first of its card, is its two text lines plus that pad.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn xfce_language_row_height_comes_from_the_core_pad() {
    if !crate::test_env::require_profile(
        "xfce_language_row_height_comes_from_the_core_pad",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let open = OpenPreferences::builder(Rc::new(PlainLook::xfce()))
            .id("settings.idioma")
            .size(1120, 800)
            .open();
        section_stack(open.window.upcast_ref()).set_visible_child_name(SectionId::Application.id());
        pump_frames(&open.window, 6);
        let page = open.page(SectionId::Application);
        let label = descendants(&page)
            .into_iter()
            .find(|w| {
                w.downcast_ref::<gtk4::Label>()
                    .is_some_and(|l| l.text() == "Language")
            })
            .expect("the Language label");
        // A group is one `GtkListBoxRow` holding its card, and the card holds the rows: the
        // Language row is the child of the card's content, two levels under that list row.
        let row = std::iter::successors(label.parent(), |w| w.parent())
            .find(|w| {
                w.parent()
                    .and_then(|content| content.parent())
                    .and_then(|card| card.parent())
                    .is_some_and(|list_row| list_row.is::<gtk4::ListBoxRow>())
            })
            .expect("the label sits in a row of a card");
        let lines: i32 = label
            .parent()
            .expect("the label sits in the text column")
            .height();
        let pitch = row.height();
        assert_eq!(
            pitch,
            lines + 2 * DesignValues::LIST_ROW_PAD_BLOCK as i32,
            "the Language row is its text, and the core pad"
        );
    });
}
