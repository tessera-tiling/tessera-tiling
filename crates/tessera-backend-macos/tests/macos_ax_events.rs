// SPDX-License-Identifier: GPL-3.0-or-later
//! Event-driven (`AXObserver`-style) producer contract, proven with the fake client.
//!
//! The real producer (`AXObserver`, `NSWorkspace`, `CGDisplay` callback) only exists on
//! macOS and is UNRUN here; these tests pin the platform-neutral queueing logic it feeds.

use std::sync::Arc;
use std::time::Duration;

use crate::common;
use common::window;
use tessera_backend::EVENT_QUEUE_LIMIT;
use tessera_backend::FocusOutcome;
use tessera_backend::SessionInvalidation;
use tessera_backend::WarpOutcome;
use tessera_backend::WindowId;
use tessera_backend::WindowType;
use tessera_backend::capabilities::{BackendOperation, OperationSet};
use tessera_backend::facets::{WindowFocusRequest, WindowState};
use tessera_backend::operation::OperationResult;
use tessera_backend_test_support::FakeClock;
use tessera_backend_test_support::contract::declaration_mismatches;
use tessera_core::WorkspaceId;
use tessera_core::observed::Observed::{Known, Unknown};
use tessera_core::observed::ParentRelation;
use tessera_core::observed::Unobserved;

use tessera_backend::registry::{BackendEvent, BackendFactory, SessionDriver};
use tessera_backend_macos::client::{AxAttribute, AxClient, AxWindowKind, AxWindowState};
use tessera_backend_macos::mock::MockAxClient;
use tessera_backend_macos::{AxNotification, MacOsAxFactory, MacOsAxSession};
use tessera_core::geometry::Rect;
use tessera_core::handle::SessionEpoch;

fn rect(x: i32) -> Rect {
    Rect::new(x, 0, 800, 600).expect("rect")
}

#[test]
fn notifications_become_backend_events_without_polling() {
    let client = Arc::new(MockAxClient::observable());
    client.add_window(window(7, rect(0)));
    let session = MacOsAxSession::new(client.clone());
    let (w7, w8) = (WindowId::new(7), WindowId::new(8));

    // A change nobody announced is not seen: the session does not poll.
    client.add_window(window(9, rect(5)));
    client.remove_window(WindowId::new(9));
    assert!(session.events().expect("idle").is_empty());

    client.add_window(window(8, rect(10)));
    client.emit(AxNotification::WindowCreated(w8));
    assert_eq!(
        session.events().expect("created"),
        [BackendEvent::WindowAppeared(w8)]
    );

    client.emit(AxNotification::WindowMoved(w7, rect(40)));
    client.emit(AxNotification::WindowResized(w7, rect(40))); // same frame: coalesced away
    assert_eq!(
        session.events().expect("moved"),
        [BackendEvent::WindowFrameChanged {
            window: w7,
            frame: rect(40)
        }]
    );

    client.emit(AxNotification::FocusedWindowChanged(Some(w8)));
    client.emit(AxNotification::DisplaysReconfigured);
    client.remove_window(w7);
    client.emit(AxNotification::WindowDestroyed(w7));
    assert_eq!(
        session.events().expect("rest"),
        [
            BackendEvent::ActiveWindowChanged(Some(w8)),
            BackendEvent::OutputsChanged,
            BackendEvent::WindowDisappeared(w7),
        ]
    );
}

#[test]
fn a_flooded_queue_reports_event_loss() {
    let client = Arc::new(MockAxClient::observable());
    let session = MacOsAxSession::new(client.clone());
    for id in 1..=EVENT_QUEUE_LIMIT as u64 + 1 {
        client.emit(AxNotification::WindowCreated(WindowId::new(id)));
    }
    let drained = session.events().expect("drain");
    assert!(matches!(
        drained.first(),
        Some(BackendEvent::SessionInvalidated {
            reason: SessionInvalidation::EventLoss,
            ..
        })
    ));
}

/// The overflow suspends the app until the session says the inventory is whole again: one
/// `SnapshotReady`, after a snapshot, never before.
#[test]
fn a_flooded_queue_is_settled_by_the_next_complete_snapshot() {
    let client = Arc::new(MockAxClient::observable());
    let session = MacOsAxSession::new(client.clone());
    for id in 1..=EVENT_QUEUE_LIMIT as u64 + 1 {
        client.emit(AxNotification::WindowCreated(WindowId::new(id)));
    }
    let drained = session.events().expect("drain");
    assert!(matches!(
        drained.first(),
        Some(BackendEvent::SessionInvalidated { .. })
    ));
    assert!(session.events().expect("drain").is_empty());

    session.snapshot().expect("a complete snapshot");
    assert_eq!(
        session.events().expect("drain"),
        [BackendEvent::SnapshotReady {
            epoch: SessionEpoch::initial(),
            sequence: 1,
        }]
    );
    assert!(session.events().expect("drain").is_empty());
}

#[test]
fn dropping_the_session_stops_the_observation() {
    let client = Arc::new(MockAxClient::observable());
    let session = MacOsAxSession::new(client.clone());
    assert!(client.is_observed());
    drop(session);
    assert!(!client.is_observed());
}

#[test]
fn output_observe_is_advertised_only_with_a_producer() {
    let polling = Arc::new(MockAxClient::new());
    let observable = Arc::new(MockAxClient::observable());

    let probe = |client: &Arc<MockAxClient>| MacOsAxFactory::new(client.clone()).probe();
    assert!(
        !probe(&polling)
            .operations()
            .contains(BackendOperation::OutputObserve)
    );
    assert!(
        probe(&observable)
            .operations()
            .contains(BackendOperation::OutputObserve)
    );

    let session_ops =
        |client: &Arc<MockAxClient>| MacOsAxSession::new(client.clone()).session_operations();
    assert!(!session_ops(&polling).contains(BackendOperation::OutputObserve));
    assert!(session_ops(&observable).contains(BackendOperation::OutputObserve));

    // Without TCC trust no observer is started, so the claim must disappear too.
    observable.set_trusted(false);
    assert!(!session_ops(&observable).contains(BackendOperation::OutputObserve));
}

#[test]
fn session_operations_name_only_what_the_session_contract_serves() {
    let client = Arc::new(MockAxClient::observable());
    client.set_trusted(true);
    let session = MacOsAxSession::new(client);

    let ops = session.session_operations();

    let expected = OperationSet::empty()
        .with(BackendOperation::WindowEnumerate)
        .with(BackendOperation::WindowGeometryRead)
        .with(BackendOperation::WindowObserve)
        .with(BackendOperation::OutputObserve);
    assert_eq!(ops, expected);
}

#[test]
fn a_revoked_session_exposes_only_what_a_fresh_probe_declares() {
    let client = Arc::new(MockAxClient::observable());
    client.set_trusted(true);
    let factory = MacOsAxFactory::new(client.clone());
    let session = MacOsAxSession::new(client.clone());
    let trusted = declaration_mismatches(factory.probe().operations(), &session);
    assert_eq!(trusted, Vec::<String>::new(), "trusted session");

    client.set_trusted(false);
    session.events().expect("revocation drain");
    let revoked = declaration_mismatches(factory.probe().operations(), &session);
    assert_eq!(revoked, Vec::<String>::new(), "revoked session");
    assert!(!OperationSet::served_by(&session).contains(BackendOperation::OutputObserve));
}

fn state_of(minimized: bool, fullscreen: bool) -> AxWindowState {
    AxWindowState {
        minimized,
        fullscreen,
        modal: false,
        fixed_size: false,
        off_space: false,
    }
}

#[test]
fn state_title_and_space_notifications_become_relayout_events() {
    let client = Arc::new(MockAxClient::observable());
    let session = MacOsAxSession::new(client.clone());
    let w = WindowId::new(3);

    client.emit(AxNotification::WindowStateChanged(w, state_of(true, false)));
    client.emit(AxNotification::WindowMetadataChanged(w));
    client.emit(AxNotification::SpaceChanged);

    assert_eq!(
        session.events().expect("drain"),
        [
            BackendEvent::WindowStateChanged {
                window: w,
                state: WindowState {
                    iconic: Known(true),
                    fullscreen: Known(false),
                    maximized: Unknown(Unobserved::Unsupported),
                    modal: Known(false),
                    sticky: Unknown(Unobserved::Unsupported),
                    off_space: Known(false),
                    fixed_size: tessera_core::observed::Observed::Known(false),
                },
            },
            BackendEvent::WindowMetadataChanged(w),
            BackendEvent::WorkspaceChanged(WorkspaceId::SINGLE),
        ]
    );
}

#[test]
fn the_snapshot_reads_fullscreen_instead_of_assuming_false() {
    let client = Arc::new(MockAxClient::observable());
    let mut fullscreen = window(1, rect(0));
    fullscreen.fullscreen = true;
    client.add_window(fullscreen);
    client.add_window(window(2, rect(10)));
    let session = MacOsAxSession::new(client);

    let snapshot = session.snapshot().expect("snapshot");
    let state_of = |id: u64| {
        snapshot
            .windows
            .iter()
            .find(|w| w.window == WindowId::new(id))
            .expect("window")
            .state
    };
    assert_eq!(state_of(1).fullscreen, Known(true));
    assert_eq!(state_of(2).fullscreen, Known(false));
}

#[test]
fn dialogs_and_floating_windows_are_announced_as_non_tiled_transients() {
    let client = Arc::new(MockAxClient::observable());
    client.add_window(window(1, rect(0)));
    let mut dialog = window(2, rect(10));
    dialog.kind = AxWindowKind::Dialog;
    let mut palette = window(3, rect(20));
    palette.kind = AxWindowKind::Floating;
    let mut alone = window(4, rect(30));
    alone.kind = AxWindowKind::Dialog;
    alone.pid = Some(99);
    for w in [dialog, palette, alone] {
        client.add_window(w);
    }
    let session = MacOsAxSession::new(client);
    session.snapshot().expect("snapshot");

    let meta = |id: u64| {
        session
            .window_metadata(WindowId::new(id), None)
            .expect("metadata")
            .expect("listed")
    };
    let standard = meta(1);
    assert_eq!(standard.window_types, [WindowType::Normal]);
    assert_eq!(standard.parent, ParentRelation::KnownNone);
    assert_eq!(meta(2).window_types, [WindowType::Dialog]);
    assert_eq!(meta(2).parent, ParentRelation::Parent(WindowId::new(1)));
    assert_eq!(meta(3).window_types, [WindowType::Utility]);
    assert_eq!(meta(3).parent, ParentRelation::Parent(WindowId::new(1)));
    // No standard window in its app: transient all the same (no parent to name), so it still floats.
    assert_eq!(meta(4).window_types, [WindowType::Dialog]);
    assert_eq!(meta(4).parent, ParentRelation::TransientWithoutIdentity);
}

#[test]
fn an_idle_observed_tick_reads_no_inventory_until_an_event_or_the_heartbeat() {
    let client = Arc::new(MockAxClient::observable());
    client.add_window(window(1, rect(0)));
    let clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), clock.clone());

    assert!(session.tick().expect("first").snapshot.is_some());
    let after_first = client.windows_calls();

    let idle = session.tick().expect("idle");
    assert!(idle.snapshot.is_none() && idle.events.is_empty() && idle.failures.is_empty());
    assert_eq!(
        client.windows_calls(),
        after_first,
        "no enumeration when idle"
    );

    client.emit(AxNotification::WindowMetadataChanged(WindowId::new(1)));
    assert!(common::tick_until_snapshot(&session).snapshot.is_some());

    assert!(session.tick().expect("idle again").snapshot.is_none());
    clock.advance(Duration::from_secs(3));
    assert!(common::tick_until_snapshot(&session).snapshot.is_some());
}

/// The worker may finish the read before the tick that drains the notification's event: that
/// read already covers the event, so the same tick must not ask for a second one.
#[test]
fn an_event_whose_read_finished_before_the_tick_owes_no_second_read() {
    let client = Arc::new(MockAxClient::observable());
    client.add_window(window(1, rect(0)));
    let session = MacOsAxSession::with_clock(client.clone(), Arc::new(FakeClock::new()));
    assert!(session.tick().expect("first").snapshot.is_some());

    client.emit(AxNotification::WindowMetadataChanged(WindowId::new(1)));
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    assert!(session.wait_inventory(deadline), "the worker read");
    assert!(session.wait_inventory_idle(deadline), "the worker idle");

    let tick = session.tick().expect("tick");
    assert!(!tick.events.is_empty() && tick.snapshot.is_some());
    let reads = client.windows_calls();
    assert!(session.wait_inventory_idle(deadline));
    assert!(session.tick().expect("idle").snapshot.is_none());
    assert_eq!(client.windows_calls(), reads, "one event, one read");
}

/// M-2: activating another app's window posts no notification Tessera subscribes to, so a
/// delivered focus request must be observed on the next tick, not after the 3 s heartbeat that
/// outlasts the MCP's 2 s confirmation deadline.
#[test]
fn a_delivered_focus_request_is_observed_on_the_next_tick() {
    let client = Arc::new(MockAxClient::observable());
    client.set_trusted(true);
    let focusable = |id| {
        let mut w = window(id, rect(0));
        w.settable_attributes.insert(AxAttribute::Main);
        w
    };
    client.add_window(focusable(1));
    client.add_window(focusable(2));
    let clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), clock.clone());
    assert!(session.tick().expect("first").snapshot.is_some());

    session.focus(WindowId::new(2)).expect("focus");

    let tick = common::tick_until_snapshot(&session);
    let snapshot = tick
        .snapshot
        .expect("the request is observed without waiting for the heartbeat");
    assert_eq!(snapshot.active_window, Some(WindowId::new(2)));
}

/// M-2 (activation): ⌘Tab or a click on another app posts `FocusedWindowChanged` for the
/// frontmost app's focused window (the AppKit producer is host-only); the session turns it into
/// an active-window change and a snapshot on the next tick, without the 3 s heartbeat.
#[test]
fn an_app_activation_is_observed_on_the_next_tick_without_the_heartbeat() {
    let client = Arc::new(MockAxClient::observable());
    client.add_window(window(1, rect(0)));
    let clock = Arc::new(FakeClock::new());
    let session = MacOsAxSession::with_clock(client.clone(), clock.clone());
    assert!(session.tick().expect("first").snapshot.is_some());
    assert!(session.tick().expect("idle").snapshot.is_none());

    // The activated app's window gains focus; nothing else is announced and no time passes.
    let mut activated = window(2, rect(1000));
    activated.pid = Some(2);
    activated.focused = true;
    client.add_window(activated);
    client.emit(AxNotification::FocusedWindowChanged(Some(WindowId::new(2))));

    let tick = common::tick_until_snapshot(&session);
    assert_eq!(
        tick.events,
        [BackendEvent::ActiveWindowChanged(Some(WindowId::new(2)))]
    );
    let snapshot = tick
        .snapshot
        .expect("the activation is observed without waiting for the heartbeat");
    assert_eq!(snapshot.active_window, Some(WindowId::new(2)));
}

#[test]
fn the_pointer_warps_to_the_center_of_the_focused_window() {
    let client = Arc::new(MockAxClient::observable());
    let mut focused = window(1, rect(100));
    focused.focused = true;
    focused.focused_in_app = true;
    client.add_window(focused);
    client.add_window(window(2, rect(1000)));
    let session = MacOsAxSession::new(client.clone());
    let outcome = |id: u64| session.warp_pointer(WindowId::new(id)).expect("warp");

    assert!(matches!(
        outcome(1),
        OperationResult::Applied {
            observed: WarpOutcome::Executed { .. },
            ..
        }
    ));
    assert_eq!(client.pointer_location(), Some((500, 300)));

    // A window without focus keeps the pointer where it is.
    client.set_pointer(false, 5, 5);
    assert!(matches!(
        outcome(2),
        OperationResult::Applied {
            observed: WarpOutcome::NoOp { .. },
            ..
        }
    ));
    assert_eq!(client.pointer_location(), Some((5, 5)));

    // A refused warp is reported as a failed request, never as applied.
    client.set_fail_warp(true);
    assert!(session.warp_pointer(WindowId::new(1)).is_err());
}

#[test]
fn a_held_button_allows_one_focus_request_but_no_pointer_warp() {
    let client = Arc::new(MockAxClient::observable());
    let mut target = window(1, rect(100));
    target.settable_attributes.insert(AxAttribute::Main);
    client.add_window(target);
    client.set_pointer(false, 5, 5);
    client.set_any_button_down(true);
    let session = MacOsAxSession::new(client.clone());

    assert!(matches!(
        session.focus(WindowId::new(1)).expect("focus"),
        OperationResult::Applied {
            observed: FocusOutcome::Executed { .. },
            ..
        }
    ));
    let focus_requests = client
        .write_history()
        .iter()
        .filter(|action| {
            matches!(
                action,
                tessera_backend_macos::mock::AxWriteAction::SetFocused { .. }
            )
        })
        .count();
    assert_eq!(focus_requests, 1);

    assert!(matches!(
        session.warp_pointer(WindowId::new(1)).expect("warp"),
        OperationResult::Applied {
            observed: WarpOutcome::NoOp { .. },
            ..
        }
    ));
    assert_eq!(client.pointer_warp_calls(), 0);
    assert_eq!(client.pointer_location(), Some((5, 5)));
}

/// Mouse-follows-focus runs right after the focus request: the target app is not frontmost
/// yet (`NSWorkspace` lags), but its window already reports `AXFocused`. The pointer follows.
#[test]
fn the_pointer_follows_a_focus_request_before_the_app_is_frontmost() {
    let client = Arc::new(MockAxClient::observable());
    client.set_trusted(true);
    client.set_activation_lags(true);
    let mut target = window(2, rect(1000));
    target.settable_attributes.insert(AxAttribute::Main);
    client.add_window(window(1, rect(100)));
    client.add_window(target);
    let session = MacOsAxSession::new(client.clone());
    let id = WindowId::new(2);

    assert!(matches!(
        session.focus(id).expect("focus"),
        OperationResult::Applied {
            observed: FocusOutcome::Executed { .. },
            ..
        }
    ));
    assert!(matches!(
        session.warp_pointer(id).expect("warp"),
        OperationResult::Applied {
            observed: WarpOutcome::Executed { .. },
            ..
        }
    ));
    assert_eq!(client.pointer_location(), Some((1400, 300)));
}

/// The target app refuses the activation while the frontmost app's key window keeps
/// `AXFocused`: the target's own `AXFocused` write lands, yet it owns no keyboard focus.
/// The focus is not applied and the pointer stays where it is.
#[test]
fn a_refused_activation_is_no_focus_and_no_pointer_warp() {
    let client = Arc::new(MockAxClient::observable());
    client.set_trusted(true);
    client.set_activation_refused(true);
    let mut front = window(1, rect(100));
    front.focused = true;
    front.focused_in_app = true;
    let mut target = window(2, rect(1000));
    target.pid = Some(2);
    target.settable_attributes.insert(AxAttribute::Main);
    client.add_window(front);
    client.add_window(target);
    client.set_pointer(false, 5, 5);
    let session = MacOsAxSession::new(client.clone());
    let id = WindowId::new(2);

    assert!(matches!(
        session.focus(id).expect("focus"),
        OperationResult::Partial {
            observed: Some(FocusOutcome::NoOp { .. }),
            ..
        }
    ));
    assert!(matches!(
        session.warp_pointer(id).expect("warp"),
        OperationResult::Applied {
            observed: WarpOutcome::NoOp { .. },
            ..
        }
    ));
    assert_eq!(client.pointer_location(), Some((5, 5)));
    assert!(client.window(WindowId::new(1)).expect("front").focused);
}

/// The one `SessionRestarted` a drain leads with, on an epoch past the initial one.
fn assert_restarted(events: &[BackendEvent]) {
    assert!(
        matches!(
            events,
            [BackendEvent::SessionInvalidated {
                epoch,
                reason: SessionInvalidation::SessionRestarted
            }] if *epoch != SessionEpoch::initial()
        ),
        "{events:?}"
    );
}

#[test]
fn a_wake_is_a_restarted_session() {
    let client = Arc::new(MockAxClient::observable());
    let session = MacOsAxSession::new(client.clone());

    client.emit(AxNotification::Awake);

    assert_restarted(&session.events().expect("drain"));
}

#[test]
fn a_returning_session_is_a_restarted_session() {
    let client = Arc::new(MockAxClient::observable());
    let session = MacOsAxSession::new(client.clone());

    client.emit(AxNotification::SessionActive(false));
    assert!(session.events().expect("drain").is_empty());
    client.emit(AxNotification::SessionActive(true));

    assert_restarted(&session.events().expect("drain"));
}

#[test]
fn an_inactive_session_writes_nothing_and_says_the_capability_is_unavailable() {
    let client = Arc::new(MockAxClient::observable());
    client.set_trusted(true);
    let session = MacOsAxSession::new(client.clone());
    client.emit(AxNotification::SessionActive(false));
    session.events().expect("drain");

    let result = session.focus(WindowId::new(1)).expect("focus");

    assert!(
        matches!(result, OperationResult::Unsupported { .. }),
        "{result:?}"
    );
    assert_eq!(client.write_count(), 0);
}

/// Whether the core placement projection tiles an ordinary window in this reported state.
fn tiled(state: WindowState) -> bool {
    let mut window = tessera_core::observed::Window::new(
        WindowId::new(1),
        tessera_core::OutputId::new(1),
        WorkspaceId::SINGLE,
    );
    window.observed.minimized = state.iconic;
    window.observed.off_space = state.off_space;
    window.observed.fullscreen = state.fullscreen;
    window.observed.maximized = state.maximized;
    window.observed.modal = state.modal;
    window.observed.fixed_size = state.fixed_size;
    window.placement().is_tiled()
}

/// A window on another Space is a fact the snapshot reports, not a minimize: it is not iconic, it
/// is off this Space, and it stays out of the tiling until it is back.
#[test]
fn a_window_on_another_space_reads_as_off_space_and_not_minimized() {
    let client = Arc::new(MockAxClient::observable());
    client.add_window(window(1, rect(0)));
    let mut away = window(2, rect(10));
    away.off_space = true;
    client.add_window(away);
    let mut minimized = window(3, rect(20));
    minimized.minimized = true;
    client.add_window(minimized);
    let session = MacOsAxSession::new(client.clone());

    let state_of = |session: &MacOsAxSession<MockAxClient>, id: u64| {
        session
            .snapshot()
            .expect("snapshot")
            .windows
            .iter()
            .find(|w| w.window == WindowId::new(id))
            .expect("window")
            .state
    };
    let (on_screen, away, minimized) = (
        state_of(&session, 1),
        state_of(&session, 2),
        state_of(&session, 3),
    );
    assert!(tiled(on_screen) && on_screen.off_space == Known(false));
    assert!(away.off_space == Known(true) && away.iconic == Known(false) && !tiled(away));
    assert!(
        minimized.iconic == Known(true) && minimized.off_space == Known(false) && !tiled(minimized)
    );

    // The Space comes back: the same window is tileable again.
    let mut back = client.window(WindowId::new(2)).expect("window");
    back.off_space = false;
    client.add_window(back);
    assert!(tiled(state_of(&session, 2)));
}

/// Fullscreen and off-Space are independent raw facts: the adapter reports both for a fullscreen
/// window on another Space, and only fullscreen for the same window on the active Space.
#[test]
fn a_fullscreen_window_reports_off_space_only_while_its_space_is_not_active() {
    let client = Arc::new(MockAxClient::observable());
    let mut fullscreen = window(1, rect(0));
    fullscreen.fullscreen = true;
    fullscreen.off_space = true;
    client.add_window(fullscreen);
    let session = MacOsAxSession::new(client.clone());
    let state = |session: &MacOsAxSession<MockAxClient>| {
        session.snapshot().expect("snapshot").windows[0].state
    };

    let away = state(&session);
    assert!(away.fullscreen == Known(true) && away.off_space == Known(true));

    let mut here = client.window(WindowId::new(1)).expect("window");
    here.off_space = false;
    client.add_window(here);
    let here = state(&session);
    assert!(here.fullscreen == Known(true) && here.off_space == Known(false));
}

/// One wake is one restart: a single `SessionRestarted`, however many windows are tiled.
#[test]
fn one_wake_queues_exactly_one_re_read() {
    let client = Arc::new(MockAxClient::observable());
    client.add_window(window(1, rect(0)));
    client.add_window(window(2, rect(10)));
    let session = MacOsAxSession::new(client.clone());
    session.events().expect("drain");

    client.emit(AxNotification::Awake);

    assert_restarted(&session.events().expect("drain"));
    assert!(session.events().expect("drain").is_empty());
}

/// A window list that cannot be enumerated reaches the direct `events()`
/// caller as an error, never as silence with fabricated disappearances.
#[test]
fn events_returns_window_enumeration_error() {
    let client = Arc::new(MockAxClient::new());
    client.set_trusted(true);
    client.add_window(window(1, rect(0)));
    let session = MacOsAxSession::new(client.clone());
    let _ = session.tick().expect("seeding tick");

    client.set_windows_failing(true);
    let _ = session
        .events()
        .expect_err("enumeration failure must surface");
    // The queue stays untouched: no disappearance was fabricated.
    client.set_windows_failing(false);
    assert!(
        session
            .events()
            .expect("drain after recovery")
            .iter()
            .all(|e| !matches!(e, BackendEvent::WindowDisappeared(_))),
        "recovery fabricated a disappearance"
    );
}

/// macOS 27.3 windows refuse `AXFocused` but accept `AXMain`: a focus request must still go
/// through (it carries the app activation and the raise), or hover focus, the focus shortcuts
/// and the pointer warp all answer `Unsupported`.
#[test]
fn a_window_that_only_lets_ax_main_be_set_can_be_focused() {
    let client = Arc::new(MockAxClient::observable());
    client.set_trusted(true);
    let mut target = window(2, rect(1000));
    assert!(!target.settable_attributes.contains(&AxAttribute::Focused));
    target.settable_attributes.insert(AxAttribute::Main);
    client.add_window(window(1, rect(100)));
    client.add_window(target);
    let session = MacOsAxSession::new(client);

    assert!(matches!(
        session.focus(WindowId::new(2)).expect("focus"),
        OperationResult::Applied {
            observed: FocusOutcome::Executed { .. },
            ..
        }
    ));
}

#[test]
fn a_declaration_equals_what_the_session_facets_derive_for_every_host() {
    use tessera_backend::registry::BackendFactory;
    use tessera_backend_macos::adapter::MacOsAxFactory;
    use tessera_backend_test_support::contract::derived_capability_violations_of;

    for (trusted, observable) in [(true, true), (true, false), (false, false)] {
        let client = Arc::new(if observable {
            MockAxClient::observable()
        } else {
            MockAxClient::new()
        });
        client.set_trusted(trusted);
        client.set_pointer(false, 0, 0);
        let declared = MacOsAxFactory::new(client.clone()).probe().operations();
        let session = MacOsAxSession::new(client);
        assert_eq!(
            derived_capability_violations_of(declared, &session),
            Vec::<String>::new(),
            "trusted={trusted} observable={observable}"
        );
    }
}
