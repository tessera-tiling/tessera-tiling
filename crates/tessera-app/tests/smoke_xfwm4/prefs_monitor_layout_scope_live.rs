// SPDX-License-Identifier: GPL-3.0-or-later
//! Live: a layout picked for one monitor in the preferences reaches that monitor only.
//!
//! The real session runs on xfwm4 with two RandR outputs (`DUMMY0` at 0,0 and `DUMMY1` at
//! 1920,0). Two windows sit on each output; output B gets `wide` through the preferences entry
//! point while A keeps `tall`, and the geometry the server reports tells the two apart.
//!
//! A second test presses the layout shortcut with the pointer on one output and expects only
//! that output to change, whichever window holds the focus. It needs a private session bus on
//! top of the display (`dbus-run-session`): the shortcut grab is re-registered through xfconf.
//!
//! Needs the `x11-dummy` live session:
//! the `x11-dummy` live session runs `cargo test -p tessera-app --test prefs_monitor_layout_scope_live -- --include-ignored`

#[allow(unused_imports)]
use crate::common;
use crate::x11;
use common::test_env;
use x11::Display;

use std::time::{Duration, Instant};

use tessera_app::wiring::{App, Input};
use tessera_core::layout::LayoutId;
use tessera_ui::{ArrangementChoice, PreferencesChange};

const DEADLINE: Duration = Duration::from_secs(20);
const OUTPUT_WIDTH: i32 = 1920;

/// Two windows side by side (`tall`) or stacked (`wide`), within the output at `left`.
fn arrangement(pair: [(i32, i32, i32, i32); 2], left: i32) -> Option<LayoutId> {
    let [a, b] = pair;
    let inside = |w: (i32, i32, i32, i32)| w.0 >= left && w.0 + w.2 <= left + OUTPUT_WIDTH;
    if !(inside(a) && inside(b)) {
        return None;
    }
    // Untiled windows are at most a third of output width; tiled ones are at least three quarters.
    let (wide, half) = (OUTPUT_WIDTH * 3 / 4, OUTPUT_WIDTH / 3);
    if a.0 != b.0 && a.2 > half && b.2 > half && a.2 < wide && b.2 < wide {
        Some(LayoutId::Tall)
    } else if a.0 == b.0 && a.2 > wide && b.2 > wide && a.1 != b.1 {
        Some(LayoutId::Wide)
    } else {
        None
    }
}

fn settle(
    session: &mut App,
    client: &Display,
    a: [u32; 2],
    b: [u32; 2],
    want: (LayoutId, LayoutId),
) -> ((Option<LayoutId>, Option<LayoutId>), String) {
    let deadline = Instant::now() + DEADLINE;
    loop {
        session.handle(Input::Tick).result.expect("tick");
        let pair = |w: [u32; 2]| [client.area(w[0]), client.area(w[1])];
        let (pa, pb) = (pair(a), pair(b));
        let seen = (arrangement(pa, 0), arrangement(pb, OUTPUT_WIDTH));
        let log = format!("A {pa:?} B {pb:?} state {:?}", session.state().windows);
        // Xfwm4 answers asynchronously and raises no event to wait on: poll.
        if seen == (Some(want.0), Some(want.1)) || Instant::now() >= deadline {
            return (seen, log);
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[test]
#[ignore = "needs the x11-dummy live session (two RandR outputs + live xfwm4)"]
fn a_monitor_pick_in_the_preferences_changes_only_that_monitor_live() {
    if !test_env::require_profile("prefs_monitor_layout_scope_live", &["x11-dummy"]) {
        return;
    }
    assert_eq!(
        std::env::var("TESSERA_X11_DUMMY_HARNESS").as_deref(),
        Ok("1"),
        "run through the x11-dummy live session"
    );
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("tessera.yml");
    std::fs::write(
        &config,
        "tiling-enabled: true\nlayouts:\n  - tall\n  - wide\n",
    )
    .unwrap();
    let (mut session, _) = App::load_with_registry(config, "en", &tessera_backend_x11::registry())
        .expect("a live xfwm4 session");

    session.handle(Input::Start).result.expect("start");
    let client = Display::open();
    let a = [client.map("ScopeA1", 100), client.map("ScopeA2", 300)];
    let b = [
        client.map("ScopeB1", OUTPUT_WIDTH + 100),
        client.map("ScopeB2", OUTPUT_WIDTH + 300),
    ];
    common::x11_session::assert_only_windows(&client.conn, client.root, a.into_iter().chain(b));

    let tall = (LayoutId::Tall, LayoutId::Tall);
    let (seen, log) = settle(&mut session, &client, a, b, tall);
    assert_eq!(seen, (Some(tall.0), Some(tall.1)), "before the pick: {log}");

    // The preferences window talks to the session through this one entry.
    for change in [
        PreferencesChange::SetArrangement(ArrangementChoice::IndependentPerOutput),
        PreferencesChange::SetWorkspaceOutputLayout {
            workspace: 0,
            output: "DUMMY1".to_owned(),
            layout: LayoutId::Wide,
        },
    ] {
        session
            .handle(Input::Preferences(change))
            .result
            .expect("preferences change");
    }

    let after = (LayoutId::Tall, LayoutId::Wide);
    let (seen, log) = settle(&mut session, &client, a, b, after);
    assert_eq!(
        seen,
        (Some(after.0), Some(after.1)),
        "A keeps tall, B gets wide: {log}"
    );
}

/// Moves the real pointer and presses the layout shortcut the way the user does.
fn press_cycle_with_pointer_at(x: i32, y: i32) {
    for args in [
        vec!["mousemove".to_owned(), x.to_string(), y.to_string()],
        vec!["key".to_owned(), "alt+shift+space".to_owned()],
    ] {
        let status = std::process::Command::new("xdotool")
            .args(&args)
            .status()
            .expect("xdotool is required to drive the pointer and the key");
        assert!(status.success(), "xdotool {args:?}: {status}");
        std::thread::sleep(Duration::from_millis(300));
    }
}

#[test]
#[ignore = "needs the x11-dummy live session (two RandR outputs + live xfwm4)"]
fn the_layout_shortcut_acts_on_the_output_under_the_pointer_live() {
    if !test_env::require_profile("prefs_monitor_layout_scope_live", &["x11-dummy"]) {
        return;
    }
    assert_eq!(
        std::env::var("TESSERA_X11_DUMMY_HARNESS").as_deref(),
        Ok("1"),
        "run through the x11-dummy live session"
    );
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("tessera.yml");
    std::fs::write(
        &config,
        "tiling-enabled: true\nfocus-follows-mouse: true\nlayouts:\n  - tall\n  - wide\n",
    )
    .unwrap();
    let (mut session, _) = App::load_with_registry(config, "en", &tessera_backend_x11::registry())
        .expect("a live xfwm4 session");

    session.handle(Input::Start).result.expect("start");
    let client = Display::open();
    let a = [client.map("PointerA1", 100), client.map("PointerA2", 300)];
    let b = [
        client.map("PointerB1", OUTPUT_WIDTH + 100),
        client.map("PointerB2", OUTPUT_WIDTH + 300),
    ];
    common::x11_session::assert_only_windows(&client.conn, client.root, a.into_iter().chain(b));
    session
        .handle(Input::Preferences(PreferencesChange::SetArrangement(
            ArrangementChoice::IndependentPerOutput,
        )))
        .result
        .expect("arrangement");
    let tall = (LayoutId::Tall, LayoutId::Tall);
    let (seen, log) = settle(&mut session, &client, a, b, tall);
    assert_eq!(seen, (Some(tall.0), Some(tall.1)), "before: {log}");

    press_cycle_with_pointer_at(OUTPUT_WIDTH / 2, 500);
    let after_a = (LayoutId::Wide, LayoutId::Tall);
    let (seen, log) = settle(&mut session, &client, a, b, after_a);
    assert_eq!(
        seen,
        (Some(after_a.0), Some(after_a.1)),
        "pointer on A: only A cycles: {log}"
    );

    press_cycle_with_pointer_at(OUTPUT_WIDTH + OUTPUT_WIDTH / 2, 500);
    let after_b = (LayoutId::Wide, LayoutId::Wide);
    let (seen, log) = settle(&mut session, &client, a, b, after_b);
    assert_eq!(
        seen,
        (Some(after_b.0), Some(after_b.1)),
        "pointer on B: only B cycles: {log}"
    );
}
