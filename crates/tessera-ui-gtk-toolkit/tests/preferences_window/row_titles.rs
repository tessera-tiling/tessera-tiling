// SPDX-License-Identifier: GPL-3.0-or-later
//! Every row title of the Shortcuts, Mouse and Layouts pages reads in the size and weight the
//! core declares for a row title, whether a plain row, a shortcut row or a row with a stacked
//! control holds it. In the narrow and the wide window.

use std::rc::Rc;

use crate::support;
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::{PreferencesModel, SectionId};
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::{PreferencesServices, present_preferences_with_services};
use tessera_ui_linux_test_support::gtk::assert_row_titles;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_row_title_reads_in_the_row_title_size_and_weight() {
    gtk4::test_synced(|| {
        let app = support::application("row-titles");
        let model = PreferencesModel::new(&Localizer::with_locale("en"));
        let services =
            PreferencesServices::new(Rc::new(move || model.clone()), Rc::new(|_| Ok(())));
        let window = present_preferences_with_services(&app, &PlainLook, &services);
        window.present();
        let root = window.clone().upcast::<gtk4::Widget>();
        for width in [1120, 430] {
            tessera_ui_gtk_toolkit::preferences::hold_width(&window, width);
            window.set_default_size(width, 780);
            for section in [SectionId::Shortcuts, SectionId::Mouse, SectionId::Layouts] {
                support::section_stack(&root).set_visible_child_name(section.id());
                support::settle_layout();
                let page = support::section_stack(&root)
                    .visible_child()
                    .expect("the section shows its page");
                assert_row_titles(&page, section, &format!("gtk {width}px {}", section.id()));
            }
        }
        window.destroy();
    });
}
