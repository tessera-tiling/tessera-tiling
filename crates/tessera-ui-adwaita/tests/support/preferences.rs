// SPDX-License-Identifier: GPL-3.0-or-later
//! The support of the preferences binary: the modules it uses, each included once.

#[path = "base.rs"]
mod base;
#[allow(unused_imports)]
pub use base::*;

#[path = "widgets.rs"]
mod widgets_;
pub use widgets_::fold_toggle;

use gtk4::prelude::*;

#[path = "offered_looks.rs"]
mod offered_looks_;
pub use offered_looks_::offered_looks;

/// Types `text` in the number field `field` and confirms it as the reader would: Enter is
/// `activate` on an entry, and the spin button of an `AdwSpinRow` parses on `update`.
pub fn confirm_number(field: &gtk4::Widget, text: &str) {
    match field.downcast_ref::<gtk4::Editable>() {
        Some(editable) => editable.set_text(text),
        None => find_typed::<gtk4::SpinButton>(field)
            .expect("a number row holds an editable")
            .set_text(text),
    }
    if let Some(entry) = field.downcast_ref::<gtk4::Entry>() {
        entry.emit_activate();
    } else if let Some(spin) = find_typed::<gtk4::SpinButton>(field) {
        spin.update();
    } else {
        field.emit_by_name::<()>("entry-activated", &[]);
    }
    // Another window's frame clock can keep the shared context busy under a loaded run: drain what
    // is pending within a bound and let the caller assert what the confirmation changed.
    wait_until(|| !gtk4::glib::MainContext::default().pending());
}

#[path = "profiles.rs"]
mod profiles_;
#[path = "test_env.rs"]
pub mod test_env;
pub use profiles_::DISPLAY_PROFILES;
pub use tessera_ui_linux_test_support::adwaita::libadwaita_or_unrun;
#[path = "looks.rs"]
mod looks_;
pub use looks_::looks;
pub use tessera_ui_linux_test_support::adwaita::adwaita_look;
use tessera_ui_linux_test_support::adwaita::probe;
#[path = "en.rs"]
mod en_;
pub use en_::en;
#[path = "en_localizer.rs"]
mod en_localizer_;
pub use en_localizer_::en_localizer;
#[path = "en_with.rs"]
mod en_with_;
pub use en_with_::en_with;
#[path = "pixels.rs"]
mod pixels_;
pub use pixels_::painted_pixels;
#[path = "lines.rs"]
mod lines_;
pub use lines_::lines_across;
#[path = "windows.rs"]
mod windows_;
pub use windows_::{open_preferences, require_adwaita_display, window_frame};
#[path = "models.rs"]
mod models_;
pub use models_::{default_model, offered_sections};
#[path = "prefs_only.rs"]
mod prefs_only_;
pub use prefs_only_::{for_each_look_locale, open_on_section, show_section};
#[path = "services.rs"]
mod services_;
pub use services_::{WriteLog, open_with_services};
