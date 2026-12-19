// SPDX-License-Identifier: GPL-3.0-or-later
//! Second-launch hand-off.
//!
//! A menu-bar agent has no Dock icon, so when its status icon is hidden the only
//! way back to Preferences is launching the app again. The duplicate cannot hold
//! the single-instance lock: it posts a bundle-id-scoped
//! `NSDistributedNotificationCenter` notification to the running instance
//! ([`signal_running_instance`]) and exits; the instance observes it
//! ([`observe`]) and opens Preferences, as `applicationShouldHandleReopen:` does.
#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

/// Name of the notification that asks the running instance of `application_id`
/// to open Preferences. Scoped by the application id, so a build of another
/// application never answers.
pub(crate) fn reopen_notification_name(application_id: &str) -> String {
    format!("{application_id}.open-preferences")
}

#[cfg(target_os = "macos")]
mod imp {
    use std::ptr::NonNull;
    use std::rc::Rc;

    use block2::RcBlock;
    use objc2::rc::Retained;
    use objc2::runtime::ProtocolObject;
    use objc2_foundation::{
        NSDistributedNotificationCenter, NSNotification, NSObjectProtocol, NSOperationQueue,
        NSString,
    };

    use super::reopen_notification_name;

    /// Asks the running instance to open Preferences.
    pub fn signal_running_instance() {
        let name = NSString::from_str(&reopen_notification_name(tessera_ui::APPLICATION_ID));
        // SAFETY: a plain name, no object and no user info; the center copies the name.
        unsafe {
            NSDistributedNotificationCenter::defaultCenter()
                .postNotificationName_object_userInfo_deliverImmediately(&name, None, None, true);
        }
    }

    /// Runs `handler` on the main thread for each request. The returned token
    /// keeps the observation alive.
    pub fn observe(handler: Rc<dyn Fn()>) -> Retained<ProtocolObject<dyn NSObjectProtocol>> {
        let name = NSString::from_str(&reopen_notification_name(tessera_ui::APPLICATION_ID));
        let block = RcBlock::new(move |_notification: NonNull<NSNotification>| handler());
        // SAFETY: the queue is the main queue, so the non-`Send` handler only ever runs on the
        // thread that created it; the block copies what it captures.
        unsafe {
            NSDistributedNotificationCenter::defaultCenter()
                .addObserverForName_object_queue_usingBlock(
                    Some(&name),
                    None,
                    Some(&NSOperationQueue::mainQueue()),
                    &block,
                )
        }
    }
}

#[cfg(target_os = "macos")]
pub(crate) use imp::observe;
#[cfg(target_os = "macos")]
pub use imp::signal_running_instance;

/// Asks the running instance to open Preferences; inert off macOS.
#[cfg(not(target_os = "macos"))]
pub fn signal_running_instance() {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_request_is_scoped_by_application_id() {
        assert_ne!(
            reopen_notification_name("app.tesseratiling.Tessera"),
            reopen_notification_name("other.App")
        );
    }
}
