// SPDX-License-Identifier: GPL-3.0-or-later
//! Event stream ordering, gating and backlog contracts.

use crate::fake_script::{Daemon, QUICK, answer, page, rect, serve_on_bus, window};
use crate::{admitting_adapter, appeared, outcome, refused, resync};
use std::collections::HashSet;
use std::sync::Arc;
use std::thread;
use std::time::Duration;
use tessera_backend::IpcFault;
use tessera_backend::operation::{DiagnosticCode, OperationId, OperationResult};
use tessera_backend::registry::BackendFactory;
use tessera_backend::registry::{BackendEvent, UnavailableReason};
use tessera_backend::{EVENT_QUEUE_LIMIT, SessionInvalidation, Slot};
use tessera_backend_bridge::{
    submit_activate_workspace, submit_and_observe_geometry, submit_focus,
};
use tessera_backend_kwin::Timeouts;
use tessera_backend_kwin::error::KWinIpcError;
use tessera_backend_kwin::fake_script::transport;
use tessera_backend_kwin::protocol::{
    KWinCommand, KWinEvent, KWinPush, KWinReply, KWinResponse, OperationReply,
};
use tessera_core::WorkspaceId;
use tessera_core::layout::WindowId;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn unmanaged_window_events_are_filtered_and_focus_is_cleared() {
    use tessera_backend::SessionDriver;
    use tessera_backend_bridge::WireWindowType::{
        Desktop, Dialog, Dock, DropdownMenu, Menu, Notification, PopupMenu, Splash, System,
        Toolbar, Tooltip, Utility,
    };
    use tessera_backend_kwin::KWinSessionDriver;
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let driver = KWinSessionDriver::new(Arc::clone(&daemon.client));
    let mut seq = 0;
    let mut next = || {
        seq += 1;
        seq
    };
    // Dialogs and utilities float, system surfaces are never managed: neither is tiled.
    for window_type in [
        Dialog,
        Utility,
        Toolbar,
        Splash,
        Notification,
        PopupMenu,
        DropdownMenu,
        Menu,
        Tooltip,
        Dock,
        Desktop,
        System,
    ] {
        for event in [
            KWinEvent::WindowAppeared {
                seq: next(),
                epoch,
                window_id: 8,
                window_type,
            },
            KWinEvent::PointerEntered {
                seq: next(),
                epoch,
                window_id: 8,
                window_type,
            },
            KWinEvent::ActiveWindowChanged {
                seq: next(),
                epoch,
                window_id: Some(8),
                window_type,
            },
        ] {
            assert_eq!(script.push(&KWinPush::Event(event)), KWinReply::Accepted);
        }
    }
    assert_eq!(
        script.push(&KWinPush::Event(appeared(next(), epoch, 7))),
        KWinReply::Accepted
    );
    let events = driver.events().expect("events drain");
    let cleared = BackendEvent::ActiveWindowChanged(None);
    assert!(
        events
            .iter()
            .all(|event| *event == cleared
                || *event == BackendEvent::WindowAppeared(WindowId::new(7))),
        "an unmanaged window leaked into the events: {events:?}"
    );
    assert!(events.contains(&BackendEvent::WindowAppeared(WindowId::new(7))));
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn events_arrive_in_order_and_a_sequence_gap_gates_mutations_until_a_resnapshot() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let disappeared = KWinEvent::WindowDisappeared {
        seq: 2,
        epoch,
        window_id: 7,
        window_type: tessera_backend_bridge::WireWindowType::Normal,
    };

    assert_eq!(
        script.push(&KWinPush::Event(appeared(1, epoch, 7))),
        KWinReply::Accepted
    );
    assert_eq!(
        script.push(&KWinPush::Event(disappeared.clone())),
        KWinReply::Accepted
    );
    assert_eq!(
        daemon.client.drain_events(),
        [appeared(1, epoch, 7), disappeared]
    );
    assert!(daemon.client.drain_events().is_empty());

    // Sequence 3 never arrives: 4 is dropped and the daemon wants a fresh snapshot.
    assert_eq!(
        script.push(&KWinPush::Event(appeared(4, epoch, 8))),
        KWinReply::Accepted
    );
    assert!(daemon.client.drain_events().is_empty());
    assert_eq!(
        submit_and_observe_geometry(
            &mut transport(&daemon.client),
            epoch,
            OperationId::FIRST,
            WindowId::new(7),
            rect(0, 0, 800, 600)
        )
        .unwrap_err(),
        KWinIpcError::Fault(IpcFault::ResnapshotRequired)
    );

    let script_thread = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(7)]))
    });
    daemon.client.fetch_snapshot().expect("a clean resnapshot");
    script_thread.join().expect("the script thread ends");

    // The stream resumes right after the gap.
    assert_eq!(
        script.push(&KWinPush::Event(appeared(5, epoch, 9))),
        KWinReply::Accepted
    );
    assert_eq!(daemon.client.drain_events(), [appeared(5, epoch, 9)]);
}

/// A replayed (older) sequence number is dropped and forces a resnapshot, but never rewinds the
/// expected sequence: the live stream that follows is still accepted in order.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_replayed_sequence_never_rewinds_the_expected_one() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    for seq in 1..=3 {
        assert_eq!(
            script.push(&KWinPush::Event(appeared(seq, epoch, 7))),
            KWinReply::Accepted
        );
    }
    assert_eq!(daemon.client.drain_events().len(), 3);

    assert_eq!(
        script.push(&KWinPush::Event(appeared(1, epoch, 7))),
        KWinReply::Accepted
    );
    assert!(
        daemon.client.drain_events().is_empty(),
        "the replay is dropped"
    );
    assert_eq!(
        submit_and_observe_geometry(
            &mut transport(&daemon.client),
            epoch,
            OperationId::FIRST,
            WindowId::new(7),
            rect(0, 0, 800, 600)
        )
        .unwrap_err(),
        KWinIpcError::Fault(IpcFault::ResnapshotRequired)
    );

    let script_thread = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(7)]))
    });
    daemon.client.fetch_snapshot().expect("a clean resnapshot");
    script_thread.join().expect("the script thread ends");

    // The next live event is 4: it was not rewound to 2.
    assert_eq!(
        script.push(&KWinPush::Event(appeared(4, epoch, 9))),
        KWinReply::Accepted
    );
    assert_eq!(daemon.client.drain_events(), [appeared(4, epoch, 9)]);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn reconnecting_binds_a_new_epoch_and_refuses_everything_stamped_with_the_old_one() {
    let Some(daemon) = Daemon::start(Timeouts {
        poll: Duration::from_secs(5),
        ..QUICK
    }) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let old = script.open();
    assert_eq!(old, 1);

    // A poll parked on the old epoch is refused after the new hello.
    let parked_script = script.clone();
    let parked = thread::spawn(move || parked_script.poll(old));
    let new = script.open();
    assert_eq!(new, 2);
    assert_eq!(daemon.client.epoch(), 2);
    refused(parked.join().expect("the parked poll ends"));

    assert!(refused(script.poll(old)).contains("stale epoch"));
    let late_response = KWinPush::Response {
        epoch: old,
        response: outcome(OperationReply::Applied {
            operation_id: 1,
            observed_frame: None,
            signal_monotonic_us: None,
        }),
    };
    assert!(refused(script.push(&late_response)).contains("stale response epoch"));
    let late_event = KWinPush::Event(KWinEvent::OutputsChanged { seq: 1, epoch: old });
    assert!(refused(script.push(&late_event)).contains("stale event epoch"));
    assert_eq!(
        submit_and_observe_geometry(
            &mut transport(&daemon.client),
            old,
            OperationId::FIRST,
            WindowId::new(7),
            rect(0, 0, 800, 600)
        )
        .unwrap_err(),
        KWinIpcError::Fault(IpcFault::StaleEpoch {
            command_epoch: old,
            active_epoch: new
        })
    );
    assert!(daemon.client.drain_events().is_empty());

    // The new epoch works, and its event sequence starts over at 1.
    assert_eq!(
        script.push(&KWinPush::Event(appeared(1, new, 7))),
        KWinReply::Accepted
    );
    assert_eq!(daemon.client.drain_events(), [appeared(1, new, 7)]);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_command_that_gets_no_answer_drops_the_session_and_is_not_replayed_into_the_next_one() {
    let Some(daemon) = Daemon::start(Timeouts {
        command: Duration::from_millis(200),
        ..QUICK
    }) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let old = script.open();
    resync(&daemon.client, &script, old);

    // Nobody polls, so nobody answers.
    assert_eq!(
        submit_and_observe_geometry(
            &mut transport(&daemon.client),
            old,
            OperationId::FIRST,
            WindowId::new(7),
            rect(0, 0, 800, 600)
        )
        .expect("a result, not an error"),
        OperationResult::Partial {
            observed: None,
            detail: DiagnosticCode::ConfirmationTimeout
        }
    );
    assert!(!daemon.client.is_connected());
    let late_response = KWinPush::Response {
        epoch: old,
        response: outcome(OperationReply::Applied {
            operation_id: 1,
            observed_frame: None,
            signal_monotonic_us: None,
        }),
    };
    assert!(refused(script.push(&late_response)).contains("no session"));

    let new = script.open();
    assert_eq!(script.poll(new), KWinReply::Idle);
}

/// A state operation nobody answers times out, drops the session and is not an `Applied`.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_state_operation_that_gets_no_answer_times_out_and_drops_the_session() {
    let Some(daemon) = Daemon::start(Timeouts {
        command: Duration::from_millis(200),
        ..QUICK
    }) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.hello_announcing(&["focus_window"]);
    resync(&daemon.client, &script, epoch);
    assert_eq!(
        submit_focus(
            &mut transport(&daemon.client),
            epoch,
            OperationId::FIRST,
            WindowId::new(7)
        )
        .expect("a result, not an error"),
        OperationResult::Partial {
            observed: None,
            detail: DiagnosticCode::ConfirmationTimeout
        }
    );
    assert!(!daemon.client.is_connected());
}

/// A state operation the script did not announce is Unsupported and never queued for it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_unannounced_state_operation_is_unsupported_and_never_sent() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.hello_announcing(&["focus_window"]);
    let result = submit_activate_workspace(
        &mut transport(&daemon.client),
        epoch,
        OperationId::FIRST,
        WorkspaceId::new(2),
    )
    .expect("a result, not an error");
    assert_eq!(
        result,
        OperationResult::Unsupported {
            reason: DiagnosticCode::CapabilityUnavailable
        }
    );
    assert_eq!(script.poll(epoch), KWinReply::Idle);
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_silent_script_is_dropped_after_the_liveness_timeout_and_mutations_stop() {
    let clock = Arc::new(tessera_backend_test_support::FakeClock::new());
    let Some(daemon) = Daemon::start_with_clock(
        Timeouts {
            liveness: Duration::from_millis(150),
            ..QUICK
        },
        clock.clone(),
    ) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    assert!(daemon.client.is_connected());

    clock.advance(Duration::from_millis(151));
    assert!(!daemon.client.is_connected());
    assert_eq!(
        submit_and_observe_geometry(
            &mut transport(&daemon.client),
            epoch,
            OperationId::FIRST,
            WindowId::new(7),
            rect(0, 0, 800, 600)
        )
        .expect("a result, not a transport error"),
        OperationResult::Unsupported {
            reason: DiagnosticCode::CapabilityUnavailable
        }
    );
    assert_eq!(
        daemon.client.fetch_snapshot().unwrap_err(),
        KWinIpcError::Fault(IpcFault::Disconnected)
    );

    assert_eq!(script.open(), epoch + 1);
    assert!(daemon.client.is_connected());
}

/// A script gone silent suspends the session instead of failing it: the tick still answers, says
/// the integration is lost (never an inventory failure, whose streak ends the daemon), tells the
/// app once, and reads the snapshot again when the script's own `Hello` returns.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_lost_script_suspends_the_session_and_its_return_resumes_it() {
    use tessera_backend::registry::{ObservationStage, SessionDriver};
    use tessera_backend_kwin::KWinSessionDriver;

    let clock = Arc::new(tessera_backend_test_support::FakeClock::new());
    let Some(daemon) = Daemon::start_with_clock(
        Timeouts {
            liveness: Duration::from_millis(150),
            ..QUICK
        },
        clock.clone(),
    ) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let driver = KWinSessionDriver::new(Arc::clone(&daemon.client));
    let epoch = script.open();
    let reading = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(7)]))
    });
    let connected = driver.tick().expect("a connected tick");
    reading.join().expect("the script thread ends");
    assert!(connected.snapshot.is_some());
    assert!(connected.failures.is_empty());

    clock.advance(Duration::from_millis(151));
    let lost = driver.tick().expect("a lost script is not a backend error");
    assert!(lost.snapshot.is_none());
    assert_eq!(
        lost.failures
            .iter()
            .map(|failure| failure.stage)
            .collect::<Vec<_>>(),
        [ObservationStage::Integration]
    );
    assert!(
        matches!(
            lost.events.as_slice(),
            [BackendEvent::SessionInvalidated {
                reason: SessionInvalidation::IntegrationLost,
                ..
            }]
        ),
        "unexpected events: {:?}",
        lost.events
    );
    let still_lost = driver.tick().expect("a still lost tick");
    assert!(still_lost.snapshot.is_none());
    assert!(
        still_lost.events.is_empty(),
        "the loss is told once: {:?}",
        still_lost.events
    );
    assert_eq!(still_lost.failures.len(), 1);

    let back = script.open();
    assert_eq!(back, epoch + 1);
    let reading = answer(&script, back, 1, move |_| {
        KWinResponse::SnapshotPage(page(back, 0, 1, vec![window(7)]))
    });
    let resumed = driver.tick().expect("a resumed tick");
    reading.join().expect("the script thread ends");
    assert!(resumed.snapshot.is_some());
    assert!(resumed.failures.is_empty());
    let released = driver.events().expect("events");
    assert!(
        matches!(released.first(), Some(BackendEvent::SnapshotReady { .. })),
        "the app is released once the snapshot was read: {released:?}"
    );
}

/// A drag cut short by the script going silent leaves no window held: the drag-finished that
/// would release it can never come.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_lost_script_releases_the_window_a_drag_was_holding() {
    use tessera_backend::registry::SessionDriver;
    use tessera_backend_kwin::KWinSessionDriver;
    use tessera_backend_kwin::protocol::WireRect;

    let clock = Arc::new(tessera_backend_test_support::FakeClock::new());
    let Some(daemon) = Daemon::start_with_clock(
        Timeouts {
            liveness: Duration::from_millis(150),
            ..QUICK
        },
        clock.clone(),
    ) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let driver = KWinSessionDriver::new(Arc::clone(&daemon.client));
    let epoch = script.open();
    let started = KWinEvent::WindowDragStarted {
        seq: 1,
        epoch,
        window_id: 5,
        window_type: tessera_backend_bridge::WireWindowType::Normal,
        frame: Some(WireRect::new(10, 20, 300, 200)),
    };
    assert_eq!(script.push(&KWinPush::Event(started)), KWinReply::Accepted);
    let reading = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(5)]))
    });
    driver.tick().expect("a connected tick");
    reading.join().expect("the script thread ends");
    assert_eq!(driver.held_windows(), HashSet::from([WindowId::new(5)]));

    clock.advance(Duration::from_millis(151));
    driver.tick().expect("a lost script is not a backend error");
    assert!(driver.held_windows().is_empty());
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_adapter_is_available_only_while_the_script_is_connected() {
    let adapter = admitting_adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    assert_eq!(
        adapter.probe().reason(),
        Some(&UnavailableReason::IntegrationAbsent {
            kind: tessera_backend::IntegrationKind::CompositorScript
        })
    );

    let epoch = script.open();
    let probe = adapter.probe();
    assert!(probe.is_available());
    let driver = adapter
        .open(&probe)
        .expect("an available probe opens a session");

    let script_thread = answer(&script, epoch, 2, move |command| match command {
        KWinCommand::RequestSnapshotPage { .. } => {
            KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(7)]))
        }
        KWinCommand::MoveResizeWindow {
            operation_id,
            frame,
            ..
        } => outcome(OperationReply::Applied {
            operation_id: *operation_id,
            observed_frame: Some(*frame),
            signal_monotonic_us: None,
        }),
        other => panic!("unexpected {other:?}"),
    });
    assert_eq!(driver.snapshot().expect("a snapshot").windows.len(), 1);
    let result = driver
        .geometry_request()
        .expect("the driver moves windows")
        .request(WindowId::new(7), rect(0, 0, 800, 600))
        .expect("a result");
    assert!(result.is_applied());
    script_thread.join().expect("the script thread ends");

    assert_eq!(
        script.push(&KWinPush::Event(appeared(1, epoch, 7))),
        KWinReply::Accepted
    );
    let events = driver.events().expect("events");
    assert!(
        matches!(events.as_slice(), [BackendEvent::WindowAppeared(id)] if *id == WindowId::new(7)),
        "unexpected events: {events:?}"
    );
}

/// The backlog is bounded; an overflow drops the oldest and demands a resnapshot.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_event_backlog_is_bounded_and_an_overflow_demands_a_resnapshot() {
    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let total = EVENT_QUEUE_LIMIT as u64 + 10;
    for seq in 1..=total {
        assert_eq!(
            script.push(&KWinPush::Event(appeared(seq, epoch, 7))),
            KWinReply::Accepted
        );
    }
    let slots = daemon.client.drain_slots();
    assert_eq!(slots.first(), Some(&Slot::Lost { dropped: 10 }));
    assert_eq!(slots.len(), EVENT_QUEUE_LIMIT + 1);
    let events: Vec<_> = slots
        .into_iter()
        .filter_map(|slot| match slot {
            Slot::Event(event) => Some(event),
            Slot::Lost { .. } => None,
        })
        .collect();
    assert_eq!(events.len(), EVENT_QUEUE_LIMIT);
    assert_eq!(events.first().map(KWinEvent::seq), Some(11));
    assert_eq!(events.last().map(KWinEvent::seq), Some(total));
    assert_eq!(
        submit_and_observe_geometry(
            &mut transport(&daemon.client),
            epoch,
            OperationId::FIRST,
            WindowId::new(7),
            rect(0, 0, 800, 600)
        )
        .unwrap_err(),
        KWinIpcError::Fault(IpcFault::ResnapshotRequired)
    );
}

/// An overflowing event backlog emits `Slot::Lost`, which invalidates the session with
/// `SessionInvalidation::EventLoss` until a fresh snapshot is read.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn kwin_event_overflow_invalidates_session_with_event_loss_until_resnapshot() {
    use tessera_backend::registry::SessionDriver;
    use tessera_backend_kwin::KWinSessionDriver;

    let Some(daemon) = Daemon::start(QUICK) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let driver = KWinSessionDriver::new(Arc::clone(&daemon.client));
    let epoch = script.open();
    let total = EVENT_QUEUE_LIMIT as u64 + 10;
    for seq in 1..=total {
        assert_eq!(
            script.push(&KWinPush::Event(appeared(seq, epoch, 7))),
            KWinReply::Accepted
        );
    }

    let events = driver.events().expect("events");
    assert_eq!(events.len(), EVENT_QUEUE_LIMIT + 1);
    assert!(
        matches!(
            events.first(),
            Some(BackendEvent::SessionInvalidated {
                reason: SessionInvalidation::EventLoss,
                ..
            })
        ),
        "expected EventLoss invalidation first, got {:?}",
        events.first()
    );

    let reading = answer(&script, epoch, 1, move |_| {
        KWinResponse::SnapshotPage(page(epoch, 0, 1, vec![window(7)]))
    });
    driver.snapshot().expect("resnapshot after event loss");
    reading.join().expect("the script thread ends");

    let released = driver.events().expect("released");
    assert!(
        matches!(released.first(), Some(BackendEvent::SnapshotReady { .. })),
        "expected SnapshotReady after resnapshot, got {released:?}"
    );
}

/// A pushed event makes `wake_fd` readable, so the app loop sleeps while idle instead
/// of querying the inventory 62 times a second. Draining the events clears readability.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_pushed_event_makes_the_wake_fd_readable_and_draining_clears_it() {
    use rustix::event::{PollFd, PollFlags, Timespec, poll};

    let adapter = admitting_adapter();
    let Some(_bus) = serve_on_bus(|builder| adapter.serve(builder)) else {
        return;
    };
    let script = crate::fake_script::connect_script();
    let epoch = script.open();
    let driver = adapter.open_inspection().expect("the inspection session");

    let wake_fd = driver.wake_fd().expect("driver must provide a wake_fd");
    let readable = || {
        let mut fds = [PollFd::new(&wake_fd, PollFlags::IN)];
        let zero = Timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        poll(&mut fds, Some(&zero))
            .is_ok_and(|ready| ready == 1 && fds[0].revents().contains(PollFlags::IN))
    };

    // script.open() (a Hello) wrote a wake byte so the session captures the initial snapshot.
    assert!(
        readable(),
        "Hello must make the descriptor readable before events are drained"
    );

    // Draining events clears that Hello wakeup.
    let initial_events = driver.events().expect("events drain");
    assert!(initial_events.is_empty());

    // The idle descriptor has no unread bytes.
    assert!(
        !readable(),
        "idle descriptor must not be readable after initial drain"
    );

    // Pushing an event must write a wake byte.
    assert_eq!(
        script.push(&KWinPush::Event(appeared(1, epoch, 42))),
        KWinReply::Accepted
    );

    // Assert readable after push before draining.
    assert!(
        readable(),
        "pushed event must make descriptor readable before events() drains it"
    );

    // Draining events must consume the wake byte and return the event.
    let events = driver.events().expect("events drain");
    assert_eq!(events.len(), 1);

    // Must be drained after events() returns.
    assert!(
        !readable(),
        "descriptor must be drained after events() returns"
    );

    // Push a second event to verify repeatability.
    assert_eq!(
        script.push(&KWinPush::Event(appeared(2, epoch, 43))),
        KWinReply::Accepted
    );
    assert!(
        readable(),
        "second pushed event must make descriptor readable"
    );
    let second_events = driver.events().expect("second events drain");
    assert_eq!(second_events.len(), 1);
    assert!(
        !readable(),
        "descriptor must be drained after second events() returns"
    );
}
