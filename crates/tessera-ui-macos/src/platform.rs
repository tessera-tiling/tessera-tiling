// SPDX-License-Identifier: GPL-3.0-or-later
//! The native entry points of the AppKit provider that no other module owns: the application
//! catalog, the single-instance guard, the fatal alert, the host facts and the notice thumbnail.
//! The run loop, the main menu and the injected faults are `tessera-ui-platform-macos`.

pub(crate) mod host_facts;
#[allow(unsafe_code)]
pub mod thumbnail;

#[cfg(target_os = "macos")]
pub(crate) use tessera_ui_platform_macos::app_menu;
#[cfg(target_os = "macos")]
pub(crate) use tessera_ui_platform_macos::appearance;
pub(crate) use tessera_ui_platform_macos::fault;
pub(crate) use tessera_ui_platform_macos::runloop;

use tessera_ui::SingleInstanceGuard;
use tessera_ui::application::catalog::{ApplicationCatalog, RgbaIcon};
use tessera_ui::toolkit::names::ColorScheme;
#[cfg(target_os = "macos")]
use tessera_ui::{FatalAlert, FatalAlertError};

/// macOS desktop catalog backed by `NSRunningApplication`.
#[derive(Clone, Copy, Debug, Default)]
pub struct AppKitApplicationCatalog;

impl ApplicationCatalog for AppKitApplicationCatalog {
    fn load_icon(&self, _app_id: &str, _size: u32) -> Option<RgbaIcon> {
        None
    }
}

/// Single-instance guard for macOS sessions.
#[derive(Clone, Copy, Debug)]
pub struct MacOsSingleInstanceGuard {
    primary: bool,
}

impl MacOsSingleInstanceGuard {
    /// Records whether this process owns the primary instance lock.
    #[must_use]
    pub const fn new(primary: bool) -> Self {
        Self { primary }
    }
}

impl SingleInstanceGuard for MacOsSingleInstanceGuard {
    fn is_primary(&self) -> bool {
        self.primary
    }
}

/// AppKit fatal alert surface implementing [`FatalAlert`].
#[cfg(target_os = "macos")]
#[derive(Clone, Copy, Debug, Default)]
pub struct AppKitFatalAlert;

#[cfg(target_os = "macos")]
impl FatalAlert for AppKitFatalAlert {
    fn show_fatal_alert(&self, title: &str, message: &str) -> Result<(), FatalAlertError> {
        app_menu::show_fatal_alert(title, message)
    }
}

/// Host macOS appearance and accessibility preferences backed by AppKit / `NSWorkspace`.
#[derive(Clone, Copy, Debug, Default)]
pub struct AppKitEnvironmentAppearance;

impl tessera_ui::toolkit::appearance::EnvironmentAppearance for AppKitEnvironmentAppearance {
    fn color_scheme(&self) -> ColorScheme {
        #[cfg(target_os = "macos")]
        {
            let name = objc2_app_kit::NSAppearance::currentDrawingAppearance()
                .name()
                .to_string();
            tessera_ui::toolkit::appearance::classify_color_scheme(Some(&name), None)
        }
        #[cfg(not(target_os = "macos"))]
        {
            ColorScheme::Light
        }
    }

    fn prefers_reduced_motion(&self) -> bool {
        #[cfg(target_os = "macos")]
        {
            crate::preferences::widgets::motion::reduce_motion()
        }
        #[cfg(not(target_os = "macos"))]
        {
            false
        }
    }

    fn prefers_high_contrast(&self) -> bool {
        #[cfg(target_os = "macos")]
        {
            objc2_app_kit::NSWorkspace::sharedWorkspace()
                .accessibilityDisplayShouldIncreaseContrast()
        }
        #[cfg(not(target_os = "macos"))]
        {
            false
        }
    }
}

#[cfg(test)]
mod platform_contract_tests {
    use super::*;

    #[test]
    fn single_instance_guard_and_catalog_behave_cleanly() {
        let guard = MacOsSingleInstanceGuard::new(true);
        assert!(guard.is_primary());
        let catalog = AppKitApplicationCatalog;
        assert_eq!(catalog.load_icon("com.example.Missing", 32), None);
    }
}
