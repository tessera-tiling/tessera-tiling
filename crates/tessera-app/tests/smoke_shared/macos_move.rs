// SPDX-License-Identifier: GPL-3.0-or-later

pub(super) fn precondition(original: bool) -> Option<&'static str> {
    use tessera_backend_macos::client::AxClient;
    // The notice scenarios arrange no window and check for themselves what they need.
    let notice = super::selected().contains("notice");
    if !notice && std::env::var("TESSERA_DISPOSABLE_DESKTOP").as_deref() != Ok("1") {
        return Some("needs TESSERA_DISPOSABLE_DESKTOP=1");
    }
    if !original {
        return None;
    }
    if std::env::var_os("TESSERA_VDISPLAY_BIN").is_none() {
        Some("needs TESSERA_VDISPLAY_BIN")
    } else if !tessera_backend_macos::client::SystemAxClient::new().is_process_trusted() {
        Some("this process has no Accessibility trust")
    } else {
        None
    }
}

pub(super) fn run() -> Option<String> {
    // The session of these scenarios arranges every window it finds, not only those of the test.
    use tessera_backend_test_support::live_session::needs_disposable_desktop;
    let asked = |name| super::selected() == name;
    #[path = "../smoke_macos/limit_gap.rs"]
    mod limit_gap;
    if asked("limit_gap_live") {
        needs_disposable_desktop("limit_gap_live");
        limit_gap::run();
        return None;
    }
    #[path = "../smoke_macos/macos_restore_live.rs"]
    mod macos_restore_live;
    if asked("put_windows_back_live") {
        macos_restore_live::run();
        return None;
    }
    #[path = "macos_windows_return.rs"]
    mod windows_return;
    if asked("windows_return") {
        needs_disposable_desktop("windows_return");
        windows_return::run();
        return None;
    }
    #[path = "../smoke_macos/system_notice_live.rs"]
    mod system_notice_live;
    if asked("system_notice_answers_live") {
        return system_notice_live::run();
    }
    #[path = "../smoke_macos/swap_offer_live.rs"]
    mod swap_offer_live;
    for case in ["swap_offer_live", "swap_card_live"] {
        if asked(case) {
            return swap_offer_live::run(case);
        }
    }

    use std::sync::Arc;
    use std::time::Duration;

    use tessera_app::wiring::{App, Input, preferences_model};
    use tessera_backend::BackendRegistry;
    use tessera_backend_macos::MacOsAxFactory;
    use tessera_backend_macos::client::{AxClient, SystemAxClient};
    use tessera_ui::PreferencesChange;

    // A name without a branch above must not start the scenario that moves windows.
    assert!(asked(super::MOVE), "no scenario for {}", super::selected());
    needs_disposable_desktop(super::MOVE);
    let Some(helper) = std::env::var_os("TESSERA_VDISPLAY_BIN") else {
        tessera_ui_test_support::test_support::test_env::unrun(
            super::MOVE,
            "TESSERA_VDISPLAY_BIN",
            "set it to the virtual display helper",
        );
        return None;
    };
    let client = Arc::new(SystemAxClient::new());
    if !client.is_process_trusted() {
        tessera_ui_test_support::test_support::test_env::unrun(
            super::MOVE,
            "Accessibility",
            "this process has no Accessibility trust",
        );
        return None;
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
    let missing_display = std::rc::Rc::new(std::cell::Cell::new(false));
    let unavailable = std::rc::Rc::clone(&missing_display);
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
                let Some(area) = client
                    .displays()
                    .expect("displays")
                    .into_iter()
                    .find(|d| !known.contains(&d.output_id))
                    .map(|d| d.full_area)
                else {
                    unavailable.set(true);
                    return;
                };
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
                assert!(
                    moved.result.is_ok(),
                    "monitor move failed: {:?}",
                    moved.result
                );
                let expected = session
                    .state()
                    .placements_for_output(tessera_core::OutputId::new(output))
                    .expect("destination placements")
                    .into_iter()
                    .find(|placement| placement.window == window.window_id)
                    .expect("moved window has a destination placement")
                    .frame;
                assert!(
                    area.intersection(expected).is_some(),
                    "selected output is not the virtual display: {expected:?}, {area:?}"
                );
                std::thread::sleep(Duration::from_secs(2));
                check_foreign();
                let after = client.window(window.window_id).expect("window after");
                assert!(
                    tessera_backend::inspection::matching_observed_frames(expected, after.frame),
                    "expected neutral frame {expected:?}, observed {:?}",
                    after.frame
                );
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
    if missing_display.get() {
        return Some("the virtual second display did not attach".to_owned());
    }
    match result.borrow_mut().take() {
        Some(Ok(())) => {
            println!("test live_move_window_to_monitor_through_the_areas_action ... ok");
            // The runner of the signed bundle reads the verdict from this line.
            println!("test result: ok. 1 passed; 0 failed");
        }
        Some(Err(message)) => panic!("{message}"),
        None => panic!("the AppKit loop ended before the check ran"),
    }
    None
}
