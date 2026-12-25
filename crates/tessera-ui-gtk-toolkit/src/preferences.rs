// SPDX-License-Identifier: GPL-3.0-or-later
//! The GTK preferences window.
//!
//! The window renders the neutral model of `tessera_ui::preferences` and
//! reports every accepted edit as a [`PreferencesChange`]. Its parts live in
//! the submodules: the window and its wiring (`window`), its look and frame
//! ([`GtkLook`], [`WindowChrome`]), the lateral
//! navigation shell, the window that hosts the controller of the core and its pages
//! (`window`), the row factory of each look ([`widgets`]), and the Cairo layout preview ([`pictures`]).
//!
//! The modules below name the model types as `super::…` and
//! `crate::preferences::…`, the paths they had before the window left the
//! neutral crate; the glob import of the neutral module is what keeps those
//! paths valid. It is private: this crate re-exports only its own items.

pub mod pictures;
pub mod widgets;

mod chrome;
mod sheet;
pub(crate) use sheet::work_area;
pub use sheet::{NativeDialog, UnsupportedDialog};
pub mod navigation;
pub use navigation::NavigationShell;
mod launcher;
mod welcome;
pub(crate) use launcher::PreferencesLauncher;
#[doc(hidden)]
pub mod style;
pub use style::{
    GtkEnvironmentAppearance, GtkThemePalette, install_user_accent, set_provider_dark,
    set_provider_high_contrast, use_system_accent,
};
#[cfg(test)]
mod test_support;
#[cfg(test)]
pub(crate) use test_support::{display_available, pump_until};
mod toast;
mod window;

#[allow(unused_imports)]
use tessera_ui::preferences::*;

pub use chrome::{
    ChromeParts, ChromeWindow, DialogHost, Fitter, GtkLook, HeaderEnd, LookFactory, Observer,
    PageFrame, PlainLook, SIDEBAR_WIDTH, TilingState, TreeRealizer, WindowChrome,
    connect_section_selector, focus_section_row, hold_width, present_window,
};
pub use window::{
    AREAS_ROOT_NAME, BARE_END_CLASS, CONSENT_DIALOG_NAME, NativeWindow, PreferencesServices,
    bare_page, present_preferences, present_preferences_with_services, press_escape, show_section,
    starts_search,
};
