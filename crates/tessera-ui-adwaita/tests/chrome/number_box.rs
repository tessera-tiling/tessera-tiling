// SPDX-License-Identifier: GPL-3.0-or-later
//! The box of a number that is no row of its own shows four digits whole, in each look.

use crate::support::{
    DISPLAY_PROFILES, OpenPreferences, find_present, looks, section_stack, settle_until, test_env,
};
use gtk4::prelude::*;
use tessera_ui::preferences::navigation::SectionId;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_plain_number_box_shows_four_digits_whole() {
    if !test_env::require_profile(
        "a_plain_number_box_shows_four_digits_whole",
        DISPLAY_PROFILES,
    ) {
        return;
    }
    crate::support::synced(|| {
        for (style, look) in looks() {
            let open = OpenPreferences::builder(look)
                .id(&format!("number-box.{style}"))
                .model(|model| model.active_tab = SectionId::Layouts)
                .open();
            let root: gtk4::Widget = open.window.clone().upcast();
            section_stack(&root).set_visible_child_name(SectionId::Layouts.id());
            let text = find_present(&root, "layouts.resize-interval")
                .and_downcast::<gtk4::SpinButton>()
                .expect("the resize step is a plain number box")
                .first_child()
                .and_downcast::<gtk4::Text>()
                .expect("the text of the box");
            settle_until("the box is drawn", || text.width() > 0);
            let (wanted, _) = text.create_pango_layout(Some("4096")).pixel_size();
            assert!(
                text.width() >= wanted,
                "{style}: the text has {} px, its digits take {wanted} px",
                text.width()
            );
        }
    });
}
