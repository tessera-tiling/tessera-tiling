// SPDX-License-Identifier: GPL-3.0-or-later
//! System tray and status menu model.
//!
//! This module provides a protocol-neutral model of a tray menu.
//! All labels and layout names route through `tessera-i18n`.

#![forbid(unsafe_code)]

/// Delays between retries after a tray sync fails; also defines five attempts.
pub const RECOVERY_RETRY_DELAYS: [std::time::Duration; 5] = [
    std::time::Duration::from_secs(1),
    std::time::Duration::from_secs(2),
    std::time::Duration::from_secs(4),
    std::time::Duration::from_secs(8),
    std::time::Duration::from_secs(16),
];

#[cfg(test)]
mod recovery_retry_tests {
    use super::RECOVERY_RETRY_DELAYS;
    use std::time::Duration;

    #[test]
    fn retry_schedule_is_bounded_and_backed_off() {
        assert_eq!(
            RECOVERY_RETRY_DELAYS,
            [
                Duration::from_secs(1),
                Duration::from_secs(2),
                Duration::from_secs(4),
                Duration::from_secs(8),
                Duration::from_secs(16),
            ]
        );
        assert_eq!(RECOVERY_RETRY_DELAYS.len(), 5);
    }
}

use std::sync::Arc;
use tessera_i18n::Localizer;

use crate::toolkit::component::Tree;
use crate::toolkit::drawn::DrawnValues;

pub mod app_menu;
mod memory;
mod menu;
mod native;
mod plan;
mod shell_channel;
mod shortcut;

#[cfg(test)]
pub use memory::InMemoryTrayBackend;
pub use memory::UnsupportedTrayBackend;
pub use menu::{
    TRAY_ACTIONS_MIN_COUNT, TrayAction, TrayIcon, TrayLayoutPlace, TrayMenuItem, TrayMenuModel,
    TrayProfiles, layout_message,
};
pub use native::{NativeTrayBackend, NativeTrayHandle, NativeTrayProvider};
pub use plan::{KeyEquivalent, Mark, MenuEntry, PlanKey, key_equivalent, plan_menu};
pub use shell_channel::{ActivationSink, ShellChannelError, ShellIndicatorChannel};
pub use shortcut::{ShortcutPart, TrayShortcut};

/// Callback invoked on the tray service thread whenever a tray menu entry fires.
pub type TrayActionCallback = Arc<dyn Fn(TrayAction) + Send + Sync>;

/// Edge lengths, in pixels, of the tray icon rasters ([`icon_rgba`]).
pub const ICON_SIZES: [u32; 3] = [16, 24, 32];

/// The straight alpha RGBA rasters of `icon`, one per [`ICON_SIZES`] entry
/// (`size * size * 4` bytes each), pre-rendered by `scripts/render/tray-icons.sh`.
///
/// A host that draws pixels converts them to its own channel order.
pub const fn icon_rgba(icon: TrayIcon) -> [&'static [u8]; 3] {
    match icon {
        TrayIcon::Enabled => [
            include_bytes!("../assets/tray-rgba/tessera-tray-16.rgba"),
            include_bytes!("../assets/tray-rgba/tessera-tray-24.rgba"),
            include_bytes!("../assets/tray-rgba/tessera-tray-32.rgba"),
        ],
        TrayIcon::Disabled => [
            include_bytes!("../assets/tray-rgba/tessera-tray-disabled-16.rgba"),
            include_bytes!("../assets/tray-rgba/tessera-tray-disabled-24.rgba"),
            include_bytes!("../assets/tray-rgba/tessera-tray-disabled-32.rgba"),
        ],
    }
}

/// Availability of a platform system tray service.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum TrayAvailability {
    /// The host status bar / system tray service is available and ready for registration.
    #[default]
    Available,
    /// The host status bar / system tray service is absent, unregistered, or permission is denied.
    Unavailable { reason: TrayError },
}

impl TrayAvailability {
    pub fn is_available(&self) -> bool {
        matches!(self, Self::Available)
    }

    pub fn is_unavailable(&self) -> bool {
        matches!(self, Self::Unavailable { .. })
    }

    pub fn reason(&self) -> Option<&TrayError> {
        match self {
            Self::Unavailable { reason } => Some(reason),
            Self::Available => None,
        }
    }
}

/// Trait representing an active system tray instance.
///
/// Every operation the host can refuse reports the refusal: a tray that
/// silently keeps an old menu is worse than one that says it could not be
/// updated.
pub trait TrayHandle: Send + Sync {
    /// Replaces the icon and the menu currently displayed by the tray. `tree` is the menu
    /// ([`tray_menu`](crate::toolkit::tray::tray_menu)); `drawn` supplies the values
    /// used to rasterize its layout thumbnail.
    ///
    /// The host can refuse the update; the refusal is the error, never a discarded result.
    fn update(&self, icon: TrayIcon, tree: &Tree, drawn: &DrawnValues) -> Result<(), TrayError>;

    /// Replaces the localizer used for rendering menu item labels.
    ///
    /// The labels reach the host with the next update, which the host can
    /// refuse; the refusal is the error.
    fn set_localizer(&self, localizer: Arc<Localizer>) -> Result<(), TrayError>;

    /// Shuts down the tray service and removes the icon from the panel or status bar.
    ///
    /// The host can refuse the removal; the refusal is the error.
    fn shutdown(self: Box<Self>) -> Result<(), TrayError>;
}

/// Errors that can occur when spawning or operating a system tray service.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum TrayError {
    /// The tray service is not supported on this platform.
    #[error("{}: {}", self.message_id().as_str(), .0)]
    Unsupported(&'static str),
    /// The system notification area or tray host is not available.
    #[error("{}: {}", self.message_id().as_str(), .0)]
    ServiceUnavailable(TrayFailure),
    /// Failed to spawn the tray service.
    #[error("{}: {}", self.message_id().as_str(), .0)]
    SpawnFailed(TrayFailure),
}

/// The catalog id of the tray cause "the service stopped".
const SERVICE_STOPPED_ID: tessera_i18n::Message =
    tessera_i18n::ids::ERROR_UI_FREEDESKTOP_TRAY_STOPPED;

/// The cause of a tray failure the host or the service reported.
///
/// The adapter names the cause; whichever layer reports it words it in the
/// reader's language. `Display` is the catalog id or the host's own text.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum TrayFailure {
    /// The tray service stopped and can no longer serve the icon.
    #[error("{}", SERVICE_STOPPED_ID.as_str())]
    ServiceStopped,
    /// The host's own description of the failure, kept as a diagnostic value.
    #[error("{0}")]
    Host(String),
}

impl TrayFailure {
    /// Renders the cause in the localizer's locale; a host description is
    /// returned verbatim.
    pub fn text(&self, localizer: &Localizer) -> String {
        match self {
            Self::ServiceStopped => SERVICE_STOPPED_ID.text(localizer),
            Self::Host(description) => description.clone(),
        }
    }
}

impl TrayError {
    /// The catalog id of this failure.
    pub fn message_id(&self) -> tessera_i18n::Message {
        match self {
            Self::Unsupported(_) => tessera_i18n::ids::ERROR_TRAY_UNSUPPORTED,
            Self::ServiceUnavailable(_) => tessera_i18n::ids::ERROR_TRAY_SERVICE_UNAVAILABLE,
            Self::SpawnFailed(_) => tessera_i18n::ids::ERROR_TRAY_SPAWN_FAILED,
        }
    }

    /// Renders the failure in the localizer's locale.
    pub fn text(&self, localizer: &Localizer) -> String {
        let mut args = tessera_i18n::FluentArgs::new();
        match self {
            Self::Unsupported(platform) => args.set("platform", *platform),
            Self::ServiceUnavailable(reason) | Self::SpawnFailed(reason) => {
                args.set("reason", reason.text(localizer))
            }
        }
        localizer.text_with(self.message_id().as_str(), &args)
    }
}

/// Trait for system tray providers.
pub trait TrayProvider: Send + Sync {
    /// Spawns the system tray service with the initial icon, menu tree, drawn values and localizer.
    fn spawn(
        &self,
        icon: TrayIcon,
        tree: &Tree,
        drawn: &DrawnValues,
        localizer: Arc<Localizer>,
        on_action: TrayActionCallback,
    ) -> Result<Box<dyn TrayHandle>, TrayError>;
}

/// A no-op tray handle that ignores updates and shutdown.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct NoopTrayHandle;

impl TrayHandle for NoopTrayHandle {
    fn update(&self, _icon: TrayIcon, _tree: &Tree, _drawn: &DrawnValues) -> Result<(), TrayError> {
        Ok(())
    }
    fn set_localizer(&self, _localizer: Arc<Localizer>) -> Result<(), TrayError> {
        Ok(())
    }
    fn shutdown(self: Box<Self>) -> Result<(), TrayError> {
        Ok(())
    }
}

/// A tray provider that explicitly reports [`TrayError::Unsupported`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct UnsupportedTrayProvider {
    platform: &'static str,
}

impl UnsupportedTrayProvider {
    pub const fn new(platform: &'static str) -> Self {
        Self { platform }
    }
}

impl TrayProvider for UnsupportedTrayProvider {
    fn spawn(
        &self,
        _icon: TrayIcon,
        _tree: &Tree,
        _drawn: &DrawnValues,
        _localizer: Arc<Localizer>,
        _on_action: TrayActionCallback,
    ) -> Result<Box<dyn TrayHandle>, TrayError> {
        Err(TrayError::Unsupported(self.platform))
    }
}

/// Spawns the tray on `offered`, the provider the composition root handed over, and on `own`,
/// the provider's native tray, when none was offered or the offered one declines with
/// [`TrayError::Unsupported`]. Any other error of the offered provider is final: a second
/// icon must never appear next to one that failed halfway.
pub fn spawn_offered_or(
    offered: Option<&dyn TrayProvider>,
    own: &dyn TrayProvider,
    icon: TrayIcon,
    tree: &Tree,
    drawn: &DrawnValues,
    localizer: Arc<Localizer>,
    on_action: TrayActionCallback,
) -> Result<Box<dyn TrayHandle>, TrayError> {
    if let Some(offered) = offered {
        match offered.spawn(
            icon,
            tree,
            drawn,
            Arc::clone(&localizer),
            Arc::clone(&on_action),
        ) {
            Err(TrayError::Unsupported(_)) => {}
            result => return result,
        }
    }
    own.spawn(icon, tree, drawn, localizer, on_action)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod layout_submenu_tests {
    use tessera_core::layout::LayoutId;
    use tessera_i18n::Localizer;

    use super::{TrayMenuItem, TrayMenuModel};
    use crate::toolkit::tray::{tray_items, tray_menu};

    #[test]
    fn the_layout_submenu_keeps_its_single_choice_mark() {
        let localizer = Localizer::with_locale("en");
        let items = tray_items(
            &tray_menu(&TrayMenuModel::new(
                true,
                LayoutId::Grid,
                [LayoutId::Tall, LayoutId::Grid],
            )),
            &localizer,
        );
        let children = items[2].children();
        assert_eq!(
            children
                .iter()
                .map(TrayMenuItem::is_checked)
                .collect::<Vec<_>>(),
            [false, true],
            "the layout in use stays marked"
        );
        assert_eq!(children.len(), 2);
        assert!(children.iter().all(|child| !child.is_separator()));
    }
}
