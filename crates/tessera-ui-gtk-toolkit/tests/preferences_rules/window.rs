// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences windows the rule tests open: one over the default model, one over a model of
//! the test's own, both with edits going to `save`.

use std::rc::Rc;

use crate::support::{self, settle};
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::{PreferencesChange, PreferencesModel};
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_gtk_toolkit::{PreferencesServices, present_preferences_with_services};

pub type Save = Rc<dyn Fn(PreferencesChange) -> Result<(), tessera_ui::ChangeFailure>>;

/// A preferences window over the default model whose edits go to `save`, showing `section`.
pub fn section_window(
    id: &str,
    section: &str,
    save: Save,
) -> (gtk4::Application, gtk4::ApplicationWindow) {
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    model_window(id, section, model, save)
}

/// A preferences window over `model` whose edits go to `save`, showing `section`.
pub fn model_window(
    id: &str,
    section: &str,
    model: PreferencesModel,
    save: Save,
) -> (gtk4::Application, gtk4::ApplicationWindow) {
    gtk4::init().expect("GTK display is available");
    let app = support::application(format!(
        "app.tesseratiling.test.preferences_rules.window.{id}"
    ));
    let window = present_preferences_with_services(
        &app,
        &PlainLook,
        &PreferencesServices::new(Rc::new(move || model.clone()), save),
    );
    window.present();
    let root = window.upcast_ref::<gtk4::Widget>();
    support::section_stack(root).set_visible_child_name(section);
    settle();

    (app, window)
}
