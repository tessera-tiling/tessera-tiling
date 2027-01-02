// SPDX-License-Identifier: GPL-3.0-or-later
//! The support of the theme binary: the modules it uses, each included once.

#[path = "base.rs"]
mod base;
#[allow(unused_imports)]
pub use base::*;

#[path = "profiles.rs"]
mod profiles_;
#[path = "test_env.rs"]
pub mod test_env;
pub use profiles_::DISPLAY_PROFILES;
pub use tessera_ui_linux_test_support::adwaita::{adwaita_look, libadwaita_or_unrun};
#[path = "looks.rs"]
mod looks_;
pub use looks_::looks;
use tessera_ui_linux_test_support::adwaita::probe;
#[path = "pixels.rs"]
mod pixels_;
pub use pixels_::painted_pixels;
#[path = "portal.rs"]
mod portal_;
pub use portal_::NoPortal;
#[path = "windows.rs"]
mod windows_;
pub use windows_::{open_preferences, require_adwaita_display, window_frame};
#[path = "session_theme.rs"]
pub mod session;
