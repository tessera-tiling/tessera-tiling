// SPDX-License-Identifier: GPL-3.0-or-later
//! The support of the preferences_contributed binary: the modules it uses, each included once.

#[path = "profiles.rs"]
mod profiles_;
#[path = "test_env.rs"]
mod test_env;
pub use tessera_ui_linux_test_support::adwaita::{adwaita_look, libadwaita_or_unrun};
pub use tessera_ui_linux_test_support::gtk::synced;

/// Both guards of a libadwaita window test: the display profile, then the libadwaita look.
/// `false` means the test printed its UNRUN line and must return.
pub fn require_adwaita_display(test: &str) -> bool {
    test_env::require_profile(test, profiles_::DISPLAY_PROFILES) && libadwaita_or_unrun(test)
}
