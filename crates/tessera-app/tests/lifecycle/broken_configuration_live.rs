// SPDX-License-Identifier: GPL-3.0-or-later
//! Run only on an isolated desktop with two normal test windows.

use std::time::{Duration, Instant};
use tessera_app::wiring::{App, Input};

#[test]
#[ignore = "private desktop with two test windows, Smoke identity on macOS"]
fn broken_configuration_live() {
    assert_eq!(std::env::var("TESSERA_PRIVATE_DESKTOP").as_deref(), Ok("1"));
    tessera_app_test_support::test_env::admit_live_peer();
    // The KWin script finds Tessera through this endpoint; the other desktops need no wait.
    tessera_app::platform::serve_integrations(&tessera_app::ProcessLanguage::default()).unwrap();
    let registry = tessera_app::platform::backend_registry().unwrap();
    // The script gives up the session of a process that ended without a goodbye after 30 s.
    let connected = Instant::now() + Duration::from_secs(45);
    while registry.select(None).is_err() && Instant::now() < connected {
        std::thread::sleep(Duration::from_millis(100));
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    let bad = b"layouts: [tall]\nwindow-max-count: ]";
    std::fs::write(&path, bad).unwrap();
    let (mut app, _) = App::load_with_registry(path.clone(), "en", &registry).unwrap();
    let frames = |app: &App| {
        app.state()
            .windows
            .iter()
            .filter_map(|(id, w)| Some((*id, w.observed.frame?)))
            .collect::<std::collections::BTreeMap<_, _>>()
    };
    let before = frames(&app);
    assert!(before.len() >= 2, "provide two unarranged windows");
    for _ in 0..3 {
        app.handle(Input::Tick).result.unwrap();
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
        if app.state().policy.tiling_enabled
            && before
                .iter()
                .any(|(id, frame)| frames(&app).get(id).is_some_and(|now| now != frame))
        {
            app.handle(Input::Shutdown).result.unwrap();
            return;
        }
        std::thread::yield_now();
    }
    panic!("no observed arrangement within five seconds");
}
