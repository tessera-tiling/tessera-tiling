// SPDX-License-Identifier: GPL-3.0-or-later
//! Live: the main-pane count set in the preferences retiles the real windows and is still
//! in force after the controller restarts. Needs the `x11` live session (xfwm4).

#![cfg(target_os = "linux")]

use std::time::{Duration, Instant};

use tessera_app::wiring::{App, Input};
use tessera_core::geometry::Rect;
use tessera_ui::PreferencesChange;

use crate::common;
use crate::x11::Display;

const DEADLINE: Duration = Duration::from_secs(20);

fn start(config: &std::path::Path) -> App {
    let (mut session, _) =
        App::load_with_registry(config.to_path_buf(), "en", &tessera_backend_x11::registry())
            .expect("a live xfwm4 session");
    session.handle(Input::Start).result.expect("start");
    session
}

/// How many windows share the leftmost column: the tall layout's main pane.
fn main_column(frames: &[Rect]) -> usize {
    let left = frames.iter().map(|frame| frame.x()).min().expect("frames");
    frames
        .iter()
        .filter(|frame| (frame.x() - left).abs() <= 2)
        .count()
}

/// Ticks the session until the main column holds `want` windows, then returns the frames.
fn settle(session: &mut App, read: &impl Fn() -> Vec<Rect>, want: usize) -> Vec<Rect> {
    let deadline = Instant::now() + DEADLINE;
    loop {
        session.handle(Input::Tick).result.expect("tick");
        let frames = read();
        if main_column(&frames) == want || Instant::now() >= deadline {
            return frames;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
#[ignore = "needs the x11 live session (xfwm4)"]
fn the_main_pane_count_set_in_the_preferences_retiles_once_and_survives_a_restart_live() {
    if !common::test_env::require_profile("prefs_main_pane_live", &["x11", "x11-dummy", "all"]) {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("tessera.yml");
    std::fs::write(&config, "tiling-enabled: true\nlayouts:\n  - tall\n").unwrap();

    let mut session = start(&config);
    let client = Display::open();
    let windows = [
        client.map("pane-a", 100),
        client.map("pane-b", 300),
        client.map("pane-c", 500),
    ];
    common::x11_session::assert_only_windows(&client.conn, client.root, windows);
    let read = || -> Vec<Rect> {
        windows
            .iter()
            .map(|window| {
                let (x, y, width, height) = client.area(*window);
                Rect::new(x, y, width.unsigned_abs(), height.unsigned_abs()).expect("a window area")
            })
            .collect()
    };

    let before = settle(&mut session, &read, 1);
    assert_eq!(main_column(&before), 1, "one main window first: {before:?}");

    session
        .handle(Input::Preferences(PreferencesChange::SetMainPaneCount(2)))
        .result
        .expect("preferences change");
    let after = settle(&mut session, &read, 2);
    assert_eq!(main_column(&after), 2, "two main windows after: {after:?}");

    // One retile: nothing moves again while the session keeps ticking.
    let until = Instant::now() + Duration::from_secs(2);
    while Instant::now() < until {
        session.handle(Input::Tick).result.expect("tick");
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(read(), after, "the windows stay where the change put them");

    let saved = std::fs::read_to_string(&config).unwrap();
    assert!(saved.contains("main-pane-count: 2"), "not saved: {saved}");

    drop(session);
    let mut restarted = start(&config);
    let again = settle(&mut restarted, &read, 2);
    assert_eq!(
        main_column(&again),
        2,
        "still two after the restart: {again:?}"
    );
    assert_eq!(
        restarted.state().effective(None).options.main_pane_count,
        2,
        "the restarted session remembers the count"
    );
}
