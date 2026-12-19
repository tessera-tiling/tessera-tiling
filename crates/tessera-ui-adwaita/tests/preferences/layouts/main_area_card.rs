// SPDX-License-Identifier: GPL-3.0-or-later
//! The saved main-area settings (windows in the main area, main area size) sit inside the
//! card of the selected layout, and not in a group of their own on the
//! page, in both looks.
//!
//! Needs a display: the `x11` live session runs `cargo test -p tessera-ui-adwaita --test layouts_main_area_card`.

use crate::support;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_settings::Settings;
use tessera_ui::{PreferencesChange, PreferencesModel};
use tessera_ui_gtk_toolkit::present_preferences;

use crate::support::{find_named, looks, section_stack, settle, wait_until};

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_main_area_settings_are_inside_the_card_of_the_layout_shown() {
    crate::support::synced(|| {
        gtk4::init().expect("GTK display is available");
        for (style, look) in looks() {
            let model =
                PreferencesModel::from_config(Settings::default(), &crate::support::en_localizer());
            let app = support::application(format!(
                "app.tesseratiling.test.layouts_main_area_card.{style}"
            ));
            let window = present_preferences(
                &app,
                look.as_ref(),
                &model,
                Rc::new(|_: PreferencesChange| {}),
            );
            window.present();
            let stack = section_stack(window.upcast_ref());
            stack.set_visible_child_name("layouts");
            assert!(
                wait_until(|| window.is_active() && stack.is_mapped()),
                "{style}: the layouts section is on screen"
            );
            settle();
            let scope = stack.child_by_name("layouts").expect("the layouts page");
            let gallery = find_named(&scope, "layouts.gallery").expect("the gallery");
            let card = super::detail_card(&gallery);
            for control in ["session.main-pane-count", "session.main-pane-ratio"] {
                let found = find_named(&scope, control).expect("the main area control");
                assert!(
                    found.is_ancestor(&card),
                    "{style}: {control} is inside the card of the layout shown"
                );
            }
            window.destroy();
        }
    });
}
