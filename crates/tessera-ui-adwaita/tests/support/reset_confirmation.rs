// SPDX-License-Identifier: GPL-3.0-or-later
//! The support of the reset_layouts_confirmation binary: the modules it uses, each included once.

#[path = "base.rs"]
mod base;
#[allow(unused_imports)]
pub use base::*;

#[path = "looks.rs"]
mod looks_;
pub use looks_::looks;
use tessera_ui_linux_test_support::adwaita::probe;
#[path = "profiles.rs"]
mod profiles_;
pub use profiles_::DISPLAY_PROFILES;
#[path = "each_look.rs"]
mod each_look_;
#[path = "test_env.rs"]
pub mod test_env;
pub use each_look_::each_look;
#[path = "en.rs"]
mod en_;
pub use en_::en;
#[path = "en_localizer.rs"]
mod en_localizer_;
pub use en_localizer_::en_localizer;
