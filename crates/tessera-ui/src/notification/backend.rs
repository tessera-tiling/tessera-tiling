// SPDX-License-Identifier: GPL-3.0-or-later
//! Native notification backends and the provider that delivers through one.

use super::{NotificationError, NotificationStrategy};
use crate::hud::HudNotice;
use crate::toolkit::component::Tree;
use crate::toolkit::tray::notification_of;
#[cfg(test)]
use crate::toolkit::tray::notification_text;
use tessera_i18n::Localizer;

/// Availability of a platform notification service.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum NotificationAvailability {
    /// Notification service is active and ready for delivery.
    #[default]
    Available,
    /// Notification service is unavailable or permission was refused.
    Unavailable { reason: NotificationError },
}

impl NotificationAvailability {
    pub fn is_available(&self) -> bool {
        matches!(self, Self::Available)
    }

    pub fn is_unavailable(&self) -> bool {
        matches!(self, Self::Unavailable { .. })
    }

    pub fn reason(&self) -> Option<&NotificationError> {
        match self {
            Self::Unavailable { reason } => Some(reason),
            Self::Available => None,
        }
    }
}

/// What the user has allowed Tessera to do with system notifications.
///
/// A closed set of states the Application page matches.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum NotificationAccess {
    /// The session asks nothing of the user or this process cannot ask; the
    /// Application page shows no status.
    #[default]
    NotApplicable,
    /// Banners are allowed.
    Granted,
    /// The system has not asked yet.
    NotDetermined,
    /// The user refused notifications for Tessera.
    Denied,
    /// Notifications are allowed but alerts (banners) are off.
    AlertsOff,
}

impl NotificationAccess {
    /// The catalog id of the status line, or `None` when there is nothing to say.
    pub const fn status_message_id(self) -> Option<tessera_i18n::Message> {
        match self {
            Self::NotApplicable => None,
            Self::Granted => Some(tessera_i18n::ids::UI_NOTIFICATION_ACCESS_GRANTED),
            Self::NotDetermined => Some(tessera_i18n::ids::UI_NOTIFICATION_ACCESS_NOT_DETERMINED),
            Self::Denied => Some(tessera_i18n::ids::UI_NOTIFICATION_ACCESS_DENIED),
            Self::AlertsOff => Some(tessera_i18n::ids::UI_NOTIFICATION_ACCESS_ALERTS_OFF),
        }
    }

    /// Whether a system notification would be shown right now.
    pub const fn blocks_delivery(self) -> bool {
        matches!(self, Self::Denied | Self::AlertsOff)
    }

    /// What a post does for this access: the visibility policy of a notice, as a core
    /// value, so a backend keeps no policy of its own.
    ///
    /// Defaults and transitions: the default access ([`Self::NotApplicable`], the
    /// platform that asks nothing) posts, because a failed add reports its own error;
    /// [`Self::NotDetermined`] asks the user first and
    /// [`NotificationGate::after_prompt`] turns their answer into a post or a refusal;
    /// [`Self::Denied`] and [`Self::AlertsOff`] refuse whatever happens next, so
    /// nobody sees the notice and the notifier shows the HUD instead.
    pub const fn gate(self) -> NotificationGate {
        match self {
            Self::Denied | Self::AlertsOff => {
                NotificationGate::Refuse(NotificationError::PermissionDenied)
            }
            Self::NotDetermined => NotificationGate::Prompt,
            Self::Granted | Self::NotApplicable => NotificationGate::Post,
        }
    }
}

/// What a post does for an [`NotificationAccess`]: the visibility policy of a notice
/// as the actions it names, with the transitions it declares.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum NotificationGate {
    /// Hand the request to the native notification service: the notice is visible there.
    Post,
    /// Ask the user first; the notice is posted only when they allow it.
    Prompt,
    /// Do not post: nobody sees the notice, and the notifier shows the HUD instead.
    Refuse(NotificationError),
}

impl NotificationGate {
    /// The gate after the user answers a [`Prompt`](Self::Prompt), the transition the
    /// prompt starts: an allowed answer posts, a refused one refuses with
    /// [`NotificationError::PermissionDenied`]. A gate that is not a prompt is
    /// unchanged: only a prompt has an answer.
    pub fn after_prompt(self, allowed: bool) -> Self {
        match self {
            Self::Prompt => {
                if allowed {
                    Self::Post
                } else {
                    Self::Refuse(NotificationError::PermissionDenied)
                }
            }
            gate => gate,
        }
    }
}

/// Interface to a platform's native notification service.
///
/// The trait asks for no `Send` or `Sync`: a peer a [`ToolkitFactory`] creates from a node may
/// stay on the thread that owns its window. [`NativeNotificationProvider`] shares a backend
/// across threads, so it takes `Arc<dyn NativeNotificationBackend + Send + Sync>`.
///
/// [`ToolkitFactory`]: crate::toolkit::factory::ToolkitFactory
pub trait NativeNotificationBackend {
    fn request_access(&self) {}
    /// Checks authorization status / availability of the notification platform.
    fn availability(&self) -> NotificationAvailability;

    /// Delivers a notification through the native service.
    ///
    /// `tree` is the card ([`notification_text`] reads it): its root text is the application
    /// name, its body child the message, its symbol the application's. The backend words them
    /// with `localizer` and keeps no text of its own.
    ///
    /// [`notification_text`]: crate::toolkit::tray::notification_text
    fn post(
        &self,
        tree: &Tree,
        localizer: &Localizer,
        _callback: crate::tray::TrayActionCallback,
    ) -> Result<(), NotificationError>;

    /// What the user allowed, read from the system now.
    fn access(&self) -> NotificationAccess {
        NotificationAccess::NotApplicable
    }

    /// Opens the system's notification settings for the user to change `access`.
    fn open_settings(&self) -> Result<(), NotificationError> {
        Err(NotificationError::UnsupportedPlatform)
    }
}

/// Backend of a platform whose native notification API is not wired in: it
/// reports itself unavailable and every post fails with
/// [`NotificationError::UnsupportedPlatform`], so the [`Notifier`] hands the
/// message to the HUD instead of the build claiming a delivery.
///
/// `InMemoryNotificationBackend` is an explicit test double.
#[derive(Clone, Copy, Debug, Default)]
pub struct UnsupportedNotificationBackend;

impl NativeNotificationBackend for UnsupportedNotificationBackend {
    fn availability(&self) -> NotificationAvailability {
        NotificationAvailability::Unavailable {
            reason: NotificationError::UnsupportedPlatform,
        }
    }

    fn post(
        &self,
        _: &Tree,
        _: &Localizer,
        _callback: crate::tray::TrayActionCallback,
    ) -> Result<(), NotificationError> {
        Err(NotificationError::UnsupportedPlatform)
    }
}

#[cfg(test)]
/// In-memory notification backend recording posted messages and tracking availability.
#[derive(Clone, Debug, Default)]
pub struct InMemoryNotificationBackend {
    availability: std::sync::Arc<std::sync::Mutex<NotificationAvailability>>,
    delivered: std::sync::Arc<std::sync::Mutex<Vec<(String, String)>>>,
}

#[cfg(test)]
impl InMemoryNotificationBackend {
    pub fn new() -> Self {
        Self {
            availability: std::sync::Arc::new(std::sync::Mutex::new(
                NotificationAvailability::Available,
            )),
            delivered: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
        }
    }

    pub fn unavailable(reason: NotificationError) -> Self {
        Self {
            availability: std::sync::Arc::new(std::sync::Mutex::new(
                NotificationAvailability::Unavailable { reason },
            )),
            delivered: std::sync::Arc::new(std::sync::Mutex::new(Vec::new())),
        }
    }

    pub fn set_availability(&self, availability: NotificationAvailability) {
        *self
            .availability
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = availability;
    }

    pub fn delivered(&self) -> Vec<(String, String)> {
        self.delivered
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }
}

#[cfg(test)]
impl NativeNotificationBackend for InMemoryNotificationBackend {
    fn availability(&self) -> NotificationAvailability {
        self.availability
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    fn post(
        &self,
        tree: &Tree,
        localizer: &Localizer,
        _callback: crate::tray::TrayActionCallback,
    ) -> Result<(), NotificationError> {
        if let NotificationAvailability::Unavailable { reason } =
            NativeNotificationBackend::availability(self)
        {
            return Err(reason);
        }
        let posted =
            notification_text(tree, localizer).ok_or(NotificationError::UnsupportedPlatform)?;
        self.delivered
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(posted);
        Ok(())
    }
}

/// Native notification strategy implementing [`NotificationStrategy`] over a
/// [`NativeNotificationBackend`].
#[derive(Clone)]
pub struct NativeNotificationProvider {
    callback: crate::tray::TrayActionCallback,
    backend: std::sync::Arc<dyn NativeNotificationBackend + Send + Sync>,
}

impl NativeNotificationProvider {
    pub fn with_backend(
        backend: std::sync::Arc<dyn NativeNotificationBackend + Send + Sync>,
    ) -> Self {
        Self {
            backend,
            callback: std::sync::Arc::new(|_| {}),
        }
    }

    /// Dispatch native activations through the same queue as the tray.
    pub fn with_callback(mut self, callback: crate::tray::TrayActionCallback) -> Self {
        self.callback = callback;
        self
    }

    #[cfg(test)]
    pub fn in_memory() -> (Self, InMemoryNotificationBackend) {
        let backend = InMemoryNotificationBackend::new();
        let provider = Self::with_backend(std::sync::Arc::new(backend.clone()));
        (provider, backend)
    }

    #[cfg(test)]
    pub fn unavailable(reason: NotificationError) -> Self {
        Self::with_backend(std::sync::Arc::new(
            InMemoryNotificationBackend::unavailable(reason),
        ))
    }

    pub fn availability(&self) -> NotificationAvailability {
        self.backend.availability()
    }
}

impl Default for NativeNotificationProvider {
    fn default() -> Self {
        Self::with_backend(std::sync::Arc::new(UnsupportedNotificationBackend))
    }
}

impl NotificationStrategy for NativeNotificationProvider {
    fn access(&self) -> NotificationAccess {
        self.backend.access()
    }
    /// Posts the card of `title` and `notice.text`: the notifier already worded both in the
    /// reader's language, so the tree carries them verbatim and the locale given is never read.
    fn try_deliver(&self, title: &str, notice: &HudNotice) -> Result<(), NotificationError> {
        self.backend.post(
            &notification_of(title, notice),
            &Localizer::with_locale("en"),
            self.callback.clone(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_without_a_native_backend_names_the_cause_as_a_typed_error() {
        use super::{
            NativeNotificationBackend, NotificationAvailability, UnsupportedNotificationBackend,
        };
        assert_eq!(
            NativeNotificationBackend::availability(&UnsupportedNotificationBackend),
            NotificationAvailability::Unavailable {
                reason: NotificationError::UnsupportedPlatform
            }
        );
    }
}
