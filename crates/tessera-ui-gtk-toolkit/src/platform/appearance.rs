// SPDX-License-Identifier: GPL-3.0-or-later
//! The platform appearance as GTK names it: the accent of the theme in force and the settings
//! whose change replaces it. The mechanism behind the core's system appearance port
//! ([`tessera_ui::system_appearance`]); the core decides what a change repaints.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;
use tessera_ui::system_appearance::{AppearanceWatch, SystemAppearanceSource};

/// The named colours a GTK theme gives its accent, the first one it defines wins: libadwaita and
/// GTK's own Adwaita name `accent_bg_color`, older and third-party themes only the selection.
const ACCENT_NAMES: [&str; 3] = ["accent_bg_color", "theme_selected_bg_color", "accent_color"];

thread_local! {
    /// The widget whose style context resolves a theme colour: one per thread, never shown.
    static PROBE: RefCell<Option<gtk4::Label>> = const { RefCell::new(None) };
}

/// The accent the GTK theme in force names, as sRGB bytes; `None` off the GTK thread, without a
/// display, or with a theme that names none.
#[must_use]
pub fn theme_accent() -> Option<[u8; 3]> {
    if !gtk4::is_initialized_main_thread() {
        return None;
    }
    gtk4::gdk::Display::default()?;
    let probe =
        PROBE.with_borrow_mut(|probe| probe.get_or_insert_with(gtk4::Label::default).clone());
    // GTK kept no other lookup of a named colour of the theme; the read is the cascade's own.
    #[allow(deprecated)]
    let context = probe.style_context();
    #[allow(deprecated)]
    let rgba = ACCENT_NAMES
        .iter()
        .find_map(|name| context.lookup_color(name))?;
    Some(rgba_bytes(&rgba))
}

/// `rgba` as sRGB bytes; the alpha is dropped.
#[must_use]
pub fn rgba_bytes(rgba: &gtk4::gdk::RGBA) -> [u8; 3] {
    let byte = |channel: f32| (channel * 255.0).round().clamp(0.0, 255.0) as u8;
    [byte(rgba.red()), byte(rgba.green()), byte(rgba.blue())]
}

/// Calls `changed` once the main loop is idle again: GTK reloads the theme from the same notify
/// the watch hears, so the read waits for it.
pub fn after_reload(changed: Rc<dyn Fn()>) -> impl Fn() + Clone + 'static {
    move || {
        let changed = Rc::clone(&changed);
        glib::idle_add_local_once(move || changed());
    }
}

/// The GTK theme as the platform appearance: its accent, announced again when the theme or its
/// dark variant changes in the GTK settings.
///
/// Pattern: Adapter (GTK settings and theme to [`SystemAppearanceSource`]).
#[derive(Clone, Copy, Debug, Default)]
pub struct GtkSystemAppearance;

impl SystemAppearanceSource for GtkSystemAppearance {
    fn accent(&self) -> Option<[u8; 3]> {
        theme_accent()
    }

    fn watch(&self, changed: Rc<dyn Fn()>) -> AppearanceWatch {
        let Some(settings) = gtk4::Settings::default() else {
            return AppearanceWatch::Unsupported;
        };
        let notify = after_reload(changed);
        // The settings live as long as the display; the core stops hearing a source it no
        // longer follows, so the handlers stay connected.
        settings.connect_gtk_theme_name_notify({
            let notify = notify.clone();
            move |_| notify()
        });
        settings.connect_gtk_application_prefer_dark_theme_notify(move |_| notify());
        AppearanceWatch::Watching
    }
}
