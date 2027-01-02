// SPDX-License-Identifier: GPL-3.0-or-later
//! Run only on an isolated desktop where every window may move.

use std::time::{Duration, Instant};
use tessera_app::wiring::{App, Input};
use tessera_backend_test_support::{assert_eq, live_session};

const TEST: &str = "broken_configuration_live";

#[test]
#[ignore = "disposable desktop with two test windows, Smoke identity on macOS"]
fn broken_configuration_live() {
    live_session::needs_disposable_desktop(TEST);
    // Drop the clients before unrun exits the process.
    if let Err((need, reason)) = check_recovery() {
        live_session::unrun(TEST, need, &reason);
    }
}

fn check_recovery() -> Result<(), (&'static str, String)> {
    tessera_app_test_support::test_env::admit_live_peer();
    // The KWin script finds Tessera through this endpoint; the other desktops need no wait.
    tessera_app::platform::serve_integrations(&tessera_app::ProcessLanguage::default())
        .map_err(|error| ("desktop integrations", error.to_string()))?;
    let registry = tessera_app::platform::backend_registry()
        .map_err(|error| ("session backend", error.to_string()))?;
    // The script gives up the session of a process that ended without a goodbye after 30 s.
    let connected = Instant::now() + Duration::from_secs(45);
    while registry.select(None).is_err() && Instant::now() < connected {
        tessera_app::platform::wait_for_integrations();
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let bad = b"layouts: [tall]\nwindow-max-count: ]";
    std::fs::write(&path, bad).unwrap();
    let titles = ["left", "right"].map(|side| format!("paused-{}-{side}", std::process::id()));
    let _clients = tessera_app_test_support::live_client::open(
        dir.path(),
        &titles.each_ref().map(String::as_str),
    )
    .map_err(|error| ("window client", error.to_string()))?;

    let (mut app, _) =
        App::load_with_registry(path.clone(), "en", &registry).unwrap_or_else(|error| {
            panic!("loading broken configuration {path:?} for {titles:?} failed: {error}")
        });
    let frames = |app: &App| {
        titles.each_ref().map(|title| {
            app.state().windows.iter().find_map(|(id, window)| {
                let meta = app.backend().window_metadata(*id).ok()??;
                (meta.title == *title).then_some(window.observed.frame?)
            })
        })
    };
    let tick = |app: &mut App| {
        if let Err(error) = app.handle(Input::Tick).result {
            let observed: Vec<_> = app
                .state()
                .windows
                .iter()
                .map(|(id, window)| (id, window.observed.frame))
                .collect();
            panic!(
                "tick failed for {titles:?}: {error}, observed windows and frames: {observed:?}"
            );
        }
    };
    let deadline = Instant::now() + Duration::from_secs(30);
    let before = loop {
        let pair = frames(&app);
        if let [Some(_), Some(_)] = pair {
            break pair;
        }
        assert!(
            Instant::now() < deadline,
            "timed out after 30s waiting for {titles:?}, last frames: {pair:?}, listed windows: {}",
            app.state().windows.len()
        );
        tick(&mut app);
        std::thread::park_timeout(Duration::from_millis(100));
    };
    app.handle(Input::Start).result.expect("paused first pass");
    for _ in 0..3 {
        std::thread::park_timeout(Duration::from_millis(150));
        tick(&mut app);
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
        tick(&mut app);
        let after = frames(&app);
        if app.state().policy.tiling_enabled
            && after != before
            && let [Some(first), Some(second)] = after
            && first.intersection(second).is_none()
        {
            app.handle(Input::Shutdown).result.unwrap();
            return Ok(());
        }
        std::thread::park_timeout(Duration::from_millis(50));
    }
    panic!("no observed arrangement within five seconds");
}
