// SPDX-License-Identifier: GPL-3.0-or-later
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use tessera_app::wiring::{App, Input, StartupEnv, SystemClock, preferences_model};
use tessera_backend::BackendRegistry;

#[rstest::rstest]
#[case::absent("layouts: [tall]\n")]
#[case::disabled("layouts: [tall]\nnotify-new-version: false\n")]
fn off_never_starts_a_reader_even_on_reload_tick_or_opening_preferences(#[case] text: &str) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    std::fs::write(&path, text).unwrap();
    let count = Arc::new(AtomicUsize::new(0));
    let calls = count.clone();
    let mut env = StartupEnv::hermetic();
    env.releases = Some(Arc::new(move |_| {
        calls.fetch_add(1, Ordering::SeqCst);
        None
    }));
    let (mut app, _) = App::load_with_registry_and_env(
        path.clone(),
        "en",
        &BackendRegistry::new().register(&tessera_app_test_support::ISOLATED_FACTORY),
        Box::new(SystemClock),
        env,
    )
    .unwrap();
    for event in [Input::Tick, Input::Reload, Input::Tick] {
        app.handle(event).result.unwrap();
        let _ = preferences_model(&app);
    }
    drop(app);
    // An outstanding reader still owns the counter even before its thread runs.
    assert_eq!(Arc::strong_count(&count), 1);
    assert_eq!(count.load(Ordering::SeqCst), 0);
    assert_eq!(std::fs::read_to_string(path).unwrap(), text);
}
