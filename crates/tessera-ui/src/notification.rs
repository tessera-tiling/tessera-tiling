// SPDX-License-Identifier: GPL-3.0-or-later
//! Notification abstraction using the Strategy pattern (GoF).
//!
//! Provides [`NotificationStrategy`], [`HudNotificationStrategy`], and the
//! unified [`Notifier`].

use std::time::Duration;

mod backend;
mod body;
mod breaker;
mod delivery;
mod error;
mod notifier;
pub(crate) mod picture;
mod strategy;
#[cfg(test)]
mod tests;

/// How long a delivered notice stays in the notification center before it expires.
///
/// The one owner of this value (no settings key repeats it): a backend keeps the notice for exactly
/// this long and then withdraws it, so the center never piles up. The transitions of
/// a notice are its own: it is visible from its post until it expires, and a newer
/// notice replaces the current one, so the replaced notice leaves before its stay ends.
pub const NOTICE_LIFETIME: Duration = Duration::from_secs(6);
/// Native notice lifetime for an extended-reading notice or an ordinary notice.
pub const fn native_notice_lifetime(hold_longer: bool) -> Duration {
    if hold_longer {
        Duration::from_millis(
            crate::toolkit::drawn::DrawnValues::DEFAULT
                .notice
                .action_timeout_ms as u64,
        )
    } else {
        NOTICE_LIFETIME
    }
}

/// How long a failed system delivery keeps a backend's delivery bus closed.
pub const DELIVERY_FAILURE_WINDOW: Duration = Duration::from_secs(30);

/// How long a failed delivery call must block to count as a stall: a hung server stalls for
/// seconds per call, a refusal takes milliseconds.
pub const DELIVERY_STALL_THRESHOLD: Duration = Duration::from_secs(1);

/// Wait for a notification query or a delivery reply before proceeding.
pub const DELIVERY_REPLY_TIMEOUT: Duration = Duration::from_secs(2);

#[cfg(test)]
pub use backend::InMemoryNotificationBackend;
pub use backend::{
    NativeNotificationBackend, NativeNotificationProvider, NotificationAccess,
    NotificationAvailability, NotificationGate, UnsupportedNotificationBackend,
};
pub use body::notification_body;
pub use breaker::DeliveryBreaker;
pub use delivery::{
    PictureAssets, PictureDelivery, deliver_picture, prepare_picture, replaces_swap_actions,
    retry_without_picture,
};
pub use error::NotificationError;
pub use notifier::Notifier;
pub use picture::{NoticePicture, PicturePlatform, PictureRaster};
pub use strategy::{
    BODY_ACTION_INDEX, HudNotificationStrategy, NotificationStrategy, body_action_index,
    complete_queued_notice, freedesktop_body_action, notice_delivery_current,
    notice_has_interactive_actions,
};
