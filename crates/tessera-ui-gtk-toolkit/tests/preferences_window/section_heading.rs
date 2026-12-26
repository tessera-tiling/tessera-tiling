// SPDX-License-Identifier: GPL-3.0-or-later
//! The text of the Rules and About pages reads as the core declares it: every section heading in
//! one bold weight and one size, whether or not its section has a hint or an action; the title
//! of the radio group starts where its options start; the key caps of the order hint run on in
//! its sentence; the descriptions of a page share one size. In the narrow and the wide window.

use std::rc::Rc;

use crate::support;
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::{PreferencesModel, SectionId};
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::{PreferencesServices, present_preferences_with_services};
use tessera_ui_linux_test_support::gtk::assert_section_text;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_section_heading_reads_in_one_bold_weight() {
    gtk4::test_synced(|| {
        let app = support::application("section-heading");
        let model = PreferencesModel::new(&Localizer::with_locale("en"));
        let services =
            PreferencesServices::new(Rc::new(move || model.clone()), Rc::new(|_| Ok(())));
        let window = present_preferences_with_services(&app, &PlainLook, &services);
        window.present();
        let root = window.clone().upcast::<gtk4::Widget>();
        for width in [1120, 430] {
            tessera_ui_gtk_toolkit::preferences::hold_width(&window, width);
            window.set_default_size(width, 780);
            for section in [SectionId::Rules, SectionId::About] {
                support::section_stack(&root).set_visible_child_name(section.id());
                support::settle_layout();
                let page = support::section_stack(&root)
                    .visible_child()
                    .expect("the section shows its page");
                assert_section_text(&page, section, &format!("gtk {width}px {}", section.id()));
            }
        }
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn page_changes_follow_motion_while_the_window_is_open() {
    gtk4::test_synced(|| {
        use tessera_ui_gtk_toolkit::preferences::pictures::picture::are_animations_enabled;
        let app = support::application("page-motion");
        let model = PreferencesModel::new(&Localizer::with_locale("en"));
        let services =
            PreferencesServices::new(Rc::new(move || model.clone()), Rc::new(|_| Ok(())));
        let window = present_preferences_with_services(&app, &PlainLook, &services);
        window.present();
        let stack = support::section_stack(window.upcast_ref());
        let settings = gtk4::Settings::default().expect("display settings");
        let original = settings.is_gtk_enable_animations();
        let observations = [false, true, false].map(|enabled| {
            settings.set_gtk_enable_animations(enabled);
            (stack.transition_duration() > 0, are_animations_enabled())
        });
        settings.set_gtk_enable_animations(original);
        window.close();
        for (animated, allowed) in observations {
            assert_eq!(animated, allowed);
        }
    });
}
