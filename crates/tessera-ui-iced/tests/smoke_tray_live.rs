// SPDX-License-Identifier: GPL-3.0-or-later
//! Live tray and notifier acceptance (iced task 5.2): the iced runtime's own `create_tray` and
//! `create_notifier` run on the session, and what the platform shows is read back from the
//! platform's registry (the StatusNotifierWatcher on Linux, the status-bar window on macOS, the
//! notification-area rectangle on Windows), never from the iced crate's own bookkeeping.
//!
//! The expected answer comes from the session, not from the run: where the session has a tray
//! host the tray must appear, be updated and go away; where it has none (stock GNOME without an
//! AppIndicator host) the runtime must refuse with a typed `TrayError`. A check that cannot
//! learn what the session offers prints `UNRUN`; UNRUN is never a pass. No harness: AppKit wants
//! the main thread.

use std::process::ExitCode;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::TrayHost;
use tessera_ui::hud::{HudMessage, HudNotice, HudPlacement, NativeWindow};
use tessera_ui::notification::NotificationError;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::tray::tray_menu;
use tessera_ui::tray::{TrayError, TrayHandle, TrayMenuModel};
use tessera_ui_iced::IcedRuntime;
use tessera_ui_iced::runtime::IcedRenderer;

#[cfg(target_os = "macos")]
#[path = "smoke_tray_live/app_start.rs"]
mod app_start;

/// How long the platform gets to show or drop the icon.
const APPEAR: Duration = Duration::from_secs(15);

/// What a session's notification service does with a notice.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
enum Notify {
    Delivers,
    Refuses,
}

#[derive(Clone, Copy, PartialEq)]
enum Outcome {
    Pass,
    Fail,
    Unrun,
}

struct Check {
    outcome: Outcome,
    name: &'static str,
    detail: String,
}

fn check(outcome: Outcome, name: &'static str, detail: impl Into<String>) -> Check {
    Check {
        outcome,
        name,
        detail: detail.into(),
    }
}

fn verdict(ok: bool) -> Outcome {
    if ok { Outcome::Pass } else { Outcome::Fail }
}

/// Polls `probe` until it answers `want` or `APPEAR` ends; `None` when the probe cannot tell.
fn settle(want: bool, probe: impl Fn() -> Option<bool>) -> Option<bool> {
    let start = Instant::now();
    loop {
        let seen = probe()?;
        if seen == want || start.elapsed() > APPEAR {
            return Some(seen);
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn runtime() -> IcedRuntime {
    IcedRuntime::new(
        IcedRenderer::Wgpu,
        HudPlacement::WindowManager(NativeWindow {
            id: 0,
            width: 0,
            height: 0,
        }),
    )
}

/// The whole session run, on the thread the platform wants the tray created on.
fn session_run(runtime: &IcedRuntime) -> Vec<Check> {
    let mut checks = vec![check(Outcome::Pass, "session", session::facts())];
    let model = TrayMenuModel::new(
        true,
        LayoutId::Tall,
        vec![LayoutId::Tall, LayoutId::Wide, LayoutId::Maximized],
    );
    let tree = tray_menu(&model);
    let localizer = Arc::new(Localizer::with_locale("en"));
    let expected = session::tray_expected();
    let created = runtime.create_tray(
        model.icon(),
        &tree,
        Arc::clone(&localizer),
        Arc::new(|_| {}),
        DrawnValues::DEFAULT,
    );
    match (expected, created) {
        (Some(true), Ok(handle)) => {
            checks.extend(supported_tray(runtime, handle, &model, &localizer));
            return checks;
        }
        (Some(true), Err(error)) => checks.push(check(
            Outcome::Fail,
            "tray",
            format!("the session has a tray host but the runtime refused: {error:?}"),
        )),
        (Some(false), Err(TrayError::SpawnFailed(_) | TrayError::ServiceUnavailable(_))) => {
            checks.push(check(
                Outcome::Pass,
                "tray refused",
                "the session has no tray host and the runtime answered a typed refusal",
            ));
        }
        (Some(false), Err(error)) => checks.push(check(
            Outcome::Fail,
            "tray refused",
            format!("untyped for a missing host: {error:?}"),
        )),
        (Some(false), Ok(handle)) => {
            let _ = handle.shutdown();
            checks.push(check(
                Outcome::Fail,
                "tray refused",
                "the session has no tray host yet the runtime reported a tray",
            ));
        }
        (None, result) => {
            if let Ok(handle) = result {
                let _ = handle.shutdown();
            }
            checks.push(check(
                Outcome::Unrun,
                "tray",
                "the session's tray host could not be read",
            ));
        }
    }
    checks.push(notifier(runtime, &localizer));
    checks
}

/// The tray is shown, updated, serves the notifier (Windows delivers through the icon) and goes.
fn supported_tray(
    runtime: &IcedRuntime,
    handle: Box<dyn TrayHandle>,
    model: &TrayMenuModel,
    localizer: &Arc<Localizer>,
) -> Vec<Check> {
    let mut checks = Vec::new();
    checks.push(match settle(true, session::tray_registered) {
        Some(seen) => check(
            verdict(seen),
            "tray shown",
            "the platform lists the runtime's icon",
        ),
        None => check(
            Outcome::Unrun,
            "tray shown",
            "the platform registry is unreadable",
        ),
    });
    let tree = tray_menu(model);
    let updated = handle.update(model.icon(), &tree, &DrawnValues::DEFAULT);
    let relocalized = handle.set_localizer(Arc::clone(localizer));
    checks.push(check(
        verdict(updated.is_ok() && relocalized.is_ok()),
        "tray update",
        format!("update {updated:?}, localizer {relocalized:?}"),
    ));
    checks.push(notifier(runtime, localizer));
    let shutdown = handle.shutdown();
    checks.push(check(
        verdict(shutdown.is_ok()),
        "tray shutdown",
        format!("{shutdown:?}"),
    ));
    checks.push(match settle(false, session::tray_registered) {
        Some(seen) => check(
            verdict(!seen),
            "tray removed",
            "the platform no longer lists the icon",
        ),
        None => check(
            Outcome::Unrun,
            "tray removed",
            "the platform registry is unreadable",
        ),
    });
    checks
}

fn notifier(runtime: &IcedRuntime, localizer: &Localizer) -> Check {
    let strategy = runtime.create_notifier(DrawnValues::DEFAULT, std::sync::Arc::new(|_| {}));
    let notice = HudNotice::new(HudMessage::WindowCount(3), localizer);
    let Some(expected) = session::notifier_expected() else {
        return check(
            Outcome::Unrun,
            "notifier",
            "the session's notification service could not be read",
        );
    };
    let delivered = strategy.try_deliver("Tessera", &notice);
    match (expected, delivered) {
        (Notify::Delivers, Ok(())) => check(
            Outcome::Pass,
            "notifier delivered",
            "the platform accepted the notification",
        ),
        (Notify::Refuses, Err(error)) if session::typed_refusal(&error) => check(
            Outcome::Pass,
            "notifier refused",
            format!("typed refusal the platform gives here: {error:?}"),
        ),
        // The toast service needs the app's registration (an installed AppUserModelID shortcut);
        // a bare test binary has none and the registration is not this run's to make.
        (Notify::Delivers, Err(NotificationError::DeliveryFailed(reason)))
            if cfg!(windows) && reason.contains("Class not registered") =>
        {
            check(
                Outcome::Unrun,
                "notifier",
                format!("no toast registration for this binary: {reason}"),
            )
        }
        (_, result) => check(
            Outcome::Fail,
            "notifier",
            format!("expected {expected:?}, got {result:?}"),
        ),
    }
}

/// Prints one line per check and the exit code the run ends with.
fn report(
    checks: &[Check],
    report: &mut Option<tessera_ui_test_support::report::Report>,
    started: Instant,
) -> i32 {
    let failed = checks.iter().filter(|c| c.outcome == Outcome::Fail).count();
    let unrun = checks
        .iter()
        .filter(|c| c.outcome == Outcome::Unrun)
        .count();
    for check in checks {
        let word = match check.outcome {
            Outcome::Pass => "PASS",
            Outcome::Fail => "FAIL",
            Outcome::Unrun => "UNRUN",
        };
        println!("{word} tray_live: {}: {}", check.name, check.detail);
    }
    println!(
        "tray_live: {} checks, {failed} failed, {unrun} unrun",
        checks.len()
    );
    if let Some(report) = report {
        use tessera_ui_test_support::report::Outcome as ResultOutcome;
        let first = checks
            .iter()
            .find(|c| c.outcome == Outcome::Fail)
            .or_else(|| checks.iter().find(|c| c.outcome == Outcome::Unrun));
        let reason = first.map(|c| format!("{}: {}", c.name, c.detail));
        let outcome = match first {
            Some(c) if c.outcome == Outcome::Fail => {
                ResultOutcome::Failed(reason.as_deref().unwrap())
            }
            Some(_) => ResultOutcome::Unrun(reason.as_deref().unwrap()),
            None => ResultOutcome::Passed,
        };
        report
            .case(
                &tessera_ui_test_support::report::scenario("smoke_tray_live"),
                outcome,
                started.elapsed(),
            )
            .expect("write test report");
    }
    i32::from(failed != 0)
}

#[cfg(target_os = "macos")]
fn main() -> ExitCode {
    use std::rc::Rc;

    let started = Instant::now();
    let mut report_file = tessera_ui_test_support::report::Report::from_env(
        "tessera-ui-iced::smoke_tray_live",
        &[&tessera_ui_test_support::report::scenario(
            "smoke_tray_live",
        )],
    )
    .expect("open test report");
    if std::env::var("TESSERA_DISPOSABLE_DESKTOP").as_deref() != Ok("1")
        && let Some(report) = &mut report_file
    {
        report
            .case(
                &tessera_ui_test_support::report::scenario("smoke_tray_live"),
                tessera_ui_test_support::report::Outcome::Unrun(
                    "needs TESSERA_DISPOSABLE_DESKTOP=1",
                ),
                started.elapsed(),
            )
            .expect("write test report");
    }
    tessera_ui_test_support::test_support::test_env::needs_disposable_desktop("smoke_tray_live");
    let runtime = Rc::new(runtime());
    let held = Rc::clone(&runtime);
    let report_file = Rc::new(std::cell::RefCell::new(report_file));
    let callback_report = Rc::clone(&report_file);
    let started_app = app_start::requested(&runtime);
    let wait = started_app
        .as_ref()
        .map_or(Duration::from_secs(2), |_| app_start::OPEN);
    // The status item is AppKit's: it is created and read on the main thread, inside the daemon.
    tessera_ui::Timers::once_after(
        &*runtime,
        wait,
        Box::new(move || {
            let checks = started_app.map_or_else(|| session_run(&held), app_start::checks);
            std::process::exit(report(&checks, &mut callback_report.borrow_mut(), started))
        }),
    );
    let code = tessera_ui::AppLifecycle::run(&*runtime, &[]);
    if let Some(report) = &mut *report_file.borrow_mut() {
        report
            .case(
                &tessera_ui_test_support::report::scenario("smoke_tray_live"),
                tessera_ui_test_support::report::Outcome::Failed(
                    "daemon exited before the check ran",
                ),
                started.elapsed(),
            )
            .expect("write test report");
    }
    println!("FAIL tray_live: the daemon exited ({code}) before the check ran");
    ExitCode::FAILURE
}

#[cfg(not(target_os = "macos"))]
fn main() -> ExitCode {
    let started = Instant::now();
    let mut report_file = tessera_ui_test_support::report::Report::from_env(
        "tessera-ui-iced::smoke_tray_live",
        &[&tessera_ui_test_support::report::scenario(
            "smoke_tray_live",
        )],
    )
    .expect("open test report");
    if !session::available() {
        if let Some(report) = &mut report_file {
            report
                .case(
                    &tessera_ui_test_support::report::scenario("smoke_tray_live"),
                    tessera_ui_test_support::report::Outcome::Unrun("no desktop session"),
                    started.elapsed(),
                )
                .expect("write test report");
        }
        println!("UNRUN tray_live: no desktop session");
        return ExitCode::SUCCESS;
    }
    ExitCode::from(
        u8::try_from(report(&session_run(&runtime()), &mut report_file, started)).unwrap_or(1),
    )
}

#[cfg(target_os = "linux")]
mod session {
    use std::process::Command;

    use super::Notify;
    use tessera_ui::notification::NotificationError;

    const WATCHER: &str = "org.kde.StatusNotifierWatcher";
    const NOTIFICATIONS: &str = "org.freedesktop.Notifications";

    pub fn available() -> bool {
        std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_some()
            || std::env::var_os("XDG_RUNTIME_DIR").is_some()
    }

    pub fn facts() -> String {
        let var = |name| std::env::var(name).unwrap_or_else(|_| "-".into());
        format!(
            "linux desktop={} session={} watcher={:?} notifications={:?}",
            var("XDG_CURRENT_DESKTOP"),
            var("XDG_SESSION_TYPE"),
            name_has_owner(WATCHER),
            name_has_owner(NOTIFICATIONS),
        )
    }

    fn busctl(args: &[&str]) -> Option<String> {
        let out = Command::new("busctl")
            .arg("--user")
            .args(args)
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
    }

    fn name_has_owner(name: &str) -> Option<bool> {
        let out = busctl(&[
            "call",
            "org.freedesktop.DBus",
            "/org/freedesktop/DBus",
            "org.freedesktop.DBus",
            "NameHasOwner",
            "s",
            name,
        ])?;
        Some(out.trim() == "b true")
    }

    /// A StatusNotifierWatcher on the bus means a host the item can show in.
    pub fn tray_expected() -> Option<bool> {
        name_has_owner(WATCHER)
    }

    pub fn tray_registered() -> Option<bool> {
        let items = busctl(&[
            "get-property",
            WATCHER,
            "/StatusNotifierWatcher",
            WATCHER,
            "RegisteredStatusNotifierItems",
        ])?;
        let ours = format!("StatusNotifierItem-{}-", std::process::id());
        Some(items.contains(&ours))
    }

    pub fn notifier_expected() -> Option<Notify> {
        name_has_owner(NOTIFICATIONS).map(|owned| {
            if owned {
                Notify::Delivers
            } else {
                Notify::Refuses
            }
        })
    }

    pub fn typed_refusal(error: &NotificationError) -> bool {
        matches!(
            error,
            NotificationError::DeliveryFailed(_)
                | NotificationError::UnsupportedPlatform
                | NotificationError::ServerSilent
        )
    }
}

#[cfg(target_os = "macos")]
mod session {
    use super::Notify;
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    use tessera_ui::notification::NotificationError;

    /// `NSStatusWindowLevel`: the level AppKit gives the window of a status item.
    const STATUS_LEVEL: isize = 25;

    pub fn facts() -> String {
        format!("macos pid={}", std::process::id())
    }

    /// The menu bar is always there on a macOS user session.
    pub fn tray_expected() -> Option<bool> {
        Some(true)
    }

    pub fn tray_registered() -> Option<bool> {
        let app = NSApplication::sharedApplication(MainThreadMarker::new()?);
        Some(
            app.windows()
                .iter()
                .any(|window| window.level() == STATUS_LEVEL && window.isVisible()),
        )
    }

    /// A bare test binary has no app bundle, so the user notification centre refuses it; the
    /// signed-bundle delivery needs a permission grant this run must not ask for.
    pub fn notifier_expected() -> Option<Notify> {
        Some(Notify::Refuses)
    }

    pub fn typed_refusal(error: &NotificationError) -> bool {
        matches!(error, NotificationError::NoAppBundle)
    }
}

#[cfg(target_os = "windows")]
mod session {
    use super::Notify;
    use tessera_ui::notification::NotificationError;
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::UI::Shell::{NOTIFYICONIDENTIFIER, Shell_NotifyIconGetRect};
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetWindowThreadProcessId};
    use windows::core::{PCWSTR, w};

    pub fn available() -> bool {
        true
    }

    pub fn facts() -> String {
        format!("windows pid={}", std::process::id())
    }

    /// The notification area is the shell's; a logged-on desktop always has it.
    pub fn tray_expected() -> Option<bool> {
        Some(true)
    }

    /// The icon is listed when the shell can place its rectangle: the host window of the
    /// process owns icon 1. Other processes' host windows share the title, so the search skips
    /// them.
    pub fn tray_registered() -> Option<bool> {
        let mut host = HWND::default();
        loop {
            // SAFETY: plain lookup of the next top-level window with this title after `host`.
            host = unsafe {
                FindWindowExW(None, Some(host), PCWSTR::null(), w!("windows-notifyicon"))
            }
            .unwrap_or_default();
            if host.0.is_null() {
                return Some(false);
            }
            let mut pid = 0;
            // SAFETY: `host` is a window handle the search just returned.
            unsafe { GetWindowThreadProcessId(host, Some(&mut pid)) };
            if pid == std::process::id() {
                break;
            }
        }
        let id = NOTIFYICONIDENTIFIER {
            cbSize: std::mem::size_of::<NOTIFYICONIDENTIFIER>() as u32,
            hWnd: host,
            uID: 1,
            ..Default::default()
        };
        // SAFETY: `id` names a live window and is the size `cbSize` says.
        let rect: Result<RECT, _> = unsafe { Shell_NotifyIconGetRect(&id) };
        Some(rect.is_ok_and(|rect| rect.right > rect.left))
    }

    pub fn notifier_expected() -> Option<Notify> {
        Some(Notify::Delivers)
    }

    pub fn typed_refusal(_error: &NotificationError) -> bool {
        false
    }
}
