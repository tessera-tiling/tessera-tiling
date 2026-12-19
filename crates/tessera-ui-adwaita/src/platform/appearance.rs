// SPDX-License-Identifier: GPL-3.0-or-later
//! The platform appearance as libadwaita names it: the accent of `AdwStyleManager`
//! (`accent-color-rgba`, libadwaita 1.6 and later) announced by `notify::accent-color`, over the
//! GTK theme's accent and settings. The mechanism behind the core's system appearance port
//! ([`tessera_ui::system_appearance`]); the core decides what a change repaints.

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::system_appearance::{AppearanceWatch, SystemAppearanceSource};
use tessera_ui_gtk_toolkit::GtkSystemAppearance;
use tessera_ui_gtk_toolkit::platform::{after_reload, rgba_bytes};

use super::loader::Adw;

/// The accent the style manager holds, as a colour.
const ACCENT_RGBA: &str = "accent-color-rgba";
/// The accent the style manager holds, as the choice of the system: notified on each change.
const ACCENT: &str = "accent-color";

/// The libadwaita style manager as the platform appearance; a library older than the system
/// accent keeps the GTK theme's.
///
/// Pattern: Adapter (`AdwStyleManager` to [`SystemAppearanceSource`]), Decorator over
/// [`GtkSystemAppearance`].
#[derive(Clone)]
pub struct AdwSystemAppearance {
    adw: Adw,
}

impl AdwSystemAppearance {
    /// The appearance of the style manager of `adw`, which is initialized.
    #[must_use]
    pub fn new(adw: Adw) -> Self {
        Self { adw }
    }

    fn manager(&self) -> Option<gtk4::glib::Object> {
        self.adw.style_manager().ok()
    }
}

impl SystemAppearanceSource for AdwSystemAppearance {
    fn accent(&self) -> Option<[u8; 3]> {
        self.manager()
            .filter(|manager| manager.find_property(ACCENT_RGBA).is_some())
            .map(|manager| rgba_bytes(&manager.property::<gtk4::gdk::RGBA>(ACCENT_RGBA)))
            .or_else(|| GtkSystemAppearance.accent())
    }

    fn watch(&self, changed: Rc<dyn Fn()>) -> AppearanceWatch {
        let theme = GtkSystemAppearance.watch(Rc::clone(&changed));
        let Some(manager) = self
            .manager()
            .filter(|manager| manager.find_property(ACCENT).is_some())
        else {
            return theme;
        };
        let notify = after_reload(changed);
        // The style manager lives as long as the display; the core stops hearing a source it no
        // longer follows, so the handler stays connected.
        manager.connect_notify_local(Some(ACCENT), move |_, _| notify());
        AppearanceWatch::Watching
    }
}
