// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! The session driver (what the daemon polls) across a Shell restart, against the shipped
//! `extension.js` in a real headless GNOME Shell: the Shell is killed and started again, and the
//! one driver, never reopened, must suspend (no window reported, every operation unsupported, an
//! `Integration` diagnostic each tick), then redial by itself, observe the new session under a
//! new epoch and be released by `SnapshotReady`.
//! the `gnome-wayland` live session runs `<compiled smoke_gnome_driver_restart test binary>`. It is its own
//! test binary, hence its own container run, because it replaces the profile's compositor. Outside
//! that profile it reports UNRUN.

use std::time::{Duration, Instant};

use rustix::process::{Pid, Signal, kill_process};
use tessera_backend::SessionInvalidation;
use tessera_backend::facets::GeometryStatus;
use tessera_backend::operation::OperationResult;
use tessera_backend::registry::{BackendEvent, BackendFactory, BackendTick, ObservationStage};
use tessera_backend_gnome::GnomeWaylandAdapter;
use tessera_backend_gnome::connector::{ConnectorState, GnomeConnector, Redialer};
use tessera_backend_gnome::protocol::REASON_FOREIGN_PEER;
use tessera_backend_gnome::transport::DefaultPeerVerifier;
use tessera_core::geometry::Rect;

use tessera_backend_gnome::doubles::gnome_live;
#[path = "support/test_env.rs"]
mod test_env;
#[path = "support/tick.rs"]
mod tick;

use gnome_live::{Client, dial, extension_state, shell_answers, socket, uid, wait_for};
use tessera_backend_gnome::doubles::shell_process::{shell_pids, start_replacement_shell};
use tick::tick_until;

const POLL: Duration = Duration::from_millis(100);

fn suspended(tick: &BackendTick) -> bool {
    tick.failures
        .iter()
        .any(|failure| failure.stage == ObservationStage::Integration)
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_restarted_shell_is_redialed_by_the_driver_that_suspended() {
    if !test_env::require_profile("wayland_driver_restart", &["gnome-wayland"]) {
        return;
    }
    if !test_env::throwaway_shell("wayland_driver_restart") {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let adapter = GnomeWaylandAdapter::new().with_redial(Redialer::new(
        GnomeConnector::new(socket(), uid()),
        DefaultPeerVerifier,
    ));
    let former = {
        let client = adapter.client();
        let mut client = client.lock().unwrap();
        match dial(&socket(), &mut client) {
            ConnectorState::Connected { epoch, .. } => epoch,
            state => {
                if client.last_refused_hello() == Some(REASON_FOREIGN_PEER) {
                    let executable = std::env::current_exe().expect("test executable path");
                    test_env::skip(
                        "wayland_driver_restart",
                        &format!(
                            "test process is not an allowlisted peer ({})",
                            executable.display()
                        ),
                    );
                    return;
                }
                panic!("could not connect to the shipped extension: {state:?}");
            }
        }
    };
    let probe = adapter.probe();
    assert!(probe.is_available(), "{probe:?}");
    let driver = adapter.open(&probe).unwrap();

    let before = Client::spawn(&[], dir.path(), "tessera-driver-before");
    let seen = tick_until(
        &*driver,
        "the window of the first Shell",
        gnome_live::DEADLINE,
        POLL,
        |tick| {
            tick.snapshot
                .as_ref()
                .is_some_and(|snapshot| !snapshot.windows.is_empty())
        },
    );
    assert!(seen.iter().all(|tick| tick.failures.is_empty()));
    let old_window = seen.last().unwrap().snapshot.as_ref().unwrap().windows[0].window;

    // The restart as a crash: SIGKILL, so nothing is cleaned up and the socket file stays behind.
    drop(before);
    let victims = shell_pids();
    assert!(!victims.is_empty(), "no gnome-shell to restart");
    for pid in &victims {
        kill_process(
            Pid::from_raw(i32::try_from(*pid).unwrap()).unwrap(),
            Signal::KILL,
        )
        .expect("kill gnome-shell");
    }
    wait_for("the former gnome-shell to exit", || {
        shell_pids().is_empty().then_some(())
    });

    // Suspended: told once the session is gone, a diagnostic every tick, no window, no success.
    let down = tick_until(
        &*driver,
        "the driver to suspend",
        gnome_live::DEADLINE,
        POLL,
        suspended,
    );
    assert!(down.iter().all(|tick| tick.snapshot.is_none()));
    assert!(
        down.iter()
            .flat_map(|tick| &tick.events)
            .any(|event| matches!(
                event,
                BackendEvent::SessionInvalidated {
                    reason: SessionInvalidation::IntegrationLost,
                    ..
                }
            )),
        "the app is never told the session is gone"
    );
    for _ in 0..3 {
        let tick = driver.tick().unwrap();
        assert!(suspended(&tick) && tick.snapshot.is_none(), "{tick:?}");
        tick::wait_for_work(&*driver, POLL);
    }
    assert!(
        driver.geometry_request().is_none(),
        "a driver without its Shell must offer no operation"
    );
    assert!(!adapter.probe().is_available());

    // A new Shell: the very same driver finds it and reads its state again.
    start_replacement_shell();
    wait_for("the new Shell on the bus", || shell_answers().then_some(()));
    wait_for("the extension active in the new Shell", || {
        (extension_state() == Some(1.0)).then_some(())
    });
    let resumed = tick_until(
        &*driver,
        "the driver to resume",
        gnome_live::DEADLINE,
        POLL,
        |tick| tick.snapshot.is_some(),
    );
    let first = resumed.last().unwrap();
    assert!(
        first
            .snapshot
            .as_ref()
            .unwrap()
            .windows
            .iter()
            .all(|info| info.window != old_window),
        "a window of the old session survived the restart: {first:?}"
    );
    let epoch = adapter.client().lock().unwrap().epoch();
    assert!(
        epoch > former,
        "reconnect must open a new epoch ({epoch} <= {former})"
    );
    assert!(adapter.probe().is_available());
    tick_until(
        &*driver,
        "the release of the session",
        gnome_live::DEADLINE,
        POLL,
        |tick| {
            tick.events
                .iter()
                .any(|event| matches!(event, BackendEvent::SnapshotReady { .. }))
        },
    );

    // And it works end to end: a window of the new session is observed.
    let _after = Client::spawn(&[], dir.path(), "tessera-driver-after");
    let live = tick_until(
        &*driver,
        "a window in the restarted Shell",
        gnome_live::DEADLINE,
        POLL,
        |tick| {
            tick.snapshot
                .as_ref()
                .is_some_and(|snapshot| !snapshot.windows.is_empty())
        },
    );
    assert!(live.last().unwrap().failures.is_empty());

    // 3b: a window of the new session is moved through the very same driver, and the Shell says
    // so (an observed `Applied`, never a delivered request).
    let window = live.last().unwrap().snapshot.as_ref().unwrap().windows[0].window;
    let geometry = driver
        .geometry_request()
        .expect("the driver still moves windows after the redial");
    let requested = Rect::new(200, 150, 600, 450).unwrap();
    let outcome = geometry
        .request(window, requested)
        .expect("send the move after redial");
    let OperationResult::PendingConfirmation { deadline, .. } = outcome else {
        panic!("the resize should await a frame read after redial: {outcome:?}");
    };
    let settled = loop {
        assert!(
            Instant::now() <= deadline,
            "the new Shell never settled {requested:?}"
        );
        let observed = driver.tick().expect("the redialed driver can tick");
        assert!(observed.failures.is_empty(), "{observed:?}");
        if let Some(outcome) = observed.events.iter().find_map(|event| match event {
            BackendEvent::GeometryReconciled(outcome) if outcome.window == window => Some(*outcome),
            _ => None,
        }) {
            assert!(
                Instant::now() <= deadline,
                "the new Shell settled too late: {outcome:?}"
            );
            break outcome;
        }
        tick::wait_for_work(
            &*driver,
            POLL.min(deadline.saturating_duration_since(Instant::now())),
        );
    };
    assert_eq!(
        (settled.status, settled.requested, settled.effective),
        (GeometryStatus::Applied, requested, requested)
    );
    let shell = adapter
        .client()
        .lock()
        .unwrap()
        .fetch_snapshot()
        .expect("reread the restarted Shell");
    assert_eq!(
        shell
            .window(window)
            .expect("window still in the new Shell")
            .frame,
        requested
    );

    // The workspaces are read from the new Shell too (dynamic workspaces: one holding
    // the window and an empty one), by the same driver, and the active one is among them.
    let workspaces = driver
        .workspace_enumeration()
        .expect("the driver still offers workspaces after the redial");
    let listed = wait_for("the workspaces of the restarted Shell", || {
        let listed = workspaces.workspaces().ok()?;
        (listed.len() >= 2).then_some(listed)
    });
    let active = workspaces.active().unwrap();
    assert!(
        listed.contains(&active),
        "the active workspace {active:?} is not among {listed:?}"
    );
}
