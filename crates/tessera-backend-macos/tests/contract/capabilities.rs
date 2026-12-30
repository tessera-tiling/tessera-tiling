// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::drag_hover::*;

/// No Spaces API, so the dump must not invent a desktop, and the focused window shows.
#[test]
fn the_debug_environment_reports_no_desktops_and_the_focused_window() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let frame = Rect::new(10, 10, 400, 300).expect("rect");
    client.add_window(make_test_window(WindowId::new(7), frame, true, true));
    let session = MacOsAxSession::new(client.clone());

    let environment = session
        .inspection()
        .expect("inspection")
        .environment()
        .expect("environment");
    assert_eq!(environment.desktop_count, 0);
    assert_eq!(environment.current_desktop, None);
    assert!(environment.desktop_names.is_empty());
    assert_eq!(environment.active_window, Some(7));
}

/// XQuartz exports `DISPLAY` on a macOS host; it is not an X11 session of ours.
#[test]
#[cfg(target_os = "macos")]
fn an_exported_display_does_not_stop_the_macos_backend_serving() {
    let factory = MacOsAxFactory::new(Arc::new(MockAxClient::new()));
    let facts = SessionFacts::default().with_display(Some(":0"));
    assert!(factory.serves(&facts));
}

/// The adapter names no desktop of its own: the app shows the localized numbered label.
#[test]
fn the_snapshot_leaves_the_desktop_name_to_the_localized_label() {
    use tessera_backend::SessionDriver;

    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let session = MacOsAxSession::new(client);
    let snapshot = session.snapshot().expect("snapshot");
    assert_eq!(snapshot.workspace_names, [""]);
}

/// Stage Manager has no tiling policy of its own: the environment only reports it, so
/// `--debug-info` can say that windows of other stages may be missing.
#[test]
fn the_environment_reports_stage_manager_as_an_adapter_detail() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    let session = MacOsAxSession::new(client.clone());
    let details = |session: &MacOsAxSession<MockAxClient>| {
        session
            .inspection()
            .expect("inspection")
            .environment()
            .expect("environment")
            .details
    };
    assert!(details(&session).is_empty());
    client.set_stage_manager(true);
    assert_eq!(
        details(&session),
        [("stage-manager".to_owned(), "enabled".to_owned())]
    );
}

/// Every unavailable macOS operation names why: the permission while untrusted, the missing
/// public Spaces and maximize APIs always, and nothing for an operation that is available.
#[test]
fn unavailable_operations_declare_their_macos_reason() {
    use tessera_backend::UnsupportedReason;

    let report = |trusted| {
        let client = Arc::new(MockAxClient::new());
        client.set_trusted(trusted);
        opened_report(&client)
    };
    let untrusted = report(false);
    let trusted = report(true);
    for operation in [
        BackendOperation::WorkspaceEnumerate,
        BackendOperation::WorkspaceObserve,
        BackendOperation::WorkspaceActivate,
        BackendOperation::WindowWorkspaceMove,
    ] {
        for report in [&untrusted, &trusted] {
            assert_eq!(
                report.unavailable_reason(operation),
                Some(&UnsupportedReason::NoPublicWorkspaceApi)
            );
        }
    }
    for report in [&untrusted, &trusted] {
        assert_eq!(
            report.unavailable_reason(BackendOperation::WindowMaximize),
            Some(&UnsupportedReason::NoPublicMaximizeApi)
        );
    }
    assert_eq!(
        untrusted.unavailable_reason(BackendOperation::WindowMove),
        Some(&UnsupportedReason::PermissionRequired)
    );
    assert_eq!(
        trusted.unavailable_reason(BackendOperation::WindowMove),
        None
    );
}

/// A rule's monitor destination is served through public Accessibility frame writes, only
/// while trusted. Its named-workspace destination is never served: there is no public API.
#[test]
fn a_rule_destination_offers_the_monitor_only_while_trusted_and_never_the_workspace() {
    use tessera_backend::RuleDestinationCapability;
    for trusted in [false, true] {
        let client = Arc::new(MockAxClient::new());
        client.set_trusted(trusted);
        assert_eq!(
            RuleDestinationCapability::from_report(&opened_report(&client)),
            RuleDestinationCapability {
                monitor: trusted,
                workspace: false,
            },
            "trusted: {trusted}"
        );
    }
}

/// A window that appeared after the session started and never moved is still a candidate
/// for the pointer drag: the snapshot read for its `WindowAppeared` seeds its last frame.
#[test]
fn a_window_created_after_the_start_can_be_dragged_before_it_ever_moved() {
    use tessera_backend_macos::client::AxNotification;

    let (client, session, _, _) = drag_rig();
    let id = WindowId::new(8);
    let tile = Rect::new(900, 0, 900, 1000).expect("tile");
    client.add_window(make_test_window(id, tile, true, true));
    client.emit(AxNotification::WindowCreated(id));
    tick_until_listed(&session, id);

    client.emit(AxNotification::LeftButtonDown(Some((1200, 500))));
    client.set_pointer(true, 1200, 500);
    client.emit(AxNotification::WindowMoved(
        id,
        Rect::new(1000, 100, 900, 1000).expect("moved"),
    ));
    session.events().expect("drag");
    assert_eq!(session.held_windows(), HashSet::from([id]));
}

/// The pointer resting on the same window again, whose frame changed meanwhile, enters
/// nothing: the window is the one already reported.
#[test]
fn a_resting_pointer_does_not_reenter_a_window_whose_frame_changed() {
    let (client, session, clock) = hover_fixture();
    assert_eq!(
        rest_at(&client, &session, &clock, (300, 400)),
        [BackendEvent::PointerEntered(WindowId::new(1))]
    );
    let narrower = Rect::new(0, 0, 800, 1000).expect("narrower");
    client.add_window(make_test_window(WindowId::new(1), narrower, true, true));
    client.set_screen_windows(vec![
        ScreenWindow {
            pid: 12345,
            frame: narrower,
        },
        ScreenWindow {
            pid: 12345,
            frame: Rect::new(900, 0, 900, 1000).expect("right"),
        },
    ]);
    assert!(rest_at(&client, &session, &clock, (310, 400)).is_empty());
}

/// A destroyed window's requested frame is forgotten: the same id moved there later is the
/// user's drag, not our own echo.
#[test]
fn a_destroyed_window_forgets_the_frame_it_was_asked_for() {
    use tessera_backend_macos::client::AxNotification;

    let (client, session, _, id) = drag_rig();
    let placed = Rect::new(900, 0, 900, 500).expect("placed");
    session.request(id, placed).expect("request");
    client.remove_window(id);
    client.emit(AxNotification::WindowDestroyed(id));
    session.events().expect("destroyed");

    let tile = Rect::new(0, 0, 900, 1000).expect("tile");
    client.add_window(make_test_window(id, tile, true, true));
    client.emit(AxNotification::WindowCreated(id));
    tick_until_listed(&session, id);
    client.emit(AxNotification::LeftButtonDown(Some((100, 2))));
    client.set_pointer(true, 100, 2);
    client.emit(AxNotification::WindowMoved(id, placed));
    session.events().expect("drag");
    assert_eq!(session.held_windows(), HashSet::from([id]));
}

#[test]
fn trust_flipping_inside_one_poll_does_not_empty_the_inventory() {
    let client = Arc::new(MockAxClient::new());
    for id in [7, 8] {
        let frame = Rect::new(10 * id, 10, 400, 300).expect("frame");
        client.add_window(make_test_window(
            WindowId::new(id as u64),
            frame,
            true,
            true,
        ));
    }
    let session = MacOsAxSession::with_clock(client.clone(), Arc::new(FakeClock::new()));
    assert_eq!(session.events().expect("first poll").len(), 2);

    // One trust probe per tick: the reading at sync runs the whole poll, so a
    // flip queued behind it cannot empty the inventory mid-tick.
    client.set_trust_reads([true, false]);
    let flipped = session.events().expect("flipped poll");
    assert!(flipped.is_empty(), "no mass disappearance: {flipped:?}");
    // The unread revoked reading surfaces on the next poll as a revocation
    // invalidation, not as inventory churn.
    let next = session.events().expect("next poll");
    assert!(
        next.iter().all(|event| !matches!(
            event,
            BackendEvent::WindowAppeared(_) | BackendEvent::WindowDisappeared(_)
        )),
        "revocation is an invalidation, not churn: {next:?}"
    );
    assert!(
        next.iter()
            .any(|event| matches!(event, BackendEvent::SessionInvalidated { .. })),
        "revocation invalidates the session: {next:?}"
    );
}

#[test]
fn events_returns_the_error_of_a_failing_window_enumeration() {
    let client = Arc::new(MockAxClient::new());
    let session = MacOsAxSession::with_clock(client.clone(), Arc::new(FakeClock::new()));
    client.set_windows_failing(true);
    assert!(session.events().is_err());
    assert!(session.snapshot().is_err());
}

#[test]
fn a_failed_enumeration_keeps_the_queued_events_for_the_next_events_call() {
    use tessera_backend::facets::{GlobalHotkeyRegister, KeyBinding, ShortcutAction};
    use tessera_backend_test_support::contract::chord;

    let client = Arc::new(MockAxClient::new());
    let session = MacOsAxSession::with_clock(client.clone(), Arc::new(FakeClock::new()));
    let ctrl_alt_j = chord("j", true, true);
    session
        .register(&[KeyBinding {
            chord: ctrl_alt_j.clone(),
            action: ShortcutAction::FocusClockwise,
        }])
        .expect("register");
    let (code, mods) =
        tessera_backend_macos::hotkeys::carbon_chord(&ctrl_alt_j, None).expect("resolvable chord");
    assert!(client.press_hotkey(code, mods));

    client.set_windows_failing(true);
    assert!(session.events().is_err());
    client.set_windows_failing(false);
    assert!(
        session
            .events()
            .expect("events")
            .contains(&BackendEvent::ShortcutTriggered(
                ShortcutAction::FocusClockwise
            )),
        "the press queued before the failed read must come out on the next good one"
    );
}

/// Every subrole the adapter reads is judged by the core's verdict for the kind it maps to; a
/// subrole outside the table names no kind, so the window is not followed at all.
#[test]
fn every_ax_subrole_is_judged_by_the_core_verdict() {
    use tessera_backend::{InspectionRequest, InspectionScope, TitleVisibility};
    use tessera_backend_macos::client::AxWindowKind;
    use tessera_core::rules::{
        AppWindowVerdict, WindowKind, WindowRuleSet, WindowTraits, is_app_window, managed_verdict,
    };

    let table = [
        ("AXStandardWindow", Some(WindowKind::Standard)),
        ("AXDialog", Some(WindowKind::Dialog)),
        ("AXFloatingWindow", Some(WindowKind::Palette)),
        ("AXSystemDialog", None),
        ("AXUnknown", None),
        ("", None),
    ];
    for (subrole, expected) in table {
        let ax_kind = AxWindowKind::from_ax(Some("AXWindow"), Some(subrole), None);
        assert_eq!(
            ax_kind.map(AxWindowKind::window_kind),
            expected,
            "{subrole:?}"
        );
        let verdict = is_app_window(Ok::<_, ()>(ax_kind.map(AxWindowKind::window_kind)));
        assert_eq!(verdict == AppWindowVerdict::AppWindow, expected.is_some());
        let Some(ax_kind) = ax_kind else { continue };

        let client = Arc::new(MockAxClient::new());
        client.set_trusted(true);
        let frame = Rect::new(10, 10, 400, 300).expect("rect");
        let mut window = make_test_window(WindowId::new(7), frame, true, true);
        window.kind = ax_kind;
        client.add_window(window);
        let session = MacOsAxSession::new(client);
        let listed = session
            .inspection()
            .expect("inspection")
            .windows(
                InspectionRequest {
                    scope: InspectionScope::All,
                    titles: TitleVisibility::Visible,
                },
                &WindowRuleSet::default(),
            )
            .expect("windows");
        let core = managed_verdict(
            expected.expect("a mapped subrole has a kind"),
            WindowTraits::default(),
        );
        assert_eq!(listed[0].is_managed, core.is_managed(), "{subrole}");
        assert_eq!(
            listed[0].unmanaged_reason,
            core.unmanaged_reason(),
            "{subrole}"
        );
    }
}
