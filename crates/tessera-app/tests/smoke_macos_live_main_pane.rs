// SPDX-License-Identifier: GPL-3.0-or-later
//! macOS, live: a Preferences main-pane change retiles three real windows once and survives a restart.
//! `harness = false`: AppKit display reads answer only on the process main thread.
//! Needs a logged-in session and Accessibility trust for this process; otherwise it prints `UNRUN`.

#[cfg(target_os = "macos")]
fn main() {
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use tessera_app::wiring::{App, Input};
    use tessera_backend::BackendRegistry;
    use tessera_backend_macos::MacOsAxFactory;
    use tessera_backend_macos::client::{AxClient, SystemAxClient};
    use tessera_core::geometry::Rect;
    use tessera_ui::PreferencesChange;

    let client = Arc::new(SystemAxClient::new());
    if !client.is_process_trusted() {
        tessera_ui_test_support::test_support::test_env::unrun(
            "smoke_macos_live_main_pane",
            "Accessibility",
            "this process has no Accessibility trust",
        );
        return;
    }
    if let Some(reason) = tessera_backend_test_support::own_apps::refusal(&["TextEdit"]) {
        tessera_ui_test_support::test_support::test_env::unrun(
            "smoke_macos_live_main_pane",
            "TextEdit closed",
            &reason,
        );
        return;
    }
    let dir = tempfile::tempdir().expect("config dir");
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "tiling-enabled: true\nlayouts:\n  - tall\n").expect("config");
    let factory: &'static _ = Box::leak(Box::new(MacOsAxFactory::new(Arc::clone(&client))));
    let registry = BackendRegistry::new().register(factory);
    let (session, _) = App::load_with_registry(path.clone(), "en", &registry).expect("session");

    let apps = std::rc::Rc::new(std::cell::RefCell::new(
        tessera_backend_test_support::own_apps::OwnApps::default(),
    ));
    for name in ["pane-a", "pane-b", "pane-c"] {
        let file = dir.path().join(format!("{name}.txt"));
        std::fs::write(&file, name).expect("document");
        apps.borrow_mut().start(
            "/System/Applications/TextEdit.app/Contents/MacOS/TextEdit",
            // No restored windows: they would be documents of the user.
            &[
                "-ApplePersistenceIgnoreState".as_ref(),
                "YES".as_ref(),
                file.as_os_str(),
            ],
        );
    }

    let adapter = std::rc::Rc::new(tessera_ui_macos::AppKitRuntimeAdapter::new());
    let quitter = std::rc::Rc::clone(&adapter);
    let result = std::rc::Rc::new(std::cell::RefCell::new(None::<Result<(), String>>));
    let done = std::rc::Rc::clone(&result);
    let mut session = session;
    let own = std::rc::Rc::clone(&apps);
    use tessera_ui::Timers;
    adapter.once_after(
        Duration::from_secs(8),
        Box::new(move || {
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                // Listed again at every read, by title: TextEdit can replace a document's window
                // while it loads, which leaves an earlier id `InvalidUiElement`.
                let frames = || -> Vec<(String, Rect)> {
                    let mut panes: Vec<(String, Rect)> = client
                        .windows()
                        .expect("windows")
                        .into_iter()
                        .filter(|w| own.borrow().owns(w.pid) && w.title.starts_with("pane-"))
                        .map(|w| (w.title, w.frame))
                        .collect();
                    panes.sort_by(|a, b| a.0.cmp(&b.0));
                    panes
                };
                // Other apps' windows are tiled too, so the three TextEdit frames are compared with
                // each other, not against a fixed column count.
                let settle = |session: &mut App,
                              differ_from: Option<&[(String, Rect)]>|
                 -> Vec<(String, Rect)> {
                    let deadline = Instant::now() + Duration::from_secs(20);
                    let mut last = Vec::new();
                    let mut stable = 0;
                    loop {
                        assert!(session.handle(Input::Tick).result.is_ok());
                        std::thread::sleep(Duration::from_millis(150));
                        let now = frames();
                        stable = if now.len() == 3 && now == last {
                            stable + 1
                        } else {
                            0
                        };
                        if stable >= 4 && differ_from.is_none_or(|from| now != from) {
                            return now;
                        }
                        last = now;
                        assert!(
                            Instant::now() < deadline,
                            "frames never settled (from {differ_from:?}): {last:?}"
                        );
                    }
                };

                let before = settle(&mut session, None);
                let changed =
                    session.handle(Input::Preferences(PreferencesChange::SetMainPaneCount(2)));
                assert!(changed.result.is_ok(), "{:?}", changed.result);
                let retiled = settle(&mut session, Some(&before));
                for _ in 0..13 {
                    assert!(session.handle(Input::Tick).result.is_ok());
                    std::thread::sleep(Duration::from_millis(150));
                }
                assert_eq!(
                    frames(),
                    retiled,
                    "the windows moved again after the retile"
                );
                // A new session may order the windows differently, and a window's height floor
                // moves with it, so the restart is compared on the columns: how many visible
                // windows share each left edge and width.
                let slots = || {
                    let mut slots: Vec<(i32, u32)> = client
                        .windows()
                        .expect("windows")
                        .into_iter()
                        .filter(|w| !w.minimized && !w.off_space)
                        .map(|w| (w.frame.x(), w.frame.width()))
                        .collect();
                    slots.sort_unstable();
                    slots
                };
                let retiled_slots = slots();
                let saved = std::fs::read_to_string(&path).expect("saved config");
                assert!(saved.contains("main-pane-count: 2"), "{saved}");

                drop(session);
                let (mut restarted, _) =
                    App::load_with_registry(path.clone(), "en", &registry).expect("restart");
                settle(&mut restarted, None);
                assert_eq!(
                    slots(),
                    retiled_slots,
                    "the restart tiled the windows into other columns"
                );
                assert_eq!(restarted.state().shared_layout().options.main_pane_count, 2);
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
    // Stops only the three processes started above.
    drop(apps.take());
    match result.borrow_mut().take() {
        Some(Ok(())) => {
            println!("test main_pane_change_retiles_once_and_survives_a_restart ... ok");
            println!("test result: ok. 1 passed; 0 failed");
        }
        Some(Err(message)) => panic!("{message}"),
        None => panic!("the AppKit loop ended before the check ran"),
    }
}

#[cfg(not(target_os = "macos"))]
fn main() {
    tessera_ui_test_support::test_support::test_env::unrun(
        "smoke_macos_live_main_pane",
        "macOS",
        "needs macOS",
    );
}
