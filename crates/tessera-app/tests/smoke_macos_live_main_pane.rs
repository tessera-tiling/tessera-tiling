// SPDX-License-Identifier: GPL-3.0-or-later
//! macOS, live: a Preferences main-pane change retiles three real windows once and survives a restart.
//! `harness = false`: AppKit display reads answer only on the process main thread.
//! Needs a logged-in session where nobody works (`TESSERA_DISPOSABLE_DESKTOP=1`) and Accessibility
//! trust for this process; otherwise it prints `UNRUN`. It starts only with the name of its case.

const CASE: &str = "smoke_macos_live_main_pane";

fn main() -> std::process::ExitCode {
    use tessera_backend_test_support::runner::{named_case, run_cases};
    let case = named_case(CASE, &[CASE]);
    run_cases("tessera-app", CASE, &[(case, run)])
}

#[cfg(target_os = "macos")]
fn run() {
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use tessera_app::wiring::{App, Input};
    use tessera_backend::BackendRegistry;
    use tessera_backend_macos::MacOsAxFactory;
    use tessera_backend_macos::client::{AxClient, SystemAxClient};
    use tessera_core::geometry::Rect;
    use tessera_ui::PreferencesChange;

    // The session arranges every window it finds, not only those of the test.
    tessera_backend_test_support::live_session::needs_disposable_desktop(CASE);
    let client = Arc::new(SystemAxClient::new());
    if !client.is_process_trusted() {
        tessera_ui_test_support::test_support::test_env::exit_unrun(
            CASE,
            "Accessibility",
            "this process has no Accessibility trust",
        );
    }
    let dir = tempfile::tempdir().expect("config dir");
    let path = dir.path().join("tessera.yml");
    let factory: &'static _ = Box::leak(Box::new(MacOsAxFactory::new(Arc::clone(&client))));
    let registry = BackendRegistry::new().register(factory);

    let run = format!(
        "tessera-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    );
    let titles: Vec<String> = ["pane-a", "pane-b", "pane-c"]
        .iter()
        .map(|name| format!("{run}-{name}"))
        .collect();
    let mut windows = tessera_backend_test_support::own_windows::OwnWindows::default();
    let title_refs: Vec<&str> = titles.iter().map(String::as_str).collect();
    let own = windows.open(&title_refs);
    let mut foreign_windows = tessera_backend_test_support::own_windows::OwnWindows::default();
    let foreign_pid = foreign_windows.open(&["tessera-foreign-osascript"]);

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
                let own_window = all
                    .iter()
                    .find(|w| w.pid == Some(own))
                    .expect("fixture windows are open");
                let app_id = own_window.app_id.clone();
                let own_titles: std::collections::HashSet<&str> = all
                    .iter()
                    .filter(|w| w.pid == Some(own))
                    .map(|w| w.title.as_str())
                    .collect();
                assert!(
                    titles
                        .iter()
                        .all(|title| own_titles.contains(title.as_str())),
                    "fixture titles are missing"
                );
                let foreign = all
                    .iter()
                    .find(|w| w.pid == Some(foreign_pid))
                    .expect("foreign osascript window is open");
                assert_eq!(
                    foreign.app_id, app_id,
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
                        &app_id,
                        &titles.iter().map(String::as_str).collect::<Vec<_>>(),
                    ),
                )
                .expect("config");
                let (mut session, _) =
                    App::load_with_registry(path.clone(), "en", &registry).expect("session");
                check_foreign();
                let frames = || -> Vec<(String, Rect)> {
                    let mut panes: Vec<(String, Rect)> = client
                        .windows()
                        .expect("windows")
                        .into_iter()
                        .filter(|w| w.pid == Some(own))
                        .map(|w| (w.title, w.frame))
                        .collect();
                    panes.sort_by(|a, b| a.0.cmp(&b.0));
                    panes
                };
                let settle = |session: &mut App,
                              differ_from: Option<&[(String, Rect)]>|
                 -> Vec<(String, Rect)> {
                    let deadline = Instant::now() + Duration::from_secs(20);
                    let mut last = Vec::new();
                    let mut stable = 0;
                    loop {
                        assert!(session.handle(Input::Tick).result.is_ok());
                        check_foreign();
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
                    check_foreign();
                    std::thread::sleep(Duration::from_millis(150));
                }
                assert_eq!(
                    frames(),
                    retiled,
                    "the windows moved again after the retile"
                );
                // A new session may order the windows differently, and a window's height floor
                // moves with it, so the restart is compared on the columns: how many
                // windows share each left edge and width.
                let slots = || {
                    let mut slots: Vec<(i32, u32)> = client
                        .windows()
                        .expect("windows")
                        .into_iter()
                        .filter(|w| w.pid == Some(own))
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
                assert_eq!(restarted.state().effective(None).options.main_pane_count, 2);
                check_foreign();
                println!("foreign osascript frame unchanged: {foreign_frame:?}");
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
    match result.borrow_mut().take() {
        Some(Ok(())) => {}
        Some(Err(message)) => panic!("{message}"),
        None => panic!("the AppKit loop ended before the check ran"),
    }
}

#[cfg(not(target_os = "macos"))]
fn run() {
    tessera_ui_test_support::test_support::test_env::exit_unrun(CASE, "macOS", "needs macOS");
}
