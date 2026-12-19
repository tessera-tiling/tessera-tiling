// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

// ── events: appear, move, disappear ───────────────────────────────────────

/// `tessera --debug-info` and `debug windows` read through this facet; the
/// probe advertises `WindowInspect`, so the session must serve it.
#[test]
fn the_advertised_inspection_lists_the_session_windows() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let frame = Rect::new(10, 10, 400, 300).expect("rect");
    client.add_window(make_test_window(WindowId::new(7), frame, true, true));
    let session = MacOsAxSession::new(client.clone());

    let windows = session
        .inspection()
        .expect("the session serves the advertised inspection")
        .windows(
            InspectionRequest {
                scope: InspectionScope::All,
                titles: TitleVisibility::Visible,
            },
            &tessera_core::rules::WindowRuleSet::default(),
        )
        .expect("windows");
    assert_eq!(windows.iter().map(|w| w.id).collect::<Vec<_>>(), [7]);
}

/// The app classifies windows from `window_metadata`; the default `Ok(None)` left every rule blind
/// on macOS. The bundle id is the application identity, so it fills `instance` and `class` the way
/// the Windows adapter fills both with the class name.
#[test]
fn window_metadata_reports_the_bundle_id_and_the_title() {
    use tessera_backend::facets::{WindowMetadata, WindowType};

    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let frame = Rect::new(10, 10, 800, 600).expect("rect");
    client.add_window(make_test_window(WindowId::new(7), frame, true, true));
    let mut other = make_test_window(WindowId::new(8), frame, true, true);
    other.pid = Some(12346);
    client.add_window(other);
    let session = MacOsAxSession::new(client);
    session.snapshot().expect("snapshot");

    assert_eq!(
        session
            .window_metadata(WindowId::new(7), None)
            .expect("metadata"),
        Some(WindowMetadata {
            title: "Terminal — fish — 80x24".to_owned(),
            instance: "Terminal".to_owned(),
            class: "com.apple.Terminal".to_owned(),
            app_names: vec!["Terminal".to_owned()],
            pid: Some(12345),
            own_process: tessera_core::observed::Observed::Unknown(
                tessera_core::observed::Unobserved::Unread,
            ),
            parent: tessera_core::observed::ParentRelation::KnownNone,
            window_types: vec![WindowType::Normal],
            accepts_input: None,
            minimum_size: None,
            maximum_size: None,
        })
    );
    assert!(
        session
            .window_metadata(WindowId::new(7), Some(12345))
            .unwrap()
            .unwrap()
            .own_process
            .is_known_true()
    );
    assert!(
        !session
            .window_metadata(WindowId::new(8), Some(12345))
            .unwrap()
            .unwrap()
            .own_process
            .is_known_true()
    );
}

/// Like the Windows adapter: a window the last snapshot did not list has no metadata.
#[test]
fn window_metadata_of_an_unlisted_window_is_none() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let frame = Rect::new(10, 10, 800, 600).expect("rect");
    client.add_window(make_test_window(WindowId::new(7), frame, true, true));
    let session = MacOsAxSession::new(client.clone());
    assert_eq!(
        session
            .window_metadata(WindowId::new(7), None)
            .expect("metadata"),
        None
    );

    session.snapshot().expect("snapshot");
    assert!(
        session
            .window_metadata(WindowId::new(7), None)
            .expect("metadata")
            .is_some()
    );
    assert_eq!(
        session
            .window_metadata(WindowId::new(99), None)
            .expect("metadata"),
        None
    );

    client.remove_window(WindowId::new(7));
    session.snapshot().expect("snapshot");
    assert_eq!(
        session
            .window_metadata(WindowId::new(7), None)
            .expect("metadata"),
        None
    );
}

/// A revoked grant empties the snapshot, so no stale identity or title outlives it.
#[test]
fn revoked_trust_leaves_no_window_metadata() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let frame = Rect::new(10, 10, 800, 600).expect("rect");
    client.add_window(make_test_window(WindowId::new(7), frame, true, true));
    let session = MacOsAxSession::new(client.clone());
    session.snapshot().expect("snapshot");

    client.set_trusted(false);
    session.snapshot().expect("snapshot");
    assert_eq!(
        session
            .window_metadata(WindowId::new(7), None)
            .expect("metadata"),
        None
    );
}

/// `placement` is the decision the app takes from the metadata the session reports: a rule on
/// the bundle id (what the macOS session reports as the class) floats the window in the Debug tab
/// exactly when it floats in the session, and a `wm_class` rule, a field macOS never fills, does not.
#[test]
fn inspection_floats_what_the_session_metadata_floats() {
    use tessera_core::rules::{WindowRule, WindowRuleSet};

    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let frame = Rect::new(10, 10, 800, 600).expect("rect");
    client.add_window(make_test_window(WindowId::new(7), frame, true, true));
    let session = MacOsAxSession::new(client);
    let floats = |rule: WindowRule| {
        let rules = WindowRuleSet {
            floating_rules: vec![rule],
            ..WindowRuleSet::default()
        };
        session
            .inspection()
            .expect("inspection")
            .windows(
                InspectionRequest {
                    scope: InspectionScope::All,
                    titles: TitleVisibility::Visible,
                },
                &rules,
            )
            .expect("windows")[0]
            .placement
            == tessera_core::rules::WindowPlacementClass::Floating
    };

    assert!(floats(WindowRule::with_selector(
        tessera_core::model::RuleSelector::new(
            tessera_core::model::IdentityField::BundleId,
            "com.apple.Terminal",
        )
    )));
    assert!(!floats(WindowRule::with_selector(
        tessera_core::model::RuleSelector::new(
            tessera_core::model::IdentityField::BundleId,
            "com.apple.Safari",
        )
    )));
    assert!(!floats(WindowRule::with_selector(
        tessera_core::model::RuleSelector::new(
            tessera_core::model::IdentityField::WmClass,
            "com.apple.Terminal",
        )
    )));
}

#[test]
fn events_report_appearance_frame_change_and_disappearance() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let win_id = WindowId::new(7);
    let first = Rect::new(10, 10, 400, 300).expect("first rect");
    let moved = Rect::new(50, 40, 400, 300).expect("moved rect");
    client.add_window(make_test_window(win_id, first, true, true));

    let session = MacOsAxSession::with_clock(client.clone(), Arc::new(FakeClock::new()));

    let initial = session.events().expect("first poll");
    assert!(matches!(initial.as_slice(), [BackendEvent::WindowAppeared(id)] if *id == win_id));
    assert!(session.events().expect("idle poll").is_empty());

    client.add_window(make_test_window(win_id, moved, true, true));
    let after_move = session.events().expect("move poll");
    assert!(matches!(
        after_move.as_slice(),
        [BackendEvent::WindowFrameChanged { window, frame }] if *window == win_id && *frame == moved
    ));

    client.remove_window(win_id);
    let after_close = session.events().expect("close poll");
    assert!(
        matches!(after_close.as_slice(), [BackendEvent::WindowDisappeared(id)] if *id == win_id)
    );
}

#[test]
fn poll_tick_enumerates_windows_once() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let first = Rect::new(10, 10, 400, 300).expect("rect");
    client.add_window(make_test_window(WindowId::new(7), first, true, true));
    let session = MacOsAxSession::with_clock(client.clone(), Arc::new(FakeClock::new()));
    session.tick().expect("first tick");
    let before = client.windows_calls();
    session.tick().expect("second tick");
    assert_eq!(
        client.windows_calls() - before,
        1,
        "one AX enumeration per poll tick"
    );
}

#[test]
fn poll_reports_minimize_as_state_change() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let id = WindowId::new(7);
    let frame = Rect::new(10, 10, 400, 300).expect("rect");
    let base = make_test_window(id, frame, true, true);
    client.add_window(base.clone());
    let session = MacOsAxSession::with_clock(client.clone(), Arc::new(FakeClock::new()));
    session.events().expect("first poll");
    client.add_window(AxWindowSnapshot {
        minimized: true,
        ..base
    });
    let events = session.events().expect("minimize poll");
    assert!(
        events.iter().any(|event| matches!(
            event,
            BackendEvent::WindowStateChanged { window, state } if *window == id && state.iconic.is_known_true()
        )),
        "{events:?}"
    );
}

/// Guard: focus must reach the app on the tick it changes, not on the next heartbeat.
#[test]
fn poll_tick_reports_focus_change_on_the_tick() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let (w1, w2) = (WindowId::new(1), WindowId::new(2));
    let frame = |x| Rect::new(x, 10, 400, 300).expect("rect");
    let focus = |id, x, focused| AxWindowSnapshot {
        focused,
        focused_in_app: focused,
        ..make_test_window(id, frame(x), true, true)
    };
    client.add_window(focus(w1, 10, true));
    client.add_window(focus(w2, 500, false));
    let session = MacOsAxSession::with_clock(client.clone(), Arc::new(FakeClock::new()));
    let first = session.tick().expect("first tick").snapshot;
    assert_eq!(first.expect("poll reads").active_window, Some(w1));

    client.add_window(focus(w1, 10, false));
    client.add_window(focus(w2, 500, true));
    let second = session.tick().expect("second tick").snapshot;
    assert_eq!(second.expect("poll reads").active_window, Some(w2));
}
