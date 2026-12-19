// SPDX-License-Identifier: GPL-3.0-or-later
//! The support of the preferences_adaptive_width binary: the modules it uses, each included once.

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
