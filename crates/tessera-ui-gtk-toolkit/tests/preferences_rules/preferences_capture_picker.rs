// SPDX-License-Identifier: GPL-3.0-or-later
//! The state the capture preview shows for the rule editor sheet: the sheet offers "Clicar numa
//! janela" while the session can pick, and pressing it starts one pick.
//!
//! the `x11` live session runs `cargo test -p tessera-ui-gtk --test preferences_rules preferences_capture_picker::`.

use crate::support;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::{PreferencesServices, present_preferences_with_services};

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_editor_offers_the_pick_by_click_and_pressing_it_starts_one() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display");
        let picker = Rc::new(support::ScriptedPicker::default());
        let app = support::application("app.tesseratiling.test.capture_picker");
        let services = PreferencesServices::new(
            Rc::new(|| PreferencesModel::new(&Localizer::with_locale("en"))),
            Rc::new(|_| Ok(())),
        )
        .with_click_picker(picker.clone());
        let window = present_preferences_with_services(&app, &PlainLook, &services);
        window.present();
        let root = window.upcast_ref::<gtk4::Widget>();
        support::section_stack(root).set_visible_child_name("rules");
        support::settle();
        support::named::<gtk4::Button>(root, &support::rules_node(&["new"])).emit_clicked();
        support::settle();
        let editor = support::find_named_or_in_dialogs(root, "rules.editor")
            .filter(|sheet| sheet.is_mapped())
            .expect("the editor opens");
        let text = Localizer::with_locale("en").text("ui-button-pick-by-click");
        let pick = support::find_widget(&editor, &|widget| {
            widget.downcast_ref::<gtk4::Button>().is_some_and(|button| {
                support::button_label(button).as_deref() == Some(text.as_str())
            })
        })
        .and_downcast::<gtk4::Button>()
        .expect("the editor offers the pick by click");
        pick.emit_clicked();
        support::settle();
        assert_eq!(picker.begun.get(), 1, "pressing it starts one pick");
    });
}
