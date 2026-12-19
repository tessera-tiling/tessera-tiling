// SPDX-License-Identifier: GPL-3.0-or-later
//! The support of the preferences_tab_pages_release binary: the modules it uses, each included once.

#[path = "base.rs"]
mod base;
#[allow(unused_imports)]
pub use base::*;

#[path = "looks.rs"]
mod looks_;
pub use looks_::looks;
use tessera_ui_linux_test_support::adwaita::probe;
#[path = "en_localizer.rs"]
mod en_localizer_;
pub use en_localizer_::en_localizer;
