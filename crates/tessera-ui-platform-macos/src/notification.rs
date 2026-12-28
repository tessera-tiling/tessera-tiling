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
mod imp;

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
mod tests;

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
