// SPDX-License-Identifier: GPL-3.0-or-later
//! Every list row of every page keeps the core's row padding above and below its title and
//! description, also when the description wraps to a second line. In the narrow and the wide
//! window.
use std::rc::Rc;

use crate::support;
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::PreferencesModel;
use tessera_ui::SectionId;
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::{PreferencesServices, present_preferences_with_services};
use tessera_ui_linux_test_support::gtk::assert_row_padding;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_row_keeps_its_padding_around_wrapped_text() {
    gtk4::test_synced(|| {
        let app = support::application("row-padding");
        let model = PreferencesModel::new(&Localizer::with_locale("en"));
        let services =
            PreferencesServices::new(Rc::new(move || model.clone()), Rc::new(|_| Ok(())));
        let window = present_preferences_with_services(&app, &PlainLook, &services);
        window.present();
        let root = window.clone().upcast::<gtk4::Widget>();
        for width in [1120, 430] {
            let mut rows = 0;
            tessera_ui_gtk_toolkit::preferences::hold_width(&window, width);
            window.set_default_size(width, 780);
            for section in SectionId::all().iter().copied() {
                support::section_stack(&root).set_visible_child_name(section.id());
                support::settle_layout();
                let page = support::section_stack(&root)
                    .visible_child()
                    .expect("the section shows its page");
                rows += assert_row_padding(&page, &format!("gtk {width}px {}", section.id()));
            }
            assert!(rows > 0, "gtk {width}px: the pages show list rows");
        }
        window.destroy();
    });
}
