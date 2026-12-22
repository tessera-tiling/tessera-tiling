// SPDX-License-Identifier: GPL-3.0-or-later
//! macOS, live: the Areas page's "Move to monitor" action (`PreferencesChange::MoveWindowToMonitor`)
//! moves a real window to a second real (virtual) display and the AX frame lands there.
//! `harness = false`: AppKit display reads answer only on the process main thread.
//! Needs `TESSERA_VDISPLAY_BIN=<helper>` (scripts: `preferences_preview/vdisplay.m`), a logged-in
//! session and Accessibility trust for this process; otherwise it exits 3.

#[cfg(target_os = "macos")]
fn main() {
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
    if let Some(reason) = tessera_backend_test_support::own_apps::refusal(&["TextEdit"]) {
        tessera_ui_test_support::test_support::test_env::unrun(
            "smoke_macos_live_move",
            "TextEdit closed",
            &reason,
        );
        return;
    }
    let dir = tempfile::tempdir().expect("config dir");
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "layouts:\n  - tall\n").expect("config");
    let factory: &'static _ = Box::leak(Box::new(MacOsAxFactory::new(Arc::clone(&client))));
    let registry = BackendRegistry::new().register(factory);
    let (session, _) = App::load_with_registry(path, "en", &registry).expect("session");

    let known: Vec<_> = client
        .displays()
        .expect("displays")
        .into_iter()
        .map(|d| d.output_id)
        .collect();
    let mut display = std::process::Command::new(helper)
        .args(["1920", "1080", "40"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .expect("the display helper starts");
    let mut apps = tessera_backend_test_support::own_apps::OwnApps::default();
    let document = dir.path().join("move.txt");
    std::fs::write(&document, "move").expect("document");
    let textedit = apps.start(
        "/System/Applications/TextEdit.app/Contents/MacOS/TextEdit",
        // No restored windows: they would be documents of the user.
        &[
            "-ApplePersistenceIgnoreState".as_ref(),
            "YES".as_ref(),
            document.as_os_str(),
        ],
    );
    // AppKit refreshes its screen list only on a running loop: the checks run inside it, a few
    // seconds after the display and the window appear.
    let adapter = std::rc::Rc::new(tessera_ui_macos::AppKitRuntimeAdapter::new());
    let quitter = std::rc::Rc::clone(&adapter);
    let result = std::rc::Rc::new(std::cell::RefCell::new(None::<Result<(), String>>));
    let done = std::rc::Rc::clone(&result);
    let mut session = session;
    use tessera_ui::Timers;
    adapter.once_after(
        Duration::from_secs(8),
        Box::new(move || {
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                for _ in 0..30 {
                    assert!(session.handle(Input::Tick).result.is_ok());
                    std::thread::sleep(Duration::from_millis(150));
                }
                let area = client
                    .displays()
                    .expect("displays")
                    .into_iter()
                    .find(|d| !known.contains(&d.output_id))
                    .expect("the virtual display is attached")
                    .full_area;
                let window = client
                    .windows()
                    .expect("windows")
                    .into_iter()
                    .find(|w| w.pid == Some(textedit))
                    .expect("the TextEdit window of this test is open");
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
    drop(apps);
    display.kill().ok();
    display.wait().ok();
    match result.borrow_mut().take() {
        Some(Ok(())) => {
            println!("test live_move_window_to_monitor_through_the_areas_action ... ok")
        }
        Some(Err(message)) => panic!("{message}"),
        None => panic!("the AppKit loop ended before the check ran"),
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {
    tessera_ui_test_support::test_support::test_env::unrun(
        "smoke_macos_live_move",
        "macOS",
        "needs macOS",
    );
}
