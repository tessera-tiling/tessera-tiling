// SPDX-License-Identifier: GPL-3.0-or-later
//! The support of the chrome binary: the modules it uses, each included once.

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
#[path = "offered_looks.rs"]
mod offered_looks_;
pub use looks_::looks;
pub use offered_looks_::offered_looks;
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
#[path = "widgets.rs"]
mod widgets_;
pub use widgets_::fold_toggle;
#[path = "windows.rs"]
mod windows_;
pub use windows_::{open_preferences, require_adwaita_display, window_frame};
#[path = "services.rs"]
mod services_;
pub use services_::{WriteLog, open_with_services};
#[path = "pixels.rs"]
mod pixels_;
#[path = "warnings.rs"]
pub mod warnings;
pub use pixels_::painted_pixels;
#[path = "lines.rs"]
mod lines_;
pub use lines_::lines_across;
