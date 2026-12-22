// SPDX-License-Identifier: GPL-3.0-or-later
//! User notifications behind [`tessera_ui::NativeNotificationBackend`].
//!
//! `UNUserNotificationCenter` aborts in a process without an app bundle (a plain
//! `cargo run` / Homebrew binary), so only a bundled app (non-nil bundle identifier) posts through
//! it; an unbundled process fails with [`NotificationError::NoAppBundle`].
//!
//! Delivery reflects what the user allowed: the authorization status and the alert setting are
//! read before every post, a refusal is a typed error (so the notifier falls back to the HUD),
//! and the first post raises the system prompt. Posts reuse one identifier and the delivered
//! entry is removed after [`NOTICE_LIFETIME`], so the Notification Center never piles up. Off macOS it is
//! unavailable.

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]

use std::time::Duration;

/// The core's values this backend reads: how long a delivered notice stays and what a
/// post does for an access. The core names no timeout for a query of the center, so that one
/// bound is this backend's own.
#[cfg(target_os = "macos")]
use tessera_ui::notification::NOTICE_LIFETIME;
use tessera_ui::{
    NativeNotificationBackend, NotificationAccess, NotificationAvailability, NotificationError,
};

/// How long a query of the notification center may take before the post goes on.
const QUERY_TIMEOUT: Duration = Duration::from_secs(2);

/// `UNAuthorizationStatus` and `UNNotificationSetting` raw values (Apple's header), kept apart from
/// the bindings so the mapping is testable on every host.
fn access_from_raw(status: isize, alert_setting: isize) -> NotificationAccess {
    const NOT_DETERMINED: isize = 0;
    const DENIED: isize = 1;
    const ALERT_DISABLED: isize = 1;
    match status {
        NOT_DETERMINED => NotificationAccess::NotDetermined,
        DENIED => NotificationAccess::Denied,
        // Authorized, provisional, ephemeral.
        2..=4 if alert_setting == ALERT_DISABLED => NotificationAccess::AlertsOff,
        2..=4 => NotificationAccess::Granted,
        _ => NotificationAccess::NotApplicable,
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::mpsc;
    use std::sync::{Once, mpsc::Sender};

    use block2::{DynBlock, RcBlock};
    use objc2::rc::Retained;
    use objc2::runtime::{Bool, ProtocolObject};
    use objc2::{AnyThread, define_class, msg_send};
    use objc2_foundation::{NSArray, NSBundle, NSError, NSObject, NSObjectProtocol, NSString};
    use objc2_user_notifications::{
        UNAuthorizationOptions, UNMutableNotificationContent, UNNotification,
        UNNotificationPresentationOptions, UNNotificationRequest, UNNotificationSettings,
        UNUserNotificationCenter, UNUserNotificationCenterDelegate,
    };
    use std::ptr::NonNull;
    use tessera_ui::{NotificationAccess, NotificationError};

    use super::{NOTICE_LIFETIME, QUERY_TIMEOUT, access_from_raw};
    use tessera_ui::notification::NotificationGate;

    /// One identifier for every notice: a new post replaces the delivered one.
    const IDENTIFIER: &str = "tessera.notice";

    /// Bumped by every post; the removal of a delivered notice only runs if nothing newer replaced it.
    static GENERATION: AtomicU64 = AtomicU64::new(0);

    /// The notification settings pane of System Settings.
    const SETTINGS_PANE: &str =
        "x-apple.systempreferences:com.apple.Notifications-Settings.extension";

    pub fn has_bundle() -> bool {
        NSBundle::mainBundle().bundleIdentifier().is_some()
    }

    /// Reads the authorization status from the center. `None` when it does not answer in time.
    pub fn access() -> Option<NotificationAccess> {
        if !has_bundle() {
            return None;
        }
        let (tx, rx) = mpsc::channel();
        let on_settings = RcBlock::new(move |settings: NonNull<UNNotificationSettings>| {
            // SAFETY: the center passes a live settings object for the duration of the call.
            let settings = unsafe { settings.as_ref() };
            let _ = tx.send(access_from_raw(
                settings.authorizationStatus().0,
                settings.alertSetting().0,
            ));
        });
        UNUserNotificationCenter::currentNotificationCenter()
            .getNotificationSettingsWithCompletionHandler(&on_settings);
        rx.recv_timeout(QUERY_TIMEOUT).ok()
    }

    pub fn request_access() {
        if !has_bundle() {
            return;
        }
        let answer = RcBlock::new(|_: Bool, _: *mut NSError| {});
        UNUserNotificationCenter::currentNotificationCenter()
            .requestAuthorizationWithOptions_completionHandler(
                UNAuthorizationOptions::Alert,
                &answer,
            );
    }

    pub fn post(title: &str, body: &str) -> Result<(), NotificationError> {
        if !has_bundle() {
            return Err(NotificationError::NoAppBundle);
        }
        let center = UNUserNotificationCenter::currentNotificationCenter();
        install_delegate(&center);
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(title));
        content.setBody(&NSString::from_str(body));
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
            &NSString::from_str(IDENTIFIER),
            &content,
            None,
        );
        match access().unwrap_or(NotificationAccess::NotApplicable).gate() {
            NotificationGate::Refuse(error) => Err(error),
            NotificationGate::Prompt => {
                prompt_then_add(&center, request);
                Err(NotificationError::PermissionPending)
            }
            NotificationGate::Post => add(&center, &request),
        }
    }

    /// Adds the request and waits for the center's answer, so a failure is reported, not assumed.
    fn add(
        center: &UNUserNotificationCenter,
        request: &UNNotificationRequest,
    ) -> Result<(), NotificationError> {
        let (tx, rx): (Sender<Option<String>>, _) = mpsc::channel();
        let on_added = RcBlock::new(move |error: *mut NSError| {
            // SAFETY: a non-null error is a live `NSError` for the duration of the call.
            let reason =
                unsafe { error.as_ref() }.map(|error| error.localizedDescription().to_string());
            let _ = tx.send(reason);
        });
        center.addNotificationRequest_withCompletionHandler(request, Some(&on_added));
        match rx.recv_timeout(QUERY_TIMEOUT) {
            Ok(Some(reason)) => Err(NotificationError::DeliveryFailed(reason)),
            // No answer in time: the request is queued; it is not reported as failed.
            Ok(None) | Err(_) => {
                schedule_removal();
                Ok(())
            }
        }
    }

    /// The first notice: ask, then post it if the user allows. Runs off this thread; the system
    /// answers when the user does.
    fn prompt_then_add(
        center: &Retained<UNUserNotificationCenter>,
        request: Retained<UNNotificationRequest>,
    ) {
        let add_center = center.clone();
        let on_authorization = RcBlock::new(move |granted: Bool, _error: *mut NSError| {
            // The core's transition: the user's answer to the prompt posts or refuses.
            if NotificationGate::Prompt.after_prompt(granted.as_bool()) == NotificationGate::Post {
                add_center.addNotificationRequest_withCompletionHandler(&request, None);
                schedule_removal();
            }
        });
        center.requestAuthorizationWithOptions_completionHandler(
            UNAuthorizationOptions::Alert,
            &on_authorization,
        );
    }

    /// Removes the delivered notice after [`NOTICE_LIFETIME`] unless a newer one replaced it.
    fn schedule_removal() {
        let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
        std::thread::spawn(move || {
            std::thread::sleep(NOTICE_LIFETIME);
            if GENERATION.load(Ordering::SeqCst) == generation {
                let identifier = NSString::from_str(IDENTIFIER);
                UNUserNotificationCenter::currentNotificationCenter()
                    .removeDeliveredNotificationsWithIdentifiers(&NSArray::from_slice(&[
                        &*identifier,
                    ]));
            }
        });
    }

    pub fn open_settings(opener: &dyn tessera_ui::Opener) -> Result<(), NotificationError> {
        opener
            .open(tessera_ui::OpenRequest {
                target: tessera_ui::OpenTarget::Url(SETTINGS_PANE.to_owned()),
            })
            .map_err(|error| NotificationError::DeliveryFailed(error.to_string()))
    }

    define_class!(
        // SAFETY: `NSObject` has no subclassing requirements; the class adds no ivars and no `Drop`.
        #[unsafe(super(NSObject))]
        #[name = "TesseraNotificationDelegate"]
        struct NotificationDelegate;

        // SAFETY: `NSObjectProtocol` has no extra requirements.
        unsafe impl NSObjectProtocol for NotificationDelegate {}

        // SAFETY: the method signature is the one the protocol declares.
        unsafe impl UNUserNotificationCenterDelegate for NotificationDelegate {
            /// An LSUIElement app is frontmost whenever Preferences or the consent window
            /// has focus, and the system drops a notification posted then unless the
            /// delegate asks for it to be shown.
            #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
            fn will_present(
                &self,
                _center: &UNUserNotificationCenter,
                _notification: &UNNotification,
                completion_handler: &DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
            ) {
                completion_handler.call((UNNotificationPresentationOptions::Banner,));
            }
        }
    );

    /// Sets the delegate once per process; `post` runs on any thread.
    fn install_delegate(center: &UNUserNotificationCenter) {
        static INSTALLED: Once = Once::new();
        INSTALLED.call_once(|| {
            let this = NotificationDelegate::alloc().set_ivars(());
            // SAFETY: `NSObject`'s `init` is valid for a freshly allocated subclass instance.
            let delegate: Retained<NotificationDelegate> = unsafe { msg_send![super(this), init] };
            center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
            // The center does not retain its delegate: leak this one for the process lifetime.
            std::mem::forget(delegate);
        });
    }

    /// Installs the delegate before the app finishes launching, as Apple requires
    /// ("assigning a delegate after \[launch\] might cause you to miss incoming
    /// notifications"). An unbundled process has no center to talk to.
    pub fn install_delegate_at_launch() {
        if has_bundle() {
            install_delegate(&UNUserNotificationCenter::currentNotificationCenter());
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod imp {
    use tessera_ui::{NotificationAccess, NotificationError};

    pub fn has_bundle() -> bool {
        false
    }

    pub fn access() -> Option<NotificationAccess> {
        None
    }

    pub fn post(_: &str, _: &str) -> Result<(), NotificationError> {
        Err(NotificationError::UnsupportedPlatform)
    }

    pub fn open_settings(_: &dyn tessera_ui::Opener) -> Result<(), NotificationError> {
        Err(NotificationError::UnsupportedPlatform)
    }
}

/// Installs the foreground-presentation delegate; call before the run loop starts.
#[cfg(target_os = "macos")]
pub(crate) fn install_delegate_at_launch() {
    imp::install_delegate_at_launch();
}

/// Notification Center backend; callable from any thread. It opens the System Settings pane
/// through `opener`.
#[derive(Clone)]
pub struct UserNotificationCenterBackend {
    opener: std::sync::Arc<dyn tessera_ui::Opener>,
}

impl UserNotificationCenterBackend {
    pub fn new(opener: std::sync::Arc<dyn tessera_ui::Opener>) -> Self {
        Self { opener }
    }
}

/// The notifier posts through `NativeNotificationBackend::post`, called by the surface that
/// owns it; its node carries no payload and the composition root removes it.
impl tessera_ui::toolkit::peers::Peer for UserNotificationCenterBackend {
    fn update(&mut self, _node: &tessera_ui::toolkit::factory::ResolvedNode) {}

    fn move_to(&mut self, _index: usize) {}

    fn remove(&mut self) {}
}

impl NativeNotificationBackend for UserNotificationCenterBackend {
    #[cfg(target_os = "macos")]
    fn request_access(&self) {
        imp::request_access()
    }
    fn availability(&self) -> NotificationAvailability {
        if !cfg!(target_os = "macos") {
            return NotificationAvailability::Unavailable {
                reason: NotificationError::UnsupportedPlatform,
            };
        }
        if !imp::has_bundle() {
            return NotificationAvailability::Unavailable {
                reason: NotificationError::NoAppBundle,
            };
        }
        match self.access() {
            access if access.blocks_delivery() => NotificationAvailability::Unavailable {
                reason: NotificationError::PermissionDenied,
            },
            _ => NotificationAvailability::Available,
        }
    }

    fn post(
        &self,
        tree: &tessera_ui::toolkit::component::Tree,
        localizer: &tessera_i18n::Localizer,
    ) -> Result<(), NotificationError> {
        let (title, body) = tessera_ui::toolkit::tray::notification_text(tree, localizer)
            .ok_or(NotificationError::UnsupportedPlatform)?;
        imp::post(&title, &body)
    }

    fn access(&self) -> NotificationAccess {
        imp::access().unwrap_or_default()
    }

    fn open_settings(&self) -> Result<(), NotificationError> {
        imp::open_settings(&*self.opener)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_ui::notification::NotificationGate;

    #[test]
    fn an_unbundled_refusal_reaches_the_hud_with_the_notice_and_the_reason() {
        use std::{cell::RefCell, rc::Rc};
        use tessera_ui::hud::HudNotice;
        use tessera_ui::{NotificationStrategy, Notifier};

        #[derive(Default)]
        struct Hud(RefCell<Vec<(String, String)>>);
        impl NotificationStrategy for Hud {
            fn try_deliver(
                &self,
                title: &str,
                notice: &HudNotice,
            ) -> Result<(), NotificationError> {
                self.0
                    .borrow_mut()
                    .push((title.into(), notice.text.clone()));
                Ok(())
            }
        }

        let localizer = tessera_i18n::Localizer::with_locale("pt-BR");
        let refused = tessera_ui_test_support::adapters::unavailable_notification(
            NotificationError::NoAppBundle,
        );
        let hud = Rc::new(Hud::default());
        let notifier = Notifier::with_strategies(
            tessera_settings::NotificationStyle::System,
            Rc::new(refused),
            hud.clone(),
        );
        // The system path's refusal is reported, and the HUD shows the notice and why it is here.
        assert_eq!(
            notifier.try_notify("T", "B", &localizer),
            Ok(Some(NotificationError::NoAppBundle))
        );
        let refusal = NotificationError::NoAppBundle.text(&localizer);
        assert_eq!(*hud.0.borrow(), [("T".to_owned(), format!("B\n{refusal}"))]);
    }

    #[test]
    fn the_authorization_status_maps_to_what_the_user_allowed() {
        assert_eq!(access_from_raw(0, 0), NotificationAccess::NotDetermined);
        assert_eq!(access_from_raw(1, 1), NotificationAccess::Denied);
        assert_eq!(access_from_raw(2, 2), NotificationAccess::Granted);
        assert_eq!(access_from_raw(3, 2), NotificationAccess::Granted);
        assert_eq!(access_from_raw(4, 2), NotificationAccess::Granted);
        assert_eq!(access_from_raw(2, 1), NotificationAccess::AlertsOff);
        assert_eq!(access_from_raw(9, 0), NotificationAccess::NotApplicable);
    }

    #[test]
    fn a_refusal_is_a_typed_error_and_the_first_post_asks() {
        assert_eq!(
            NotificationAccess::Denied.gate(),
            NotificationGate::Refuse(NotificationError::PermissionDenied)
        );
        assert_eq!(
            NotificationAccess::AlertsOff.gate(),
            NotificationGate::Refuse(NotificationError::PermissionDenied)
        );
        assert_eq!(
            NotificationAccess::NotDetermined.gate(),
            NotificationGate::Prompt
        );
        assert_eq!(NotificationAccess::Granted.gate(), NotificationGate::Post);
    }
}
