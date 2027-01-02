// SPDX-License-Identifier: GPL-3.0-or-later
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
fn native_notification_content_keeps_the_attachment_file() {
    use objc2_foundation::NSArray;
    use objc2_user_notifications::UNMutableNotificationContent;

    let directory = tempfile::tempdir().unwrap();
    let raster = tessera_ui::notification::PictureRaster {
        pixels: tessera_ui::thumbnail::Thumbnail {
            width: 2,
            height: 2,
            rgba: vec![
                255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255,
            ],
        },
        suggested_crop: [0.5, 0.0, 0.5, 1.0],
        description: "layout".into(),
    };
    let png = raster.png().unwrap();
    let path = directory.path().join("offer.png");
    std::fs::write(&path, &png).unwrap();
    let attachment = imp::attachment(&path, raster.suggested_crop).expect("native attachment");
    let content = UNMutableNotificationContent::new();
    content.setAttachments(&NSArray::from_slice(&[&*attachment]));
    let attachments = content.attachments();
    assert_eq!(attachments.len(), 1);
    let retained = attachments.objectAtIndex(0);
    let url = retained.URL();
    assert!(url.isFileURL());
    let native_path = url.path().expect("attachment file path").to_string();
    assert_eq!(std::fs::read(native_path).unwrap(), png);
}

/// The file and the crop that a real offer hands to the attachment. What Notification Center draws
/// of them needs a live session.
#[cfg(target_os = "macos")]
#[test]
fn swap_picture_native_offer_attaches_the_whole_comparison_with_the_suggested_crop() {
    use tessera_ui::hud::{HudNotice, HudPictureSource};
    use tessera_ui::preferences::LAYOUT_ENTRIES;
    use tessera_ui::toolkit::component::Level;

    let layout = |key: &str| {
        let entry = LAYOUT_ENTRIES.iter().find(|entry| entry.id.key() == key);
        HudPictureSource::BuiltIn(entry.expect("a shipped layout").id)
    };
    let mut notice = HudNotice::told(Level::Info, "A layout fits");
    notice.comparison = Some((layout("tall"), layout("wide")));
    let tree = tessera_ui::toolkit::tray::notification_of("Tessera", notice);
    let root = tempfile::tempdir().unwrap();
    let backend = UserNotificationCenterBackend::new(std::sync::Arc::new(
        tessera_ui::application::UnsupportedOpener,
    ))
    .with_picture_directory(Some(root.path().join("pictures")));
    let localizer = tessera_i18n::Localizer::with_locale("en");
    let (path, crop) = backend
        .picture(&tree, &localizer)
        .expect("an offer has a picture");

    let dark = crate::thumbnail::is_dark(&objc2_app_kit::NSAppearance::currentDrawingAppearance());
    let expected = tree
        .root()
        .notice_picture
        .as_ref()
        .unwrap()
        .raster(
            tessera_ui::notification::PicturePlatform::Macos,
            &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
            dark,
            false,
        )
        .unwrap();
    let file = std::io::BufReader::new(std::fs::File::open(&path).unwrap());
    let mut reader = png::Decoder::new(file).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    assert_eq!((info.width, info.height), (364, 180));
    assert!(
        pixels == expected.pixels.rgba,
        "the file is another picture"
    );
    assert_eq!(crop, expected.suggested_crop);
    assert!(
        crop[0] > 0.5,
        "the crop is not the suggested side: {crop:?}"
    );

    let attachment = imp::attachment(&path, crop).expect("macOS takes the picture");
    let taken = attachment.URL().path().expect("a file").to_string();
    assert_eq!(std::fs::read(taken).unwrap(), std::fs::read(&path).unwrap());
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
        fn try_deliver(&self, title: &str, notice: &HudNotice) -> Result<(), NotificationError> {
            self.0
                .borrow_mut()
                .push((title.into(), notice.text.clone()));
            Ok(())
        }
    }

    let localizer = tessera_i18n::Localizer::with_locale("pt-BR");
    let refused =
        tessera_ui_test_support::adapters::unavailable_notification(NotificationError::NoAppBundle);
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
