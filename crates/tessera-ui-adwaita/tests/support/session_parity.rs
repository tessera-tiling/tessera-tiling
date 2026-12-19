// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences window a parity test opens in a locale, and the lookups of labels, banner
//! and navigation search.

use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::{PreferencesChange, PreferencesModel};

use super::{adwaita_look, find_widget, open_preferences};

#[path = "application.rs"]
mod application_of;
pub use application_of::application;

/// The sink a window reports its edits to, and the verdict it answers.
pub type OnChange = Rc<dyn Fn(PreferencesChange) -> Result<(), tessera_ui::ChangeFailure>>;

/// Opens the preferences window of `app` in `locale` over the default settings, reporting
/// its edits to `on_change`.
pub fn open(app: &gtk4::Application, locale: &str, on_change: OnChange) -> gtk4::ApplicationWindow {
    let mut model =
        PreferencesModel::from_config(Settings::default(), &Localizer::with_locale(locale));
    // The overlay switches apply only to the overlay channel and the smart margins only to the
    // window margins: a disabled control refuses input by design.
    model.general.notification_style = tessera_settings::NotificationStyle::Hud;
    model.general.window_margins = true;
    open_preferences(app, adwaita_look())
        .model(model)
        .on_change(on_change)
        .open()
}

pub fn is(widget: &gtk4::Widget, type_name: &str) -> bool {
    glib::Type::from_name(type_name).is_some_and(|ty| widget.type_().is_a(ty))
}

pub fn has_label(root: &gtk4::Widget, text: &str) -> bool {
    find_widget(root, &|widget| {
        widget
            .downcast_ref::<gtk4::Label>()
            .is_some_and(|label| label.text().as_str() == text)
    })
    .is_some()
}

pub fn search_entry(root: &gtk4::Widget, localizer: &Localizer) -> gtk4::SearchEntry {
    // The popovers of the choice rows carry their own search entries, so the
    // navigation field is picked by its placeholder.
    let placeholder = localizer.text("ui-nav-search-placeholder");
    find_widget(root, &|widget| {
        widget
            .downcast_ref::<gtk4::SearchEntry>()
            .is_some_and(|entry| {
                entry.widget_name() == "navigation-search"
                    && entry.placeholder_text().as_deref() == Some(placeholder.as_str())
            })
    })
    .expect("the window has the navigation search entry")
    .downcast()
    .unwrap()
}

/// The failure band of the window while it is on screen: the core draws it (a `Level::Failure`
/// note under the title), and the look marks it with its banner class.
pub fn banner(root: &gtk4::Widget) -> Option<gtk4::Widget> {
    find_widget(root, &|widget| {
        (widget.has_css_class("tessera-banner") || widget.has_css_class("tessera-drawn-failure"))
            && widget.is_mapped()
    })
}

/// What the band says, `None` while it is not showing.
pub fn banner_text(root: &gtk4::Widget) -> Option<String> {
    let band = banner(root)?;
    let mut said = Vec::new();
    super::walk(&band, &mut |widget| {
        if let Some(label) = widget.downcast_ref::<gtk4::Label>() {
            said.push(label.text().to_string());
        }
    });
    Some(said.join(" "))
}

/// The retry button of the band.
pub fn banner_retry(root: &gtk4::Widget) -> gtk4::Button {
    let band = banner(root).expect("the band shows");
    find_widget(&band, &|widget| widget.is::<gtk4::Button>())
        .and_downcast()
        .expect("the band has its retry button")
}
