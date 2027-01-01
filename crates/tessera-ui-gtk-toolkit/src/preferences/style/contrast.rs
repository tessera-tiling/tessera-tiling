// SPDX-License-Identifier: GPL-3.0-or-later
//! The stronger lines and secondary text while the system asks for more contrast: the GTK
//! settings say so, or the provider whose own setting GTK does not carry (libadwaita's style
//! manager). Without the request the provider holds no rules and the stylesheets paint as they are.

use std::cell::{Cell, RefCell};

use gtk4::prelude::*;
use tessera_ui::EnvironmentAppearance;
use tessera_ui_tables::gtk::high_contrast_rules;

use super::GtkEnvironmentAppearance;

/// `gtk-interface-contrast` (GTK 4.20+).
pub(super) const CONTRAST: &str = "gtk-interface-contrast";

thread_local! {
    /// The provider holding the rules, made on first use.
    static STATE: RefCell<Option<gtk4::CssProvider>> = const { RefCell::new(None) };
    /// Whether the look's own style manager asks for more contrast.
    pub(super) static PROVIDER: Cell<bool> = const { Cell::new(false) };
}

/// Loads the rules for the contrast in force into the display's provider.
pub(super) fn sync() {
    let Some(display) = gtk4::gdk::Display::default() else {
        return;
    };
    super::legible_accent::sync();
    super::user_accent::sync();
    let asked = GtkEnvironmentAppearance.prefers_high_contrast();
    STATE.with_borrow_mut(|state| {
        let provider = state.get_or_insert_with(|| {
            let provider = gtk4::CssProvider::new();
            // Above every stylesheet of the window: it names their colours again.
            gtk4::style_context_add_provider_for_display(
                &display,
                &provider,
                gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 3,
            );
            provider
        });
        provider.load_from_string(&if asked {
            high_contrast_rules() + &palette_rules()
        } else {
            String::new()
        });
    });
}

fn palette_rules() -> String {
    use super::legible_accent::{card, theme};
    use tessera_ui::toolkit::names::Color;
    use tessera_ui_tables::gtk::DARK_CLASS;

    [
        (format!(":not(.{DARK_CLASS})"), false),
        (format!(".{DARK_CLASS}"), true),
    ]
    .map(|(scope, dark)| {
        tessera_ui_tables::gtk::accent_rules::contrast_rules(
            &format!("window.{}{scope}", super::WINDOW_CLASS),
            theme(Color::WindowBackground, dark),
            card(dark),
            theme(Color::Text, dark),
            dark,
        )
    })
    .concat()
}

/// Tells the windows that their provider asks for more contrast, or no longer does, for a
/// provider whose setting the GTK settings do not carry.
pub fn set_provider_high_contrast(on: bool) {
    PROVIDER.set(on);
    sync();
}

/// Follows the contrast of the GTK settings: once per thread. The settings live as long as the
/// display, so the listeners stay connected.
pub(super) fn install(settings: &gtk4::Settings) {
    thread_local! {
        static LISTENING: Cell<bool> = const { Cell::new(false) };
    }
    if !LISTENING.replace(true) {
        settings.connect_gtk_theme_name_notify(|_| sync());
        if settings.find_property(CONTRAST).is_some() {
            settings.connect_notify_local(Some(CONTRAST), |_, _| sync());
        }
    }
    sync();
}
