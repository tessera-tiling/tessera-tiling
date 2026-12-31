// SPDX-License-Identifier: GPL-3.0-or-later
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::toolkit::layout::TranslationTable;
use tessera_ui::toolkit::names::Measure;
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_tables::gtk::XfceGreybird;

use crate::support::{OpenPreferences, descendants, pump_frames, section_stack};

/// The text of a spin button shows the whole number: the field leaves the text the room its
/// digits take, whatever the buttons beside it take of the box, and the box keeps its width.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn xfce_spin_button_shows_its_whole_value() {
    if !crate::test_env::require_profile(
        "xfce_spin_button_shows_its_whole_value",
        &["x11-bare", "x11", "all"],
    ) {
        return;
    }
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let open = OpenPreferences::builder(Rc::new(PlainLook::xfce()))
            .id("settings.spin")
            .size(1120, 780)
            .open();
        section_stack(open.window.upcast_ref()).set_visible_child_name(SectionId::Spacing.id());
        pump_frames(&open.window, 6);
        let page = open.page(SectionId::Spacing);
        let spin = descendants(&page)
            .into_iter()
            .find_map(|w| w.downcast::<gtk4::SpinButton>().ok())
            .expect("the margin size spin button");
        let text = spin
            .first_child()
            .and_downcast::<gtk4::Text>()
            .expect("the text of the spin button");
        let digits = spin.create_pango_layout(Some("5000"));
        let (wanted, _) = digits.pixel_size();
        assert!(
            text.width() >= wanted,
            "the text is {}px wide, its digits take {wanted}px",
            text.width()
        );
        // `width()` leaves out the border; the width of the core is the border box.
        let drawn = spin
            .compute_bounds(&spin)
            .expect("the box is drawn")
            .width();
        assert_eq!(
            drawn.round() as u32,
            XfceGreybird.metric(Measure::NumberBoxWidth),
            "the box has the width of the table"
        );
    });
}
