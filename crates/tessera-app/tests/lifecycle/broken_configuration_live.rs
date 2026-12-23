// SPDX-License-Identifier: GPL-3.0-or-later
//! Run only on an isolated desktop where every window may move.

use std::time::{Duration, Instant};
use tessera_app::wiring::{App, Input};

#[cfg(target_os = "macos")]
const CONSENT: &str = "TESSERA_PRIVATE_DESKTOP";
#[cfg(not(target_os = "macos"))]
const CONSENT: &str = "TESSERA_DISPOSABLE_DESKTOP";

fn require_desktop(value: Option<&str>) -> Result<(), String> {
    if value == Some("1") {
        Ok(())
    } else {
        Err(format!(
            "UNRUN: requires {CONSENT}=1 on an isolated desktop"
        ))
    }
}

#[test]
#[ignore = "private desktop with two test windows, Smoke identity on macOS"]
fn broken_configuration_live() {
    require_desktop(std::env::var(CONSENT).ok().as_deref())
        .unwrap_or_else(|reason| panic!("{reason}"));
    tessera_app_test_support::test_env::admit_live_peer();
    tessera_app::platform::serve_integrations(&tessera_app::ProcessLanguage::default())
        .expect("UNRUN: desktop integrations");
    tessera_app::platform::wait_for_integrations();
    let registry = tessera_app::platform::backend_registry().expect("UNRUN: session backend");
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let bad = b"layouts: [tall]\nwindow-max-count: ]";
    std::fs::write(&path, bad).unwrap();
    let titles = ["left", "right"].map(|side| format!("paused-{}-{side}", std::process::id()));
    #[cfg(any(target_os = "linux", windows))]
    let _clients = titles
        .each_ref()
        .map(|title| super::live_client::spawn(dir.path(), title, false));
    #[cfg(target_os = "macos")]
    let mut clients = tessera_backend_test_support::own_windows::OwnWindows::default();
    #[cfg(target_os = "macos")]
    clients.open(&titles.each_ref().map(String::as_str));

    let (mut app, _) =
        App::load_with_registry(path.clone(), "en", &registry).expect("UNRUN: live session");
    let frames = |app: &App| {
        titles.each_ref().map(|title| {
            app.state().windows.iter().find_map(|(id, window)| {
                let meta = app.backend().window_metadata(*id).ok()??;
                (meta.title == *title).then_some(window.observed.frame?)
            })
        })
    };
    let deadline = Instant::now() + Duration::from_secs(30);
    let before = loop {
        let pair = frames(&app);
        if let [Some(_), Some(_)] = pair {
            break pair;
        }
        assert!(
            Instant::now() < deadline,
            "UNRUN: both test windows must be visible"
        );
        app.handle(Input::Tick).result.unwrap();
        std::thread::park_timeout(Duration::from_millis(100));
    };
    app.handle(Input::Start).result.expect("paused first pass");
    for _ in 0..3 {
        std::thread::park_timeout(Duration::from_millis(150));
        app.handle(Input::Tick).result.unwrap();
        assert!(!app.state().policy.tiling_enabled);
        assert_eq!(frames(&app), before);
        assert_eq!(std::fs::read(&path).unwrap(), bad);
    }
    std::fs::write(
        &path,
        "layouts: [tall]\nfloat-small-windows: false\ntiling-enabled: true\n",
    )
    .unwrap();
    let until = Instant::now() + Duration::from_secs(5);
    while Instant::now() < until {
        if app.correction_due() {
            app.handle(Input::Reload).result.unwrap();
        }
        app.handle(Input::Tick).result.unwrap();
        let after = frames(&app);
        if app.state().policy.tiling_enabled
            && after != before
            && let [Some(first), Some(second)] = after
            && first.intersection(second).is_none()
        {
            app.handle(Input::Shutdown).result.unwrap();
            return;
        }
        std::thread::park_timeout(Duration::from_millis(50));
    }
    panic!("no observed arrangement within five seconds");
}

#[test]
fn refuses_an_unconfirmed_desktop_before_startup() {
    for flag in [None, Some(""), Some("0"), Some("true")] {
        assert!(require_desktop(flag).unwrap_err().starts_with("UNRUN"));
    }
    assert!(require_desktop(Some("1")).is_ok());
}
