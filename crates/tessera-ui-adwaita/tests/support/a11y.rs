// SPDX-License-Identifier: GPL-3.0-or-later
//! The support of the a11y binary: the modules it uses, each included once.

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
#[path = "each_look.rs"]
mod each_look_;
pub use each_look_::each_look;
#[path = "en.rs"]
mod en_;
pub use en_::en;
#[path = "en_localizer.rs"]
mod en_localizer_;
pub use en_localizer_::en_localizer;
#[path = "en_with.rs"]
mod en_with_;
pub use en_with_::en_with;
