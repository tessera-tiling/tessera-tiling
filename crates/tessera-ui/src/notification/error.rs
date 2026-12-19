// SPDX-License-Identifier: GPL-3.0-or-later
//! The typed failures of a notification delivery.

use tessera_i18n::Localizer;

/// Errors that can occur when attempting to deliver a notification.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum NotificationError {
    /// System notifications are unavailable.
    #[error("{}", self.message_id().as_str())]
    UnsupportedPlatform,
    /// HUD overlay window is not initialized or unavailable.
    #[error("{}", self.message_id().as_str())]
    HudUnavailable,
    /// The delivery mechanism failed.
    #[error("{}: {}", self.message_id().as_str(), .0)]
    DeliveryFailed(String),
    /// The user refused notifications for Tessera or disabled them.
    #[error("{}", self.message_id().as_str())]
    PermissionDenied,
    /// The user has not decided yet; the first notice raises the prompt.
    #[error("{}", self.message_id().as_str())]
    PermissionPending,
    /// The current process context does not support system notifications.
    #[error("{}", self.message_id().as_str())]
    NoAppBundle,
    /// The delivery mechanism did not answer the most recent request.
    #[error("{}", self.message_id().as_str())]
    ServerSilent,
}

impl NotificationError {
    /// The catalog id of this failure.
    pub fn message_id(&self) -> tessera_i18n::Message {
        match self {
            Self::UnsupportedPlatform => tessera_i18n::ids::ERROR_NOTIFICATION_UNSUPPORTED_PLATFORM,
            Self::HudUnavailable => tessera_i18n::ids::ERROR_NOTIFICATION_HUD_UNAVAILABLE,
            Self::DeliveryFailed(_) => tessera_i18n::ids::ERROR_NOTIFICATION_DELIVERY_FAILED,
            Self::PermissionDenied => tessera_i18n::ids::ERROR_NOTIFICATION_PERMISSION_DENIED,
            Self::PermissionPending => tessera_i18n::ids::ERROR_NOTIFICATION_PERMISSION_PENDING,
            Self::NoAppBundle => tessera_i18n::ids::ERROR_NOTIFICATION_NO_APP_BUNDLE,
            Self::ServerSilent => tessera_i18n::ids::ERROR_NOTIFICATION_SERVER_SILENT,
        }
    }

    /// Renders the failure in the localizer's locale.
    pub fn text(&self, localizer: &Localizer) -> String {
        match self {
            Self::DeliveryFailed(reason) => {
                let mut args = tessera_i18n::FluentArgs::new();
                args.set("reason", reason.clone());
                localizer.text_with(self.message_id().as_str(), &args)
            }
            _ => localizer.text(self.message_id().as_str()),
        }
    }

    /// The user or the system refused the notice (no permission, no app
    /// bundle): a state the user can act on, unlike a transport failure.
    pub fn is_refusal(&self) -> bool {
        matches!(
            self,
            Self::PermissionDenied | Self::PermissionPending | Self::NoAppBundle
        )
    }
}
