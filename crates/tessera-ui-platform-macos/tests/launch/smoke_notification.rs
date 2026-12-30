// SPDX-License-Identifier: GPL-3.0-or-later
//! A swap notice in the real Notification Center. `#[ignore]`: these cases show a banner, so they
//! run only inside the signed `app.tesseratiling.Smoke` bundle, through
//! `.github/workflows/packages/macos/smoke-test-runner.sh`. They never ask for a permission: without
//! it a case panics with `UNRUN` before it posts. They print nothing of other applications.

use std::path::PathBuf;
use std::ptr::NonNull;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use block2::RcBlock;
use objc2_app_kit::NSRunningApplication;
use objc2_application_services::AXUIElement;
use objc2_core_foundation::{CFArray, CFRetained, CFString, CFType, CGSize};
use objc2_foundation::{NSArray, NSString};
use objc2_user_notifications::{UNNotification, UNUserNotificationCenter};
use tessera_i18n::Localizer;
use tessera_ui::hud::{HudNotice, HudPictureSource, NoticeAction};
use tessera_ui::preferences::{LAYOUT_ENTRIES, SwapAnswer};
use tessera_ui::toolkit::component::{Level, TextRef};
use tessera_ui::toolkit::tray::notification_of;
use tessera_ui::tray::TrayAction;
use tessera_ui::{NativeNotificationBackend, NotificationAccess};
use tessera_ui_platform_macos::notification::UserNotificationCenterBackend;

/// The words of every notice of this file.
const TEXT: &str = "Tessera notification check";

/// The picture file of every notice of this bundle that Notification Center holds, `None` for a
/// notice without an attachment. The file is not read: once the system took it, it is the data of
/// another application, which macOS keeps from this process.
fn delivered() -> Vec<Option<PathBuf>> {
    let (tx, rx) = mpsc::channel();
    let on_notices = RcBlock::new(move |notices: NonNull<NSArray<UNNotification>>| {
        // SAFETY: the center passes a live array for the duration of the call.
        let notices = unsafe { notices.as_ref() };
        let pictures: Vec<Option<PathBuf>> = notices
            .iter()
            .map(|notice| {
                let attachments = notice.request().content().attachments();
                let path = attachments.iter().next()?.URL().path()?;
                Some(PathBuf::from(path.to_string()))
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
fn wait_for(
    what: &str,
    limit: Duration,
    wanted: impl Fn(&[Option<PathBuf>]) -> bool,
) -> Vec<Option<PathBuf>> {
    let deadline = Instant::now() + limit;
    loop {
        let seen = delivered();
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

/// Posts through the shipped backend; the receiver gets every action that a notice runs.
struct Center {
    backend: UserNotificationCenterBackend,
    localizer: Localizer,
    ran: mpsc::Sender<TrayAction>,
}

impl Center {
    fn new(pictures: PathBuf) -> (Self, mpsc::Receiver<TrayAction>) {
        let backend = UserNotificationCenterBackend::new(Arc::new(
            tessera_ui::application::UnsupportedOpener,
        ))
        .with_picture_directory(Some(pictures));
        assert_eq!(
            backend.access(),
            NotificationAccess::Granted,
            "UNRUN: this bundle may not show notices"
        );
        let (ran, actions) = mpsc::channel();
        let localizer = Localizer::with_locale("en");
        (
            Self {
                backend,
                localizer,
                ran,
            },
            actions,
        )
    }

    fn post(&self, notice: HudNotice) {
        let ran = self.ran.clone();
        self.backend
            .post(
                &notification_of("Tessera", notice),
                &self.localizer,
                Arc::new(move |action| {
                    let _ = ran.send(action);
                }),
            )
            .expect("Notification Center accepts the notice");
    }
}

impl Drop for Center {
    /// The test process ends before Tessera's own timer: nothing may stay behind.
    fn drop(&mut self) {
        UNUserNotificationCenter::currentNotificationCenter().removeAllDeliveredNotifications();
    }
}

/// One element that Notification Center draws, with the actions a person can run on it.
struct Drawn {
    element: CFRetained<AXUIElement>,
    role: String,
    words: String,
    size: Option<(f64, f64)>,
    actions: Vec<String>,
}

impl std::fmt::Display for Drawn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self {
            role,
            words,
            size,
            actions,
            ..
        } = self;
        write!(f, "{role} {words:?} {size:?} {actions:?}")
    }
}

// This crate does not enable the `AXValue` feature of the bindings, and only this reader needs it.
unsafe extern "C-unwind" {
    fn AXValueGetValue(value: &CFType, kind: u32, out: NonNull<std::ffi::c_void>) -> u8;
}
/// `kAXValueCGSizeType` of `AXValue.h`.
const SIZE_KIND: u32 = 2;

fn attribute(element: &AXUIElement, name: &str) -> Option<CFRetained<CFType>> {
    let mut out: *const CFType = std::ptr::null();
    // SAFETY: `out` outlives the call.
    let _ =
        unsafe { element.copy_attribute_value(&CFString::from_str(name), NonNull::from(&mut out)) };
    // SAFETY: "Copy" rule: a value that is there comes with one retain count.
    NonNull::new(out.cast_mut()).map(|value| unsafe { CFRetained::from_raw(value) })
}

fn members(array: CFRetained<CFArray>) -> Vec<CFRetained<CFType>> {
    // SAFETY: the arrays of the Accessibility API hold CF objects.
    let array = unsafe { CFRetained::cast_unchecked::<CFArray<CFType>>(array) };
    array.iter().collect()
}

fn text(element: &AXUIElement, name: &str) -> String {
    attribute(element, name)
        .and_then(|value| value.downcast_ref::<CFString>().map(ToString::to_string))
        .unwrap_or_default()
}

fn elements(element: &AXUIElement, name: &str) -> Vec<CFRetained<AXUIElement>> {
    attribute(element, name)
        .and_then(|value| value.downcast::<CFArray>().ok())
        .map(members)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|member| member.downcast::<AXUIElement>().ok())
        .collect()
}

fn collect(element: CFRetained<AXUIElement>, drawn: &mut Vec<Drawn>) {
    let size = attribute(&element, "AXSize").and_then(|value| {
        let mut size = CGSize::default();
        // SAFETY: the value of `AXSize` is an `AXValue`; `size` has the layout that the kind names
        // and outlives the call.
        let read = unsafe { AXValueGetValue(&value, SIZE_KIND, NonNull::from(&mut size).cast()) };
        (read != 0).then_some((size.width, size.height))
    });
    let mut names: *const CFArray = std::ptr::null();
    // SAFETY: `names` outlives the call.
    let _ = unsafe { element.copy_action_names(NonNull::from(&mut names)) };
    let actions = NonNull::new(names.cast_mut())
        // SAFETY: "Copy" rule, as above.
        .map(|names| members(unsafe { CFRetained::from_raw(names) }))
        .unwrap_or_default()
        .iter()
        .filter_map(|name| name.downcast_ref::<CFString>().map(ToString::to_string))
        .collect();
    let children = elements(&element, "AXChildren");
    drawn.push(Drawn {
        role: text(&element, "AXRole"),
        words: ["AXTitle", "AXDescription", "AXValue"]
            .map(|name| text(&element, name))
            .join(" "),
        size,
        actions,
        element,
    });
    for child in children {
        collect(child, drawn);
    }
}

/// What the search for the banner met, without a word of another application.
#[derive(Default)]
struct Search {
    banner: Vec<Drawn>,
    /// Notices of other senders, left unread.
    others: usize,
    /// Notices that name no sender, left unread.
    unnamed: usize,
}

/// The subroles of one notice, or of the notices of one sender stacked together.
const NOTICES: [&str; 4] = [
    "AXNotificationCenterBanner",
    "AXNotificationCenterAlert",
    "AXNotificationCenterBannerStack",
    "AXNotificationCenterAlertStack",
];

/// Reads only the shape of the tree until a notice names this bundle as its sender. macOS does not
/// document `AXStackingIdentifier`, so a notice without it stays unread.
fn search(element: CFRetained<AXUIElement>, found: &mut Search) {
    if NOTICES.contains(&text(&element, "AXSubrole").as_str()) {
        let sender = text(&element, "AXStackingIdentifier");
        if sender.contains("app.tesseratiling.Smoke") {
            let mut drawn = Vec::new();
            collect(element, &mut drawn);
            if drawn.iter().any(|one| one.words.contains(TEXT)) {
                found.banner = drawn;
            }
        } else if sender.is_empty() {
            found.unnamed += 1;
        } else {
            found.others += 1;
        }
        return;
    }
    for child in elements(&element, "AXChildren") {
        search(child, found);
    }
}

/// Tessera's notice as Notification Center draws it now. Only its windows are searched: its menu
/// bar names files of the person.
fn banner() -> Search {
    let id = NSString::from_str("com.apple.notificationcenterui");
    let mut found = Search::default();
    for app in NSRunningApplication::runningApplicationsWithBundleIdentifier(&id) {
        // SAFETY: a valid pid.
        let root = unsafe { AXUIElement::new_application(app.processIdentifier()) };
        // SAFETY: a live element and a positive timeout.
        let _ = unsafe { root.set_messaging_timeout(1.0) };
        for window in elements(&root, "AXWindows") {
            search(window, &mut found);
        }
    }
    found
}

/// Waits for the first thing that `find` picks from Tessera's notice.
fn look<T>(what: &str, find: impl Fn(&[Drawn]) -> Option<T>) -> T {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        let found = banner();
        if let Some(picked) = find(&found.banner) {
            return picked;
        }
        if Instant::now() >= deadline {
            assert!(
                !found.banner.is_empty() || !held_back_by_focus(),
                "UNRUN: a Focus mode is on, so macOS put the notice in the history without a banner"
            );
            assert!(
                !found.banner.is_empty() || found.unnamed == 0,
                "UNRUN: {} notices name no sender, so none of them was read",
                found.unnamed
            );
            let all: Vec<String> = found.banner.iter().map(ToString::to_string).collect();
            panic!(
                "{what} is not there; {} other notices, our notice:\n{}",
                found.others,
                all.join("\n")
            );
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Whether macOS wrote in its log that a Focus mode held back a notice of this bundle just now. No
/// public call answers that without one more permission. An unknown answer is a plain failure.
fn held_back_by_focus() -> bool {
    std::process::Command::new("/usr/bin/log")
        .args(["show", "--last", "20s", "--info", "--style", "compact"])
        .args([
            "--predicate",
            "subsystem == \"com.apple.donotdisturb\" AND eventMessage CONTAINS \"app.tesseratiling.Smoke\"",
        ])
        .output()
        .is_ok_and(|out| {
            String::from_utf8_lossy(&out.stdout).contains("interruptionSuppression: delay_delivery")
        })
}

/// Width over height of the picture as Tessera sends it.
const COMPARISON: f64 = 364. / 180.;

fn whole_comparison(drawn: &Drawn) -> bool {
    drawn.role == "AXImage"
        && drawn
            .size
            .is_some_and(|(width, height)| (width / height - COMPARISON).abs() < 0.05)
}

#[test]
#[ignore = "live session: shows and expands a system notice from the signed Smoke bundle"]
fn swap_picture_live_expansion_shows_the_whole_comparison_and_applies_nothing() {
    /// The system names this action in the language of the person.
    const EXPAND: [&str; 2] = ["show details", "mostrar detalhes"];
    assert!(
        tessera_ui_platform_macos::permission::accessibility_trusted(),
        "UNRUN: this bundle has no Accessibility permission"
    );
    let root = tempfile::tempdir().unwrap();
    let (center, actions) = Center::new(root.path().join("pictures"));
    center.post(offer(&center.localizer));
    look("the banner", |drawn| (!drawn.is_empty()).then_some(()));
    let compact = banner().banner;
    for one in &compact {
        println!("compact: {one}");
    }
    assert!(
        !compact.iter().any(whole_comparison),
        "the compact banner is not cut to the suggested layout"
    );
    let (element, action) = look("the action that expands the banner", |drawn| {
        drawn.iter().find_map(|one| {
            let action = one.actions.iter().find(|action| {
                let action = action.to_lowercase();
                EXPAND.iter().any(|name| action.contains(name))
            })?;
            Some((one.element.clone(), action.clone()))
        })
    });
    // SAFETY: a live element and one of its own actions.
    let code = unsafe { element.perform_action(&CFString::from_str(&action)) };
    println!("expand: {}", code.0);
    look("the whole comparison after the expansion", |drawn| {
        drawn.iter().any(whole_comparison).then_some(())
    });
    for one in banner().banner {
        println!("expanded: {one}");
    }
    assert!(
        actions.recv_timeout(Duration::from_secs(1)).is_err(),
        "the expansion ran the action of the notice"
    );
}

#[test]
#[ignore = "live session: shows a system notice from the signed Smoke bundle"]
fn swap_picture_native_moves_to_notification_center_and_expires() {
    let root = tempfile::tempdir().unwrap();
    let directory = root.path().join("pictures");
    let (center, actions) = Center::new(directory.clone());
    center.post(offer(&center.localizer));
    let taken =
        |seen: &[Option<PathBuf>]| matches!(seen, [Some(path)] if !path.starts_with(&directory));
    let limit = Duration::from_secs(5);
    let offered = wait_for("the system takes the comparison", limit, taken);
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
    assert!(actions.try_recv().is_err(), "nobody pressed the notice");
}
