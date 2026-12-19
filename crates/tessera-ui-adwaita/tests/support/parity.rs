// SPDX-License-Identifier: GPL-3.0-or-later
//! The support of the parity binary: the modules it uses, each included once.

#[path = "base.rs"]
mod base;
#[allow(unused_imports)]
pub use base::*;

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
#[path = "pixels.rs"]
mod pixels_;
pub use pixels_::painted_pixels;
#[path = "portal.rs"]
mod portal_;
pub use portal_::NoPortal;
#[path = "windows.rs"]
mod windows_;
pub use windows_::{open_preferences, require_adwaita_display};
#[path = "models.rs"]
mod models_;
pub use models_::{default_model, offered_sections};
#[path = "session_parity.rs"]
pub mod session;
#[path = "warnings.rs"]
pub mod warnings;
