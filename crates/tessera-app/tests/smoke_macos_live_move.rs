// SPDX-License-Identifier: GPL-3.0-or-later
//! macOS, live: the Areas page's "Move to monitor" action (`PreferencesChange::MoveWindowToMonitor`)
//! moves a real window to a second real (virtual) display and the AX frame lands there.
//! `harness = false`: AppKit display reads answer only on the process main thread.
//! Needs `TESSERA_VDISPLAY_BIN=<helper>` (scripts: `preferences_preview/vdisplay.m`), a logged-in
//! session and Accessibility trust for this process; otherwise it exits 3.
//! With the argument `windows_return` it runs the return of a window with its display instead.

use tessera_app::{StartupMode, platform};

#[path = "smoke_shared/notice.rs"]
mod notice_live;

fn main() {
    use tessera_ui_test_support::report::{Outcome, Report};
    const CASE: &str = "smoke_macos_live_move";
    let started = std::time::Instant::now();
    let Some(mut report) =
        Report::from_env("tessera-app::smoke_macos_live_move", &[CASE]).expect("open test report")
    else {
        return run(None, started);
    };
    let selected = std::env::args().nth(1);
    let original = !matches!(
        selected.as_deref(),
        Some("notice_card_focus_live" | "notice_buttons_live")
    );
    #[cfg(not(target_os = "macos"))]
    if !original && std::env::var("TESSERA_DISPOSABLE_DESKTOP").as_deref() != Ok("1") {
        report
            .case(
                CASE,
                Outcome::Unrun("needs TESSERA_DISPOSABLE_DESKTOP=1"),
                started.elapsed(),
            )
            .expect("write test report");
        return run(None, started);
    }
    #[cfg(not(target_os = "macos"))]
    if original {
        report
            .case(CASE, Outcome::Unrun("needs macOS"), started.elapsed())
            .expect("write test report");
        return run(None, started);
    }
    #[cfg(target_os = "macos")]
    if original {
        use tessera_backend_macos::client::AxClient;
        let reason = if std::env::var_os("TESSERA_VDISPLAY_BIN").is_none() {
            Some("needs TESSERA_VDISPLAY_BIN")
        } else if !tessera_backend_macos::client::SystemAxClient::new().is_process_trusted() {
            Some("this process has no Accessibility trust")
        } else {
            None
        };
        if let Some(reason) = reason {
            report
                .case(CASE, Outcome::Unrun(reason), started.elapsed())
                .expect("write test report");
            return run(None, started);
        }
    }
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        run(Some(&mut report), started)
    })) {
        Ok(()) => {
            let outcome = if original && selected.as_deref() != Some("windows_return") {
                Outcome::Unrun("move result is not asserted")
            } else {
                Outcome::Passed
            };
            report
                .case(CASE, outcome, started.elapsed())
                .expect("write test report");
        }
        Err(panic) => {
            let reason = panic
                .downcast_ref::<String>()
                .map(String::as_str)
                .or_else(|| panic.downcast_ref::<&str>().copied())
                .unwrap_or("test panicked");
            report
                .case(CASE, Outcome::Failed(reason), started.elapsed())
                .expect("write test report");
            std::panic::resume_unwind(panic);
        }
    }
}

fn run(
    mut report: Option<&mut tessera_ui_test_support::report::Report>,
    started: std::time::Instant,
) {
    let on_unavailable = || {
        if let Some(report) = &mut report {
            report
                .case(
                    "smoke_macos_live_move",
                    tessera_ui_test_support::report::Outcome::Unrun(
                        "cannot observe the active witness window",
                    ),
                    started.elapsed(),
                )
                .expect("write test report");
        }
    };
    match std::env::args().nth(1).as_deref() {
        Some("notice_card_focus_live") => notice_live::run(true, on_unavailable),
        Some("notice_buttons_live") => notice_live::run(false, on_unavailable),
        _ => original_scenario(),
    }
}

#[cfg(target_os = "macos")]
fn original_scenario() {
    #[path = "smoke_shared/macos_windows_return.rs"]
    mod windows_return;
    if std::env::args().any(|argument| argument == "windows_return") {
        return windows_return::run();
    }

    use std::sync::Arc;
    use std::time::Duration;

    use tessera_app::wiring::{App, Input, preferences_model};
    use tessera_backend::BackendRegistry;
    use tessera_backend_macos::MacOsAxFactory;
    use tessera_backend_macos::client::{AxClient, SystemAxClient};
    use tessera_ui::PreferencesChange;

    let Some(helper) = std::env::var_os("TESSERA_VDISPLAY_BIN") else {
        tessera_ui_test_support::test_support::test_env::unrun(
            "smoke_macos_live_move",
            "TESSERA_VDISPLAY_BIN",
            "set it to the virtual display helper",
        );
        return;
    };
    let client = Arc::new(SystemAxClient::new());
    if !client.is_process_trusted() {
        tessera_ui_test_support::test_support::test_env::unrun(
            "smoke_macos_live_move",
            "Accessibility",
            "this process has no Accessibility trust",
        );
        return;
    }
    let dir = tempfile::tempdir().expect("config dir");
    let path = dir.path().join("tessera.yml");
    let factory: &'static _ = Box::leak(Box::new(MacOsAxFactory::new(Arc::clone(&client))));
    let registry = BackendRegistry::new().register(factory);

    let known: Vec<_> = client
        .displays()
        .expect("displays")
        .into_iter()
        .map(|d| d.output_id)
        .collect();
    let mut display = tessera_backend_test_support::own_windows::OwnWindows::default();
    display.start(
        std::process::Command::new(helper)
            .args(["1920", "1080", "40"])
            .stdout(std::process::Stdio::null()),
    );
    let title = format!(
        "tessera-test-{}-{}-move",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    );
    let mut windows = tessera_backend_test_support::own_windows::OwnWindows::default();
    let own = windows.open(&[&title]);
    let mut foreign_windows = tessera_backend_test_support::own_windows::OwnWindows::default();
    let foreign_pid = foreign_windows.open(&["tessera-foreign-osascript"]);
    // AppKit refreshes its screen list only on a running loop: the checks run inside it, a few
    // seconds after the display and the window appear.
    let adapter = std::rc::Rc::new(tessera_ui_macos::AppKitRuntimeAdapter::new());
    let quitter = std::rc::Rc::clone(&adapter);
    let result = std::rc::Rc::new(std::cell::RefCell::new(None::<Result<(), String>>));
    let done = std::rc::Rc::clone(&result);
    use tessera_ui::Timers;
    adapter.once_after(
        Duration::from_secs(8),
        Box::new(move || {
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let all = client.windows().expect("windows");
                let window = all
                    .iter()
                    .find(|w| w.pid == Some(own))
                    .expect("fixture window is open");
                assert_eq!(window.title, title, "fixture window title");
                let foreign = all
                    .iter()
                    .find(|w| w.pid == Some(foreign_pid))
                    .expect("foreign osascript window is open");
                assert_eq!(
                    foreign.app_id, window.app_id,
                    "foreign witness must share the osascript identity"
                );

                let foreign_frame = foreign.frame;
                let check_foreign = || {
                    assert_eq!(
                        client
                            .windows()
                            .expect("windows")
                            .into_iter()
                            .find(|window| window.pid == Some(foreign_pid)
                                && window.title == "tessera-foreign-osascript")
                            .expect("foreign window")
                            .frame,
                        foreign_frame,
                        "foreign osascript window moved"
                    )
                };
                std::fs::write(
                    &path,
                    tessera_backend_test_support::own_windows::tiles_only_titles(
                        &window.app_id,
                        &[&title],
                    ),
                )
                .expect("config");
                let (mut session, _) =
                    App::load_with_registry(path, "en", &registry).expect("session");
                check_foreign();
                for _ in 0..30 {
                    assert!(session.handle(Input::Tick).result.is_ok());
                    check_foreign();
                    std::thread::sleep(Duration::from_millis(150));
                }
                let area = client
                    .displays()
                    .expect("displays")
                    .into_iter()
                    .find(|d| !known.contains(&d.output_id))
                    .expect("the virtual display is attached")
                    .full_area;
                // Start on the built-in display, so landing on the other one proves the move.
                client
                    .set_position(window.window_id, 60, 60)
                    .expect("the window is placed on the built-in display");
                std::thread::sleep(Duration::from_secs(1));
                let before = client.window(window.window_id).expect("window before");
                assert!(
                    before.frame.x() < area.x(),
                    "the window starts off the second display: {:?}",
                    before.frame
                );
                for _ in 0..10 {
                    assert!(session.handle(Input::Tick).result.is_ok());
                    check_foreign();
                }
                // The destination is the one monitor the session offers that is not the built-in display.
                let model = preferences_model(&session);
                let output = model
                    .monitor_move_targets
                    .iter()
                    .find(|(_, name)| !name.starts_with("Built-in"))
                    .map(|(id, _)| *id)
                    .unwrap_or_else(|| {
                        panic!(
                            "no second monitor offered: {:?}",
                            model.monitor_move_targets
                        )
                    });
                for d in client.displays().expect("displays") {
                    println!(
                        "live: display {:?} work {:?} scale {:?}",
                        d.name, d.work_area, d.scale
                    );
                }
                println!(
                    "live: session outputs {:?} work areas {:?}",
                    session.state().ordered_outputs(),
                    session.state().work_areas().keys().collect::<Vec<_>>()
                );
                let moved =
                    session.handle(Input::Preferences(PreferencesChange::MoveWindowToMonitor {
                        window: window.window_id,
                        output,
                    }));
                std::thread::sleep(Duration::from_secs(2));
                check_foreign();
                let after = client.window(window.window_id).expect("window after");
                println!(
                    "live: move ok={} window {:?} -> {:?}, display {:?}",
                    moved.result.is_ok(),
                    before.frame,
                    after.frame,
                    area
                );
            }))
            .map_err(|panic| {
                panic
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                    .unwrap_or_default()
            });
            *done.borrow_mut() = Some(outcome);
            quitter.quit();
        }),
    );
    use tessera_ui::AppLifecycle;
    adapter.run(&[]);
    drop(foreign_windows);
    drop(windows);
    drop(display);
    match result.borrow_mut().take() {
        Some(Ok(())) => {
            println!("test live_move_window_to_monitor_through_the_areas_action ... ok")
        }
        Some(Err(message)) => panic!("{message}"),
        None => panic!("the AppKit loop ended before the check ran"),
    }
}

#[cfg(not(target_os = "macos"))]
fn original_scenario() {
    tessera_ui_test_support::test_support::test_env::unrun(
        "smoke_macos_live_move",
        "macOS",
        "needs macOS",
    );
}
