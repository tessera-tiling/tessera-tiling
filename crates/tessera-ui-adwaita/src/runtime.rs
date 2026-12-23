// SPDX-License-Identifier: GPL-3.0-or-later
//! The libadwaita runtime of the application: libadwaita initialized for the display, and its
//! colour scheme kept in step with the saved choice.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::system_appearance::follow_system_appearance;

use crate::error::NativeError;
use crate::platform::appearance::AdwSystemAppearance;
use crate::platform::color_scheme::{self, ColorScheme, ColorSchemeSource};
use crate::platform::loader::Adw;

/// Initializes libadwaita for the application and keeps its colour scheme in step
/// with the saved `choice`. A forced scheme overrides the portal; the system choice
/// keeps the portal in control, or uses the local GTK scheme when the portal has no
/// preference. The local scheme is read before `adw_init` replaces the theme.
///
/// # Errors
///
/// libadwaita did not initialize, or the colour scheme could not be applied.
pub fn start(
    adw: &Adw,
    choice: SchemeChoice,
    source: &dyn ColorSchemeSource,
) -> Result<(), NativeError> {
    let system = system_nick(source);
    adw.init()?;
    let manager = adw.style_manager()?;
    apply_nick(&manager, scheme_nick(choice, system))?;
    // The core follows the style manager's accent from the start: every change repaints through
    // its accent listeners.
    follow_system_appearance(Rc::new(AdwSystemAppearance::new(adw.clone())));
    LIVE.with(|live| {
        let first = live.borrow().is_none();
        *live.borrow_mut() = Some(Live {
            adw: adw.clone(),
            system,
        });
        if first {
            tessera_ui::plugin::connect_scheme_changed(follow);
            follow_contrast(&manager);
        }
    });
    Ok(())
}

/// Tells the GTK surfaces whether the style manager asks for more contrast, now and at each
/// change: a notice opens without a window that follows it. The manager lives as long as the
/// display, so the handler stays connected.
fn follow_contrast(manager: &glib::Object) {
    let tell = |manager: &glib::Object| {
        tessera_ui_gtk_toolkit::preferences::set_provider_high_contrast(
            manager.property::<bool>("high-contrast"),
        );
    };
    tell(manager);
    manager.connect_notify_local(Some("high-contrast"), move |manager, _| tell(manager));
}

/// The libadwaita this thread follows, set by [`start`]. The one scheme listener reads it, so
/// a repeated start replaces it instead of stacking another listener.
#[derive(Clone)]
struct Live {
    adw: Adw,
    system: &'static str,
}

thread_local! {
    static LIVE: RefCell<Option<Live>> = const { RefCell::new(None) };
}

/// Applies `chosen` to the libadwaita this thread follows; a failed write keeps the last scheme.
fn follow(chosen: SchemeChoice) {
    let Some(live) = LIVE.with(|live| live.borrow().clone()) else {
        return;
    };
    if let Ok(manager) = live.adw.style_manager() {
        let _ = apply_nick(&manager, scheme_nick(chosen, live.system));
    }
}

/// The nick the system choice resolves to: `default` keeps the portal in control,
/// otherwise the local GTK scheme is forced.
fn system_nick(source: &dyn ColorSchemeSource) -> &'static str {
    if source.portal().is_some() {
        return "default";
    }
    match color_scheme::local_from(source) {
        ColorScheme::Dark => "force-dark",
        ColorScheme::Light => "default",
    }
}

fn scheme_nick(choice: SchemeChoice, system: &'static str) -> &'static str {
    match choice {
        SchemeChoice::Light => "force-light",
        SchemeChoice::Dark => "force-dark",
        SchemeChoice::System => system,
    }
}

fn apply_nick(manager: &glib::Object, nick: &'static str) -> Result<(), NativeError> {
    let value_type = manager
        .find_property("color-scheme")
        .ok_or(NativeError::NoColorScheme)?
        .value_type();
    let value = glib::EnumClass::with_type(value_type)
        .and_then(|class| class.to_value_by_nick(nick))
        .ok_or(NativeError::NoColorSchemeValue(nick))?;
    manager.set_property_from_value("color-scheme", &value);
    Ok(())
}

#[cfg(test)]
mod tests;
