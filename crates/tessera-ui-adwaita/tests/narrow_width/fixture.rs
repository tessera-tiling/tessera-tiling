// SPDX-License-Identifier: GPL-3.0-or-later
//! The one way the narrow-width tests open the preferences window of the libadwaita look.

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::{PreferencesModel, SectionId};
use tessera_ui_gtk_toolkit::configure_application_with_look;
use tessera_ui_gtk_toolkit::preferences::{PreferencesServices, hold_width};

use crate::support::{self, adwaita_look, wait_until};

/// An open preferences window and the application that keeps it alive.
pub struct Opened {
    // Held so the application outlives its window; the leading underscore: nothing reads it.
    pub _app: gtk4::Application,
    pub window: gtk4::ApplicationWindow,
}

/// The preferences window of the libadwaita look in `locale`, on the Application page,
/// presented `width` × `height` px and held at that width (a monitor that narrow), once its
/// surface has reached it. `id` names the test application.
pub fn open_at(id: &str, locale: &str, width: i32, height: i32) -> Opened {
    open_section_at(id, locale, SectionId::Application, width, height)
}

/// As [`open_at`], with the page the window opens on.
pub fn open_section_at(
    id: &str,
    locale: &str,
    section: SectionId,
    width: i32,
    height: i32,
) -> Opened {
    open_with_sections(id, locale, section, width, height, false)
}

pub fn open_with_sections(
    id: &str,
    locale: &str,
    section: SectionId,
    width: i32,
    height: i32,
    fake: bool,
) -> Opened {
    crate::room::require_room(id, width);
    gtk4::init().expect("GTK display is available");
    let localizer = Localizer::with_locale(locale);
    let app = support::application(format!(
        "app.tesseratiling.{id}.{}{width}",
        locale.replace('-', "")
    ));
    let mut model = PreferencesModel::from_config(Settings::default(), &localizer);
    model.active_tab = section;
    let sections = if fake {
        tessera_ui_test_support::test_support::extension::register_fake_extension()
    } else {
        vec![]
    };
    let snapshot = model.clone();
    configure_application_with_look(
        &app,
        adwaita_look(),
        model,
        PreferencesServices::new(Rc::new(move || snapshot.clone()), Rc::new(|_| Ok(())))
            .with_sections(sections),
    );
    app.activate_action("preferences", None);
    assert!(wait_until(|| app.windows().len() == 1));
    let window = app.windows()[0]
        .clone()
        .downcast::<gtk4::ApplicationWindow>()
        .expect("the preferences window is an application window");
    window.set_default_size(width, height);
    hold_width(&window, width);
    window.present();
    assert!(
        wait_until(|| window.width() == width),
        "the window content reaches {width} px, has {}",
        window.width()
    );
    Opened { _app: app, window }
}
