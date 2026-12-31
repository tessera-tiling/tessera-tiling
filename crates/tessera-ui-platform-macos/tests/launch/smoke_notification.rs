// SPDX-License-Identifier: GPL-3.0-or-later
//! A swap notice in the real Notification Center: how macOS takes its picture and draws it. The
//! `#[ignore]` cases show a banner, so they run only inside the signed `app.tesseratiling.Smoke`
//! bundle, through `.github/workflows/packages/macos/smoke-test-runner.sh`. They never ask for a
//! permission: without it, or when the bundle already holds a notice, a case panics with `UNRUN`
//! before it posts. They print nothing of other applications and remove only their own notice.
//!
//! This program has no AppKit loop, so nothing here says whether a press answers.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tessera_i18n::Localizer;
use tessera_ui::hud::{HudNotice, HudPictureSource, NoticeAction};
use tessera_ui::preferences::{LAYOUT_ENTRIES, SwapAnswer};
use tessera_ui::toolkit::component::{Level, TextRef};
use tessera_ui::toolkit::tray::notification_of;
use tessera_ui::tray::TrayAction;
use tessera_ui::{NativeNotificationBackend, NotificationAccess};
use tessera_ui_platform_macos::notification::UserNotificationCenterBackend;
use tessera_ui_test_support::macos::notification_center::{
    Cleanup, Drawn, NOTICE, Notices, Press, System, delivered, look, press, ran, stays_compact,
    whole_comparison,
};

/// The words of every notice of this file.
const TEXT: &str = "Tessera notification check";

/// The picture file of every notice of this bundle that Notification Center holds, `None` for a
/// notice without an attachment. The file is not read: once the system took it, it is the data of
/// another application, which macOS keeps from this process.
fn pictures() -> Vec<Option<PathBuf>> {
    delivered(|notice| {
        let attachments = notice.request().content().attachments();
        let path = attachments.iter().next()?.URL().path()?;
        Some(PathBuf::from(path.to_string()))
    })
    .expect("Notification Center answers")
}

/// Waits until the pictures of the delivered notices satisfy `wanted`.
fn wait_for(
    what: &str,
    limit: Duration,
    wanted: impl Fn(&[Option<PathBuf>]) -> bool,
) -> Vec<Option<PathBuf>> {
    let deadline = Instant::now() + limit;
    loop {
        let seen = pictures();
        if wanted(&seen) {
            return seen;
        }
        assert!(
            Instant::now() < deadline,
            "{what}: the notices stayed at {seen:?} (`None` is a notice without a picture)"
        );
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
    let mut notice = HudNotice::told(level, TEXT).with_actions(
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

fn offer(localizer: &Localizer) -> HudNotice {
    let mut offer = swap_notice(Level::Info, SwapAnswer::Apply, localizer);
    offer.comparison = Some((picture_of("tall"), picture_of("wide")));
    offer
}

/// Posts through the shipped backend.
struct Center {
    backend: UserNotificationCenterBackend,
    localizer: Localizer,
    _cleanup: Cleanup<System>,
}

impl Center {
    fn new(pictures: PathBuf) -> Self {
        let backend = UserNotificationCenterBackend::new(Arc::new(
            tessera_ui::application::UnsupportedOpener,
        ))
        .with_picture_directory(Some(pictures));
        assert_eq!(
            backend.access(),
            NotificationAccess::Granted,
            "UNRUN: this bundle may not show notices"
        );
        Self {
            backend,
            localizer: Localizer::with_locale("en"),
            _cleanup: Cleanup::claim(System).unwrap_or_else(|reason| panic!("{reason}")),
        }
    }

    fn post(&self, notice: HudNotice) {
        self.backend
            .post(
                &notification_of("Tessera", notice),
                &self.localizer,
                Arc::new(|_| {}),
            )
            .expect("Notification Center accepts the notice");
    }
}

#[test]
#[ignore = "live session: shows and expands a system notice from the signed Smoke bundle"]
fn swap_picture_live_expansion_shows_the_whole_comparison() {
    const LIMIT: Duration = Duration::from_secs(3);
    assert!(
        tessera_ui_platform_macos::permission::accessibility_trusted(),
        "UNRUN: this bundle has no Accessibility permission"
    );
    let root = tempfile::tempdir().unwrap();
    let center = Center::new(root.path().join("pictures"));
    center.post(offer(&center.localizer));
    let read = |drawn: &[Drawn]| -> Vec<String> { drawn.iter().map(ToString::to_string).collect() };
    let compact = stays_compact(TEXT, LIMIT).unwrap_or_else(|why| panic!("the banner: {why}"));
    assert!(
        compact,
        "the compact banner is not cut to the suggested layout"
    );

    // Tells the cut picture from the icon alone, which this case cannot.
    let shown = look(TEXT, LIMIT, |drawn| Some(read(drawn)))
        .unwrap_or_else(|why| panic!("the compact banner: {why}"));
    println!("compact:\n{}", shown.join("\n"));

    let code = press(TEXT, Press::Expand, LIMIT)
        .unwrap_or_else(|why| panic!("the action that expands the banner: {why}"));
    println!("expand: {}", code.0);
    // The whole picture below proves a press that macOS did not confirm.
    assert_ne!(ran(code), Some(false), "macOS refused to expand the banner");
    let expanded = look(TEXT, LIMIT, |drawn| {
        (whole_comparison(drawn) == Some(true)).then(|| read(drawn))
    })
    .unwrap_or_else(|why| panic!("the whole comparison after the expansion: {why}"));
    println!("expanded:\n{}", expanded.join("\n"));
}

#[test]
#[ignore = "live session: shows a system notice from the signed Smoke bundle"]
fn swap_picture_native_moves_to_notification_center_and_expires() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("pictures");
    let center = Center::new(directory.clone());
    center.post(offer(&center.localizer));
    let taken =
        |seen: &[Option<PathBuf>]| matches!(seen, [Some(path)] if !path.starts_with(&directory));
    let limit = Duration::from_secs(5);
    let offered = wait_for("the system takes the comparison", limit, taken);
    assert_eq!(System.held(), Some(vec![NOTICE.to_owned()]));
    let left: Vec<_> = std::fs::read_dir(&directory)
        .expect("the folder of the pictures")
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert!(left.is_empty(), "Tessera still holds a picture: {left:?}");

    center.post(
        swap_notice(Level::Success, SwapAnswer::Undo, &center.localizer)
            .with_applied_picture(picture_of("wide")),
    );
    wait_for("the receipt replaces the offer", limit, |seen| {
        taken(seen) && seen != offered
    });

    let lifetime = tessera_ui::notification::native_notice_lifetime(true);
    wait_for(
        "the receipt expires",
        lifetime + limit,
        <[Option<PathBuf>]>::is_empty,
    );
}
