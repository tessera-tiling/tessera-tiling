// SPDX-License-Identifier: GPL-3.0-or-later
//! macOS, live: a Preferences main-pane change retiles three real windows once and survives a restart.
//! `harness = false`: AppKit display reads answer only on the process main thread.
//! Needs a logged-in session and Accessibility trust for this process; otherwise it prints `UNRUN`.

/// Closes every `pane-*` TextEdit window, whichever TextEdit instance owns it, so a run never
/// sees the windows of an earlier one.
#[cfg(target_os = "macos")]
fn close_pane_windows() {
    for _ in 0..3 {
        let _ = std::process::Command::new("osascript")
            .args([
                "-e",
                "tell application \"System Events\" to tell (every process whose name is \"TextEdit\") to repeat with w in (every window whose name starts with \"pane-\")\ntry\nclick (button 1 of w)\nend try\nend repeat",
            ])
            .status();
    }
}

/// Process ids of the running TextEdit instances.
#[cfg(target_os = "macos")]
fn textedit_pids() -> Vec<u32> {
    std::process::Command::new("pgrep")
        .args(["-x", "TextEdit"])
        .output()
        .map(|out| {
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .filter_map(|line| line.trim().parse().ok())
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(target_os = "macos")]
fn main() {
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use tessera_app::wiring::{App, Input};
    use tessera_backend::{BackendRegistry, WindowId};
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
    close_pane_windows();
    let is_pane = |w: &tessera_backend_macos::client::AxWindowSnapshot| {
        w.app_name == "TextEdit" && w.title.starts_with("pane-")
    };
    // Windows an earlier run left behind that could not be closed are not this run's.
    let stale: Vec<WindowId> = client
        .windows()
        .expect("windows")
        .iter()
        .filter(|w| is_pane(w))
        .map(|w| w.window_id)
        .collect();
    let dir = tempfile::tempdir().expect("config dir");
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, "tiling-enabled: true\nlayouts:\n  - tall\n").expect("config");
    let factory: &'static _ = Box::leak(Box::new(MacOsAxFactory::new(Arc::clone(&client))));
    let registry = BackendRegistry::new().register(factory);
    let (session, _) = App::load_with_registry(path.clone(), "en", &registry).expect("session");

    let running_before = textedit_pids();

    for name in ["pane-a", "pane-b", "pane-c"] {
        let file = dir.path().join(format!("{name}.txt"));
        std::fs::write(&file, name).expect("document");
        let _ = std::process::Command::new("open")
            // `-F`: no restored windows, so an instance shows only its own document.
            .args(["-n", "-F", "-a", "TextEdit"])
            .arg(&file)
            .status();
    }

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
                // Listed again at every read, by title: TextEdit can replace a document's window
                // while it loads, which leaves an earlier id `InvalidUiElement`.
                let frames = || -> Vec<(String, Rect)> {
                    let mut panes: Vec<(String, Rect)> = client
                        .windows()
                        .expect("windows")
                        .into_iter()
                        .filter(|w| is_pane(w) && !stale.contains(&w.window_id))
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
    close_pane_windows();
    // `open -n` starts a TextEdit instance per document that outlives the run unless it is quit.
    for pid in textedit_pids()
        .into_iter()
        .filter(|pid| !running_before.contains(pid))
    {
        let _ = std::process::Command::new("kill")
            .arg(pid.to_string())
            .status();
    }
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
