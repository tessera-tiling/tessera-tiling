// SPDX-License-Identifier: GPL-3.0-or-later
//! A swap notice in the real Notification Center. `#[ignore]`: it shows a banner, so it runs only
//! inside the signed `app.tesseratiling.Smoke` bundle, through
//! `.github/workflows/packages/macos/smoke-test-runner.sh`. It never asks for the permission:
//! without it the case panics with `UNRUN` before it posts.
//!
//! What this does not prove: what the banner looks like, compact or expanded.

#![cfg(target_os = "macos")]

use std::path::PathBuf;
use std::ptr::NonNull;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2_foundation::NSArray;
use objc2_user_notifications::{UNNotification, UNUserNotificationCenter};
use tessera_i18n::Localizer;
use tessera_ui::hud::{HudNotice, HudPictureSource, NoticeAction};
use tessera_ui::preferences::{LAYOUT_ENTRIES, SwapAnswer};
use tessera_ui::toolkit::component::{Level, TextRef};
use tessera_ui::toolkit::tray::notification_of;
use tessera_ui::tray::TrayAction;
use tessera_ui::{NativeNotificationBackend, NotificationAccess};
use tessera_ui_platform_macos::notification::UserNotificationCenterBackend;

/// The file and the size in pixels of the picture of a delivered notice.
type Picture = Option<(PathBuf, (u32, u32))>;

/// The picture of every notice of this bundle that Notification Center holds.
fn delivered() -> Vec<Picture> {
    let (tx, rx) = mpsc::channel();
    let on_notices = RcBlock::new(move |notices: NonNull<NSArray<UNNotification>>| {
        // SAFETY: the center passes a live array for the duration of the call.
        let notices = unsafe { notices.as_ref() };
        let pictures: Vec<Picture> = notices
            .iter()
            .map(|notice| {
                let attachments = notice.request().content().attachments();
                let url = attachments.iter().next()?.URL();
                // SAFETY: the URL is live, and the access ends below.
                let scoped = unsafe { url.startAccessingSecurityScopedResource() };
                let path = PathBuf::from(url.path()?.to_string());
                let bytes = std::fs::read(&path);
                if scoped {
                    // SAFETY: balances the successful start above.
                    unsafe { url.stopAccessingSecurityScopedResource() };
                }
                let picture = png::Decoder::new(std::io::Cursor::new(bytes.ok()?))
                    .read_info()
                    .ok()?;
                Some((path, picture.info().size()))
            })
            .collect();
        let _ = tx.send(pictures);
    });
    UNUserNotificationCenter::currentNotificationCenter()
        .getDeliveredNotificationsWithCompletionHandler(&on_notices);
    rx.recv_timeout(Duration::from_secs(5))
        .expect("Notification Center answers")
}

/// Waits until the delivered notices satisfy `wanted`.
fn wait_for(limit: Duration, wanted: impl Fn(&[Picture]) -> bool) -> Vec<Picture> {
    let deadline = Instant::now() + limit;
    loop {
        let seen = delivered();
        if wanted(&seen) {
            return seen;
        }
        assert!(Instant::now() < deadline, "the notices stayed at {seen:?}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn picture_of(key: &str) -> HudPictureSource {
    let entry = LAYOUT_ENTRIES
        .iter()
        .find(|entry| entry.id.key() == key)
        .expect("a shipped layout");
    HudPictureSource::BuiltIn(entry.id)
}

fn swap_notice(level: Level, answer: SwapAnswer, localizer: &Localizer) -> HudNotice {
    let mut notice = HudNotice::told(level, "Tessera notification check").with_actions(
        NoticeAction {
            label: TextRef::verbatim("Check"),
            action: TrayAction::AnswerSwap {
                id: "check".into(),
                answer,
            },
        },
        None,
        localizer,
    );
    notice.unasked = true;
    notice.hold_longer = true;
    notice.body_action = false;
    notice
}

#[test]
#[ignore = "live session: shows a system notice from the signed Smoke bundle"]
fn swap_picture_native_moves_to_notification_center_and_expires() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("pictures");
    let backend =
        UserNotificationCenterBackend::new(Arc::new(tessera_ui::application::UnsupportedOpener))
            .with_picture_directory(Some(directory.clone()));
    let access = backend.access();
    assert_eq!(
        access,
        NotificationAccess::Granted,
        "UNRUN: this bundle may not show notices"
    );
    let localizer = Localizer::with_locale("en");
    let post = |notice: HudNotice| {
        backend
            .post(
                &notification_of("Tessera", notice),
                &localizer,
                Arc::new(|action| panic!("nobody pressed the notice: {action:?}")),
            )
            .expect("Notification Center accepts the notice");
    };

    let mut offer = swap_notice(Level::Info, SwapAnswer::Apply, &localizer);
    offer.comparison = Some((picture_of("tall"), picture_of("wide")));
    post(offer);
    let seen = wait_for(Duration::from_secs(5), |seen| {
        matches!(seen, [Some((_, (364, 180)))])
    });
    let (path, _) = seen[0].as_ref().unwrap();
    assert!(
        !path.starts_with(&directory),
        "the service still reads Tessera's own file: {path:?}"
    );

    post(
        swap_notice(Level::Success, SwapAnswer::Undo, &localizer)
            .with_applied_picture(picture_of("wide")),
    );
    wait_for(Duration::from_secs(5), |seen| {
        matches!(seen, [Some((_, (160, 112)))])
    });

    let lifetime = tessera_ui::notification::native_notice_lifetime(true);
    wait_for(lifetime + Duration::from_secs(5), <[Picture]>::is_empty);
}
