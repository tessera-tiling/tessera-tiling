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
//! entry is removed after its configured lifetime, so the Notification Center never piles up. Off macOS it is
//! unavailable.

#![cfg_attr(not(target_os = "macos"), allow(dead_code))]
#[cfg(target_os = "macos")]
mod picture_file;

use tessera_ui::{
    NativeNotificationBackend, NotificationAccess, NotificationAvailability, NotificationError,
};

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
        UNNotificationAttachment, UNNotificationPresentationOptions, UNNotificationRequest,
        UNNotificationSettings, UNUserNotificationCenter, UNUserNotificationCenterDelegate,
    };
    use std::ptr::NonNull;
    use tessera_ui::{NotificationAccess, NotificationError};

    use super::access_from_raw;
    use tessera_ui::notification::{BODY_ACTION_INDEX, DELIVERY_REPLY_TIMEOUT, NotificationGate};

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
        rx.recv_timeout(DELIVERY_REPLY_TIMEOUT).ok()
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

    use objc2_user_notifications::{
        UNNotificationAction, UNNotificationCategory, UNNotificationResponse,
    };
    type Actions = Vec<(String, tessera_ui::tray::TrayAction)>;
    pub(super) type Pending = (
        String,
        Actions,
        tessera_ui::tray::TrayActionCallback,
        bool,
        Option<std::time::Instant>,
    );
    static ACTIVE: std::sync::Mutex<Option<Pending>> = std::sync::Mutex::new(None);

    pub(super) fn category(actions: &Actions) -> Retained<UNNotificationCategory> {
        let buttons: Vec<_> = actions
            .iter()
            .enumerate()
            .map(|(i, (label, _))| {
                UNNotificationAction::actionWithIdentifier_title_options(
                    &NSString::from_str(&i.to_string()),
                    &NSString::from_str(label),
                    objc2_user_notifications::UNNotificationActionOptions::empty(),
                )
            })
            .collect();
        let labels: Vec<_> = actions.iter().map(|(label, _)| label.as_str()).collect();
        UNNotificationCategory::categoryWithIdentifier_actions_intentIdentifiers_options(
            &NSString::from_str(&format!("tessera.{labels:?}")),
            &NSArray::from_retained_slice(&buttons),
            &NSArray::new(),
            objc2_user_notifications::UNNotificationCategoryOptions::empty(),
        )
    }

    pub(super) fn response_index(identifier: &NSString) -> Option<usize> {
        // SAFETY: system constant available for the lifetime of the process.
        if identifier == unsafe { objc2_user_notifications::UNNotificationDefaultActionIdentifier }
        {
            return Some(usize::MAX);
        }
        identifier.to_string().parse().ok()
    }

    fn respond(response: &UNNotificationResponse) {
        let Some(id) = response
            .notification()
            .request()
            .content()
            .targetContentIdentifier()
        else {
            return;
        };
        let activation = take_response(
            &mut ACTIVE.lock().unwrap_or_else(|e| e.into_inner()),
            &id.to_string(),
            response_index(&response.actionIdentifier()),
        );
        if let Some((callback, action)) = activation {
            callback(action);
        }
    }

    pub(super) fn take_response(
        active: &mut Option<Pending>,
        id: &str,
        index: Option<usize>,
    ) -> Option<(
        tessera_ui::tray::TrayActionCallback,
        tessera_ui::tray::TrayAction,
    )> {
        take_response_at(active, id, index, std::time::Instant::now())
    }

    pub(super) fn take_response_at(
        active: &mut Option<Pending>,
        id: &str,
        index: Option<usize>,
        now: std::time::Instant,
    ) -> Option<(
        tessera_ui::tray::TrayActionCallback,
        tessera_ui::tray::TrayAction,
    )> {
        if active.as_ref()?.0 != id {
            return None;
        }
        let (_, actions, callback, body_action, deadline) = active.take()?;
        if deadline.is_some_and(|deadline| {
            !tessera_ui::notification::notice_delivery_current(0, 0, deadline, now)
        }) {
            return None;
        }
        let index = match index? {
            usize::MAX if body_action => BODY_ACTION_INDEX,
            usize::MAX => return None,
            index => index,
        };
        Some((callback, actions.get(index)?.1.clone()))
    }

    pub(super) fn attachment(
        path: &std::path::Path,
        crop: [f64; 4],
    ) -> Option<Retained<UNNotificationAttachment>> {
        use objc2_core_foundation::{CFRetained, CGPoint, CGRect, CGSize};
        use objc2_core_graphics::CGRectCreateDictionaryRepresentation;
        use objc2_foundation::{NSDictionary, NSURL};
        use std::os::unix::ffi::OsStrExt;

        let file = std::fs::File::open(path).ok()?;
        if let Err(error) = png::Decoder::new(std::io::BufReader::new(file)).read_info() {
            tracing::warn!(%error, "Could not validate notification picture");
            return None;
        }
        let path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
        // SAFETY: the CString is NUL terminated and stays alive for the call.
        let url = unsafe {
            NSURL::fileURLWithFileSystemRepresentation_isDirectory_relativeToURL(
                NonNull::new(path.as_ptr().cast_mut())?,
                false,
                None,
            )
        };
        let rect = CGRect::new(
            CGPoint::new(crop[0], crop[1]),
            CGSize::new(crop[2], crop[3]),
        );
        let rect = CGRectCreateDictionaryRepresentation(rect);
        // SAFETY: CFDictionary and NSDictionary are toll-free bridged and rect remains alive.
        let value = unsafe { &*CFRetained::as_ptr(&rect).as_ptr().cast::<NSDictionary>() };
        // SAFETY: the key is a public system constant and the value is a rectangle dictionary.
        let key = unsafe {
            objc2_user_notifications::UNNotificationAttachmentOptionsThumbnailClippingRectKey
        };
        let options = NSDictionary::from_slices(&[key], &[value]);
        // SAFETY: NSString keys and rectangle dictionaries are the documented option types.
        let options = unsafe {
            &*((&*options as *const NSDictionary<NSString, NSDictionary>).cast::<NSDictionary>())
        };
        // SAFETY: the options dictionary contains the documented crop value.
        match unsafe {
            UNNotificationAttachment::attachmentWithIdentifier_URL_options_error(
                &NSString::from_str("tessera.picture"),
                &url,
                Some(options),
            )
        } {
            Ok(attachment) => Some(attachment),
            Err(error) => {
                tracing::warn!(error = %error.localizedDescription(), "Could not create notification attachment");
                None
            }
        }
    }

    pub fn post(
        title: &str,
        body: &str,
        actions: Actions,
        callback: tessera_ui::tray::TrayActionCallback,
        body_action: bool,
        hold_longer: bool,
        picture: Option<(&std::path::Path, [f64; 4])>,
    ) -> Result<(), NotificationError> {
        let lifetime = tessera_ui::notification::native_notice_lifetime(hold_longer);
        if !has_bundle() {
            return Err(NotificationError::NoAppBundle);
        }
        let center = UNUserNotificationCenter::currentNotificationCenter();
        install_delegate(&center);
        let content = UNMutableNotificationContent::new();
        let attachment =
            tessera_ui::notification::prepare_picture(picture.is_some(), |with_picture| {
                if with_picture {
                    picture
                        .and_then(|(path, crop)| attachment(path, crop))
                        .map(Some)
                        .ok_or(())
                } else {
                    Ok(None)
                }
            })
            .ok()
            .flatten();
        let has_attachment = attachment.is_some();
        if let Some(attachment) = attachment {
            content.setAttachments(&NSArray::from_slice(&[&*attachment]));
        }
        content.setTitle(&NSString::from_str(title));
        content.setBody(&NSString::from_str(body));
        static NEXT: AtomicU64 = AtomicU64::new(1);
        let token = NEXT.fetch_add(1, Ordering::Relaxed).to_string();
        if !actions.is_empty() {
            let category = category(&actions);
            center.setNotificationCategories(&objc2_foundation::NSSet::from_slice(&[&*category]));
            content.setCategoryIdentifier(&category.identifier());
            content.setTargetContentIdentifier(Some(&NSString::from_str(&token)));
        }
        let request = UNNotificationRequest::requestWithIdentifier_content_trigger(
            &NSString::from_str(IDENTIFIER),
            &content,
            None,
        );
        match access().unwrap_or(NotificationAccess::NotApplicable).gate() {
            NotificationGate::Refuse(error) => Err(error),
            NotificationGate::Prompt => {
                prompt_then_add(
                    &center,
                    request,
                    content.clone(),
                    has_attachment,
                    (
                        token,
                        actions,
                        callback,
                        body_action,
                        hold_longer.then(|| std::time::Instant::now() + lifetime),
                    ),
                    picture.map(|(path, _)| path.to_path_buf()),
                    lifetime,
                );
                Err(NotificationError::PermissionPending)
            }
            NotificationGate::Post => {
                // A response can arrive before the completion handler returns.
                let mut active = ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
                let previous = std::mem::replace(
                    &mut *active,
                    (!actions.is_empty()).then_some((
                        token.clone(),
                        actions,
                        callback,
                        body_action,
                        hold_longer.then(|| std::time::Instant::now() + lifetime),
                    )),
                );
                drop(active);
                let mut image_sent = has_attachment;
                if let Err(error) = submit_picture(has_attachment, |with_picture| {
                    let retry;
                    let request = if has_attachment && !with_picture {
                        image_sent = false;
                        if let Some((path, _)) = picture {
                            retire_picture(path);
                        }
                        content.setAttachments(&NSArray::new());
                        retry = UNNotificationRequest::requestWithIdentifier_content_trigger(
                            &NSString::from_str(IDENTIFIER),
                            &content,
                            None,
                        );
                        &retry
                    } else {
                        &request
                    };
                    add(&center, request, lifetime)
                }) {
                    *ACTIVE.lock().unwrap_or_else(|e| e.into_inner()) = previous;
                    return Err(error);
                }
                if let Some((path, _)) = picture {
                    if image_sent {
                        retain_picture(path);
                    } else {
                        retire_picture(path);
                    }
                }
                if hold_longer {
                    let mut active = ACTIVE.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some(current) = active.as_mut().filter(|current| current.0 == token) {
                        current.4 = Some(std::time::Instant::now() + lifetime);
                    }
                }
                Ok(())
            }
        }
    }
    pub(super) enum AddFailure {
        Picture(NotificationError),
        Other(NotificationError),
    }

    pub(super) fn submit_picture(
        picture: bool,
        mut send: impl FnMut(bool) -> Result<(), AddFailure>,
    ) -> Result<(), NotificationError> {
        let first = send(picture);
        let result = match first {
            Err(AddFailure::Picture(_)) if picture => send(false),
            result => result,
        };
        result.map_err(|error| match error {
            AddFailure::Picture(error) | AddFailure::Other(error) => error,
        })
    }

    /// Adds the request and waits for the center's answer, so a failure is reported, not assumed.
    fn add(
        center: &UNUserNotificationCenter,
        request: &UNNotificationRequest,
        lifetime: std::time::Duration,
    ) -> Result<(), AddFailure> {
        let (tx, rx): (Sender<Option<(String, bool)>>, _) = mpsc::channel();
        let on_added = RcBlock::new(move |error: *mut NSError| {
            // SAFETY: a non-null error is a live `NSError` for the duration of the call.
            let reason = unsafe { error.as_ref() }.map(|error| {
                let attachment = is_attachment_error(error);
                (error.localizedDescription().to_string(), attachment)
            });
            let _ = tx.send(reason);
        });
        center.addNotificationRequest_withCompletionHandler(request, Some(&on_added));
        if let Ok(Some((reason, attachment))) = rx.recv_timeout(DELIVERY_REPLY_TIMEOUT) {
            let error = NotificationError::DeliveryFailed(reason);
            return Err(if attachment {
                AddFailure::Picture(error)
            } else {
                AddFailure::Other(error)
            });
        }
        schedule_removal(lifetime);
        Ok(())
    }
    pub(super) fn is_attachment_error(error: &NSError) -> bool {
        // SAFETY: the framework exports an immutable domain constant.
        let domain = unsafe { objc2_user_notifications::UNErrorDomain };
        domain.is_some_and(|domain| &*error.domain() == domain)
            && (100..=105).contains(&error.code())
    }

    /// The first notice: ask, then post it if the user allows. Runs off this thread; the system
    /// answers when the user does.
    fn prompt_then_add(
        center: &Retained<UNUserNotificationCenter>,
        request: Retained<UNNotificationRequest>,
        content: Retained<UNMutableNotificationContent>,
        has_attachment: bool,
        pending: Pending,
        picture: Option<std::path::PathBuf>,
        lifetime: std::time::Duration,
    ) {
        let add_center = center.clone();
        let on_authorization = RcBlock::new(move |granted: Bool, _error: *mut NSError| {
            // The core's transition: the user's answer to the prompt posts or refuses.
            if NotificationGate::Prompt.after_prompt(granted.as_bool()) == NotificationGate::Post {
                let mut ready = pending.clone();
                ready.4 = ready.4.map(|_| std::time::Instant::now() + lifetime);
                *ACTIVE.lock().unwrap_or_else(|e| e.into_inner()) =
                    (!ready.1.is_empty()).then_some(ready);
                let picture = picture.clone();
                let retry_center = add_center.clone();
                let content = content.clone();
                let on_added = RcBlock::new(move |error: *mut NSError| {
                    if error.is_null() {
                        if let Some(path) = &picture {
                            retain_picture(path);
                        }
                        schedule_removal(lifetime);
                        return;
                    }
                    // SAFETY: the center supplies a live error for this callback.
                    if has_attachment && unsafe { error.as_ref() }.is_some_and(is_attachment_error)
                    {
                        if let Some(path) = &picture {
                            retire_picture(path);
                        }
                        content.setAttachments(&NSArray::new());
                        let text_request =
                            UNNotificationRequest::requestWithIdentifier_content_trigger(
                                &NSString::from_str(IDENTIFIER),
                                &content,
                                None,
                            );
                        let on_retry = RcBlock::new(move |error: *mut NSError| {
                            if error.is_null() {
                                schedule_removal(lifetime);
                            }
                        });
                        retry_center.addNotificationRequest_withCompletionHandler(
                            &text_request,
                            Some(&on_retry),
                        );
                    }
                });
                add_center.addNotificationRequest_withCompletionHandler(&request, Some(&on_added));
            }
        });
        center.requestAuthorizationWithOptions_completionHandler(
            UNAuthorizationOptions::Alert,
            &on_authorization,
        );
    }
    fn retain_picture(path: &std::path::Path) {
        if let Some(directory) = path.parent() {
            let assets = tessera_ui::notification::PictureAssets::new(directory.to_owned());
            let lifetime = tessera_ui::notification::native_notice_lifetime(true)
                + std::time::Duration::from_secs(1);
            if let Err(error) = assets.retain_for(path, lifetime) {
                tracing::warn!(%error, "Could not retain notification picture");
            }
        }
    }
    fn retire_picture(path: &std::path::Path) {
        if let Some(directory) = path.parent() {
            let assets = tessera_ui::notification::PictureAssets::new(directory.to_owned());
            if let Err(error) = assets.retire(path) {
                tracing::warn!(%error, "Could not retire rejected notification picture");
            }
        }
    }

    /// Removes the delivered notice after its lifetime unless a newer one replaced it.
    fn schedule_removal(lifetime: std::time::Duration) {
        let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
        std::thread::spawn(move || {
            std::thread::sleep(lifetime);
            if GENERATION.load(Ordering::SeqCst) == generation {
                ACTIVE.lock().unwrap_or_else(|e| e.into_inner()).take();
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
            #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
            fn receive(
                &self,
                _center: &UNUserNotificationCenter,
                response: &UNNotificationResponse,
                done: &DynBlock<dyn Fn()>,
            ) {
                respond(response);
                done.call(());
            }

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

    pub fn post(
        _: &str,
        _: &str,
        _: Vec<(String, tessera_ui::tray::TrayAction)>,
        _: tessera_ui::tray::TrayActionCallback,
        _: bool,
        _: bool,
        _: Option<(&std::path::Path, [f64; 4])>,
    ) -> Result<(), NotificationError> {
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
    picture_directory: Option<std::path::PathBuf>,
    drawn: tessera_ui::toolkit::drawn::DrawnValues,
}

impl UserNotificationCenterBackend {
    pub fn new(opener: std::sync::Arc<dyn tessera_ui::Opener>) -> Self {
        Self {
            opener,
            picture_directory: None,
            drawn: tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        }
    }

    pub fn with_picture_directory(mut self, directory: Option<std::path::PathBuf>) -> Self {
        #[cfg(target_os = "macos")]
        if let Some(path) = directory.as_ref()
            && let Ok(now) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        {
            let assets = tessera_ui::notification::PictureAssets::new(path.clone());
            if let Err(error) = picture_file::prepare(path)
                .and_then(|()| assets.cleanup(now.as_secs(), picture_file::is_regular))
            {
                tracing::warn!(%error, "Could not clean expired notification pictures");
            }
        }
        self.picture_directory = directory;
        self
    }

    #[cfg(target_os = "macos")]
    fn picture(
        &self,
        tree: &tessera_ui::toolkit::component::Tree,
        localizer: &tessera_i18n::Localizer,
    ) -> Option<(std::path::PathBuf, [f64; 4])> {
        let directory = self.picture_directory.as_ref()?;
        let assets = tessera_ui::notification::PictureAssets::new(directory.clone());
        if let Err(error) = picture_file::prepare(directory) {
            tracing::warn!(%error, "Could not prepare notification picture directory");
            return None;
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .ok()?
            .as_secs();
        if let Err(error) = assets.cleanup(now, picture_file::is_regular) {
            tracing::warn!(%error, "Could not clean expired notification pictures");
        }
        let picture = tree.root().notice_picture.as_ref()?;
        let dark =
            crate::thumbnail::is_dark(&objc2_app_kit::NSAppearance::currentDrawingAppearance());
        let raster = picture.raster(
            tessera_ui::notification::PicturePlatform::Macos,
            &self.drawn,
            dark,
            localizer.text_direction() == tessera_i18n::TextDirection::Rtl,
        )?;
        let png = raster.png()?;
        let lifetime = tessera_ui::notification::native_notice_lifetime(true)
            .as_secs()
            .saturating_add(1);
        let path = assets
            .write(&png, lifetime, picture_file::prepare, picture_file::create)
            .map_err(|error| tracing::warn!(%error, "Could not write notification picture"))
            .ok()?;
        Some((path, raster.suggested_crop))
    }
}

/// The notifier posts through `NativeNotificationBackend::post`, called by the surface that
/// owns it; its node carries no payload and the composition root removes it.
impl tessera_ui::toolkit::peers::Peer for UserNotificationCenterBackend {
    fn update(&mut self, node: &tessera_ui::toolkit::factory::ResolvedNode) {
        self.drawn = *node.drawn;
    }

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
        callback: tessera_ui::tray::TrayActionCallback,
    ) -> Result<(), NotificationError> {
        let (title, body) = tessera_ui::toolkit::tray::notification_text(tree, localizer)
            .ok_or(NotificationError::UnsupportedPlatform)?;
        #[cfg(target_os = "macos")]
        let picture = imp::has_bundle()
            .then(|| self.picture(tree, localizer))
            .flatten();
        #[cfg(not(target_os = "macos"))]
        let picture: Option<(std::path::PathBuf, [f64; 4])> = None;
        imp::post(
            &title,
            &body,
            tessera_ui::toolkit::tray::notification_actions(tree, localizer),
            callback,
            tree.root().action.is_some(),
            tree.root().notice_hold_longer,
            picture.as_ref().map(|(path, crop)| (path.as_path(), *crop)),
        )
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

    #[cfg(target_os = "macos")]
    #[test]
    fn rejected_attachment_is_retried_once_as_text() {
        let mut attempts = Vec::new();
        let result = imp::submit_picture(true, |picture| {
            attempts.push(picture);
            if picture {
                Err(imp::AddFailure::Picture(NotificationError::DeliveryFailed(
                    "attachment rejected".into(),
                )))
            } else {
                Ok(())
            }
        });
        assert!(result.is_ok());
        assert_eq!(attempts, [true, false]);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn accepted_or_non_attachment_failures_are_never_retried() {
        let mut attempts = Vec::new();
        let result = imp::submit_picture(true, |picture| {
            attempts.push(picture);
            Err(imp::AddFailure::Other(NotificationError::DeliveryFailed(
                "service".into(),
            )))
        });
        assert!(result.is_err());
        assert_eq!(attempts, [true]);
        attempts.clear();
        assert!(
            imp::submit_picture(true, |picture| {
                attempts.push(picture);
                Ok(())
            })
            .is_ok()
        );
        assert_eq!(attempts, [true]);
        attempts.clear();
        assert!(
            imp::submit_picture(false, |picture| {
                attempts.push(picture);
                Err(imp::AddFailure::Picture(NotificationError::DeliveryFailed(
                    "rejected".into(),
                )))
            })
            .is_err()
        );
        assert_eq!(attempts, [false]);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn only_native_attachment_errors_are_retried() {
        use objc2_foundation::{NSError, NSString};
        // SAFETY: the framework domain is a process-lifetime constant and the dictionaries are absent.
        unsafe {
            let domain = objc2_user_notifications::UNErrorDomain.unwrap();
            let attachment = NSError::errorWithDomain_code_userInfo(domain, 100, None);
            let denied = NSError::errorWithDomain_code_userInfo(domain, 1, None);
            let foreign =
                NSError::errorWithDomain_code_userInfo(&NSString::from_str("other"), 100, None);
            assert!(imp::is_attachment_error(&attachment));
            assert!(!imp::is_attachment_error(&denied));
            assert!(!imp::is_attachment_error(&foreign));
        }
    }
    #[cfg(target_os = "macos")]
    #[test]
    fn startup_retires_expired_pictures_without_a_new_notification() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("pictures");
        let assets = tessera_ui::notification::PictureAssets::new(directory.clone());
        let expired = assets
            .write(b"old", 1, picture_file::prepare, picture_file::create)
            .unwrap();
        std::fs::OpenOptions::new()
            .write(true)
            .open(&expired)
            .unwrap()
            .set_times(std::fs::FileTimes::new().set_modified(std::time::UNIX_EPOCH))
            .unwrap();
        let current = assets
            .write(
                b"new",
                u64::MAX,
                picture_file::prepare,
                picture_file::create,
            )
            .unwrap();
        let _backend = UserNotificationCenterBackend::new(std::sync::Arc::new(
            tessera_ui::application::UnsupportedOpener,
        ))
        .with_picture_directory(Some(directory));
        assert!(!expired.exists());
        assert!(current.exists());
    }
    #[cfg(target_os = "macos")]
    #[test]
    fn native_attachment_accepts_png_and_rejects_invalid_image() {
        let directory = tempfile::tempdir().unwrap();
        let raster = tessera_ui::notification::PictureRaster {
            pixels: tessera_ui::thumbnail::Thumbnail {
                width: 2,
                height: 2,
                rgba: vec![255; 16],
            },
            suggested_crop: [0.5, 0.0, 0.5, 1.0],
            description: "layout".into(),
        };
        let valid = directory.path().join("valid.png");
        std::fs::write(&valid, raster.png().unwrap()).unwrap();
        assert!(imp::attachment(&valid, raster.suggested_crop).is_some());
        let invalid = directory.path().join("invalid.png");
        std::fs::write(&invalid, b"not a PNG").unwrap();
        assert!(imp::attachment(&invalid, raster.suggested_crop).is_none());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn picture_asset_cycle_replaces_expires_and_falls_back_without_duplicate() {
        use tessera_ui::notification::{PictureAssets, prepare_picture};
        let root = tempfile::tempdir().unwrap();
        let store = PictureAssets::new(root.path().join("pictures"));
        let raster = tessera_ui::notification::PictureRaster {
            pixels: tessera_ui::thumbnail::Thumbnail {
                width: 2,
                height: 2,
                rgba: vec![255; 16],
            },
            suggested_crop: [0.5, 0.0, 0.5, 1.0],
            description: "layout".into(),
        };
        let png = raster.png().unwrap();
        let old = store
            .write(&png, 100, picture_file::prepare, picture_file::create)
            .unwrap();
        let new = store
            .write(&png, 200, picture_file::prepare, picture_file::create)
            .unwrap();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        store.cleanup(now + 150, picture_file::is_regular).unwrap();
        assert!(!old.exists());
        assert!(new.exists());
        assert!(imp::attachment(&new, raster.suggested_crop).is_some());
        let invalid = store
            .write(b"invalid", 200, picture_file::prepare, picture_file::create)
            .unwrap();
        let mut attempts = Vec::new();
        let result = prepare_picture(true, |picture| {
            attempts.push(picture);
            if picture && imp::attachment(&invalid, raster.suggested_crop).is_none() {
                Err(())
            } else {
                Ok(())
            }
        });
        assert_eq!(result, Ok(()));
        assert_eq!(attempts, [true, false]);
        store.retire(&invalid).unwrap();
        assert!(!invalid.exists());
    }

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
            notifier.try_notify(
                tessera_ui::toolkit::component::Level::Info,
                "T",
                "B",
                &localizer
            ),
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

#[cfg(all(test, target_os = "macos"))]
#[test]
fn notice_category_keeps_labels_and_routes_the_response() {
    use tessera_ui::tray::TrayAction::*;
    let actions = vec![
        ("Open".to_owned(), OpenPreferences),
        ("Copy".to_owned(), CopyReport),
    ];
    let (tx, rx) = std::sync::mpsc::channel();
    let mut active: Option<imp::Pending> = Some((
        "current".into(),
        actions.clone(),
        std::sync::Arc::new(move |action| tx.send(action).unwrap()),
        true,
        None,
    ));
    assert!(imp::take_response(&mut active, "old", Some(0)).is_none());
    let mut button_only: Option<imp::Pending> = Some((
        "button-only".into(),
        actions.clone(),
        std::sync::Arc::new(|_| {}),
        false,
        None,
    ));
    assert!(imp::take_response(&mut button_only, "button-only", Some(usize::MAX)).is_none());
    assert!(button_only.is_none());
    let expired = std::time::Instant::now() - std::time::Duration::from_secs(1);
    let mut late: Option<imp::Pending> = Some((
        "late".into(),
        actions.clone(),
        std::sync::Arc::new(|_| {}),
        false,
        Some(expired),
    ));
    assert!(imp::take_response(&mut late, "late", Some(0)).is_none());
    let (callback, action) = imp::take_response(&mut active, "current", Some(1)).unwrap();
    callback(action);
    assert_eq!(rx.try_recv().unwrap(), CopyReport);
    assert!(imp::take_response(&mut active, "current", Some(1)).is_none());
    let category = imp::category(&actions);
    let buttons = category.actions();
    assert_eq!(buttons.objectAtIndex(0).title().to_string(), "Open");
    assert_eq!(buttons.objectAtIndex(1).title().to_string(), "Copy");
    assert_eq!(
        imp::response_index(&buttons.objectAtIndex(1).identifier()),
        Some(1)
    );
    assert_eq!(
        // SAFETY: the system exports this immutable identifier for the process lifetime.
        imp::response_index(unsafe {
            objc2_user_notifications::UNNotificationDefaultActionIdentifier
        }),
        Some(usize::MAX)
    );
    assert_eq!(
        // SAFETY: the system exports this immutable identifier for the process lifetime.
        imp::response_index(unsafe {
            objc2_user_notifications::UNNotificationDismissActionIdentifier
        }),
        None
    );
}
#[cfg(all(test, target_os = "macos"))]
#[test]
fn swap_delivery_generation_and_eight_second_boundary() {
    use std::time::{Duration, Instant};
    use tessera_ui::tray::TrayAction;
    let start = Instant::now();
    let deadline = start + tessera_ui::notification::native_notice_lifetime(true);
    let pending = || {
        Some((
            "new-generation".into(),
            vec![("Apply".into(), TrayAction::OpenPreferences)],
            std::sync::Arc::new(|_| {}) as tessera_ui::tray::TrayActionCallback,
            false,
            Some(deadline),
        ))
    };
    let mut active: Option<imp::Pending> = pending();
    assert!(imp::take_response_at(&mut active, "old-generation", Some(0), start).is_none());
    assert!(active.is_some());
    assert!(
        imp::take_response_at(
            &mut active,
            "new-generation",
            Some(0),
            start + Duration::from_millis(7999)
        )
        .is_some()
    );
    let mut expired: Option<imp::Pending> = pending();
    assert!(imp::take_response_at(&mut expired, "new-generation", Some(0), deadline).is_none());
    let mut closed: Option<imp::Pending> = pending();
    assert!(imp::take_response_at(&mut closed, "new-generation", None, start).is_none());
    assert!(closed.is_none());
}
