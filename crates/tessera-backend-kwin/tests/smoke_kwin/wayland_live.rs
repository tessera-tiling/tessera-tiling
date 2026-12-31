// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Geometry, event and idle-session contracts against the shipped `main.js` loaded
//! into a real headless `kwin_wayland --virtual`: `the kwin-wayland live session <compiled
//! wayland_live test binary>` (the restart contract has its own binary, `wayland_restart`). The
//! daemon side is the real client; the script is the one KWin loaded from the private data
//! home. Outside that profile the test reports UNRUN and does nothing.

use std::fs;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};
use tessera_backend_bridge::{
    submit_and_observe_geometry, submit_decoration, submit_focus, submit_maximize,
};
use tessera_backend_kwin::fake_script::transport;

use tessera_backend::facets::{
    FocusOutcome, GeometryOutcome, GeometryStatus, WindowInfo, WindowMetadata,
};
use tessera_backend::operation::{DiagnosticCode, OperationId, OperationResult};
use tessera_backend_kwin::protocol::{
    HelloRequest, INTERFACE, KWinInspectReply, KWinReply, KWinWindowDto, SCRIPT_PLUGIN_ID,
};
use tessera_backend_kwin::service::PEER_UNVERIFIED;
use tessera_backend_kwin::{
    BUS_NAME, CommandKind, HelloRefusal, KWinIpcClient, OBJECT_PATH, PROTOCOL_VERSION, Timeouts,
    UnverifiableOrigin,
};
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::model::{OutputId, WorkspaceId};
use tessera_core::observed::{ParentRelation, Window};
use tessera_core::rules::PlacementVerdict;

use crate::test_env;

use crate::kwin_live;

use kwin_live::{
    Client, Kind, MIN_HEIGHT, MIN_WIDTH, Start, await_hello, serving, serving_with_origin, wait_for,
};
use tessera_backend_test_support::pointer::Pointer;

fn applied<T: std::fmt::Debug>(result: OperationResult<T>) -> T {
    match result {
        OperationResult::Applied { observed, .. } => observed,
        other => panic!("expected an observed Applied, got {other:?}"),
    }
}

/// Quick-tiles the active window to the left half, the way the user's shortcut does.
fn quick_tile_left() {
    let status = Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.kde.kglobalaccel",
            "--object-path",
            "/component/kwin",
            "--method",
            "org.kde.kglobalaccel.Component.invokeShortcut",
            "Window Quick Tile Left",
        ])
        .stdout(Stdio::null())
        .status()
        .expect("gdbus is part of the kwin-session image");
    assert!(status.success(), "quick tile shortcut failed");
}

/// Polls for half a second and asserts the window keeps `expected`: the absence of a late change
/// (a client re-asserting its minimum after the compositor already reported the request).
fn stays(client: &KWinIpcClient, window: WindowId, expected: Rect, what: &str) {
    let end = Instant::now() + Duration::from_millis(500);
    while Instant::now() < end {
        let frame = client
            .fetch_snapshot()
            .unwrap()
            .window(window)
            .unwrap()
            .frame;
        assert_eq!(
            frame, expected,
            "{what}: the frame changed after the answer"
        );
        thread::sleep(Duration::from_millis(100));
    }
}

/// The frame once three reads 100 ms apart agree, so a start state has landed.
fn settled_frame(client: &KWinIpcClient, window: WindowId) -> Rect {
    let mut last = None;
    let mut same = 0;
    wait_for("the window frame to settle", || {
        let frame = client.fetch_snapshot().ok()?.window(window)?.frame;
        same = if last == Some(frame) { same + 1 } else { 0 };
        last = Some(frame);
        thread::sleep(Duration::from_millis(100));
        (same >= 3).then_some(frame)
    })
}

/// Spawns one client and returns it with its window: the id the inventory did not have, in
/// its start state. Dropping the client closes the window.
fn open_window(
    client: &std::sync::Arc<KWinIpcClient>,
    dir: &std::path::Path,
    kind: Kind,
    start: Start,
) -> (Client, WindowId) {
    let title = format!("tessera-{kind:?}-{start:?}");
    let mut spawned = Client::spawn_kind_unclamped(dir, kind, start, &title);
    // The session keeps windows of earlier clients, so take the one this process owns.
    let pid = spawned.0.id();
    let window = wait_for("the new window in the inventory", || {
        if let Err(reason) = spawned.check_alive() {
            panic!("{reason}");
        }
        let snapshot = client.fetch_snapshot().ok()?;
        snapshot
            .windows
            .iter()
            .map(|w| w.window)
            .find(|id| client.window_pid(*id) == Some(pid))
    });
    match start {
        Start::Fullscreen => {
            wait_for("the window to be full screen", || {
                client
                    .fetch_snapshot()
                    .ok()?
                    .window(window)?
                    .state
                    .fullscreen
                    .is_known_true()
                    .then_some(())
            });
        }
        Start::QuickTiled => {
            wait_for("the window to be active", || {
                (client.fetch_snapshot().ok()?.active_window == Some(window)).then_some(())
            });
            quick_tile_left();
            wait_for("the window to be tiled to the left half", || {
                let snapshot = client.fetch_snapshot().ok()?;
                let info = snapshot.window(window)?;
                // The left half of the output's work area, or MIN_WIDTH when half is narrower
                // than the client's minimum size (e.g. a 640-wide VM output with MIN_WIDTH = 400).
                let work_area = client.output_geometry_record(info.output?)?.work_area?;
                let half_w = work_area.width() / 2;
                let matches = info.frame.x() == work_area.x()
                    && info.frame.y() == work_area.y()
                    && info.frame.height() == work_area.height()
                    && (info.frame.width() == half_w
                        || (half_w < MIN_WIDTH && info.frame.width() == MIN_WIDTH));
                matches.then_some(())
            });
        }
        Start::Maximized => {
            wait_for("the window to be maximized", || {
                let snapshot = client.fetch_snapshot().ok()?;
                let info = snapshot.window(window)?;
                // The contract: a maximized window fills its output's work area, whose size
                // depends on the output the session runs on, not on a fixed resolution.
                let work_area = client.output_geometry_record(info.output?)?.work_area?;
                (info.state.maximized.is_known_true() && info.frame == work_area).then_some(())
            });
        }
        Start::Normal | Start::Fixed => {}
    }
    settled_frame(client, window);
    (spawned, window)
}

struct Probe<'a> {
    client: &'a std::sync::Arc<KWinIpcClient>,
    epoch: u64,
    window: WindowId,
    next: &'a mut u64,
}

impl Probe<'_> {
    fn submit(&mut self, target: Rect) -> OperationResult<GeometryOutcome> {
        *self.next += 1;
        submit_and_observe_geometry(
            &mut transport(self.client),
            self.epoch,
            OperationId(*self.next),
            self.window,
            target,
        )
        .unwrap()
    }

    fn frame(&self) -> Rect {
        self.client
            .fetch_snapshot()
            .unwrap()
            .window(self.window)
            .unwrap()
            .frame
    }

    fn maximized(&self) -> bool {
        *self
            .client
            .fetch_snapshot()
            .unwrap()
            .window(self.window)
            .unwrap()
            .state
            .maximized
            .known()
            .expect("KWin reports the maximize state")
    }

    fn remaximize(&mut self) {
        *self.next += 1;
        applied(
            submit_maximize(
                &mut transport(self.client),
                self.epoch,
                OperationId(*self.next),
                self.window,
                true,
            )
            .unwrap(),
        );
        wait_for("the window is maximized again", || {
            self.maximized().then_some(())
        });
    }

    /// The request is Applied exactly and the frame stays there.
    fn exact(&mut self, what: &str, target: Rect) {
        let outcome = applied(self.submit(target));
        assert_eq!(
            outcome.status,
            GeometryStatus::Applied,
            "{what}: {outcome:?}"
        );
        assert_eq!(outcome.effective, target, "{what}");
        assert_eq!(self.frame(), target, "{what}: the reread frame");
        stays(self.client, self.window, target, what);
    }

    /// The compositor refuses with `code` and the frame is untouched.
    fn denied(&mut self, what: &str, target: Rect, code: DiagnosticCode) {
        let before = self.frame();
        let result = self.submit(target);
        assert_eq!(result, OperationResult::Denied { reason: code }, "{what}");
        assert_eq!(
            self.frame(),
            before,
            "{what}: a refused request moved the window"
        );
    }

    /// Moving a fixed-size window either succeeds when the compositor marks it movable (XWayland,
    /// GTK) or is refused with `WindowFixed` when KWin marks it non-movable (QtWayland).
    fn exact_or_window_fixed(&mut self, what: &str, target: Rect) {
        let before = self.frame();
        match self.submit(target) {
            OperationResult::Applied { observed, .. } => {
                assert_eq!(
                    observed.status,
                    GeometryStatus::Applied,
                    "{what}: {observed:?}"
                );
                assert_eq!(observed.effective, target, "{what}");
                assert_eq!(self.frame(), target, "{what}: the reread frame");
                stays(self.client, self.window, target, what);
            }
            OperationResult::Denied {
                reason: DiagnosticCode::WindowFixed,
            } => {
                assert_eq!(
                    self.frame(),
                    before,
                    "{what}: a refused request moved the window"
                );
            }
            other => panic!("{what}: expected Applied or Denied(WindowFixed), got {other:?}"),
        }
    }

    /// The request is below the client's minimum: Clamped from the settled frame, not Applied.
    fn clamped(&mut self, what: &str, target: Rect) {
        let result = self.submit(target);
        let outcome = result
            .observed()
            .copied()
            .unwrap_or_else(|| panic!("{what}: no observed frame: {result:?}"));
        assert_eq!(
            outcome.status,
            GeometryStatus::Clamped,
            "{what}: {outcome:?}"
        );
        assert!(!result.is_applied(), "{what}: {result:?}");
        assert!(
            outcome.effective.width() >= MIN_WIDTH && outcome.effective.height() >= MIN_HEIGHT,
            "{what}: {outcome:?}"
        );
        assert_eq!(self.frame(), outcome.effective, "{what}: the reread frame");
        stays(self.client, self.window, outcome.effective, what);
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn tiling_a_maximized_window_to_its_work_area_keeps_the_exact_frame() {
    if !test_env::require_profile("wayland_live", &["kwin-wayland"]) {
        return;
    }
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let _isolated = isolated();
    let dir = tempfile::tempdir().unwrap();
    let (client, _service) = serving(Timeouts::default());
    let mut keep_alive = Vec::new();
    await_hello(&client, dir.path(), &mut keep_alive);
    let (_window, window) = open_window(&client, dir.path(), Kind::QtWayland, Start::Maximized);
    let target = settled_frame(&client, window);
    let mut next = OperationId::FIRST.0;
    let mut probe = Probe {
        client: &client,
        epoch: client.epoch(),
        window,
        next: &mut next,
    };
    probe.exact("one maximized window tiled to its work area", target);
    let snapshot = client.fetch_snapshot().unwrap();
    let info = snapshot.window(window).unwrap();
    assert_eq!(info.state.maximized.known(), Some(&false));
    assert_eq!(info.frame, target);
}

/// Move and resize work for every client kind in every start state KWin allows, and are
/// refused with their own code where KWin forbids them.
fn move_resize_matrix(client: &std::sync::Arc<KWinIpcClient>, epoch: u64, dir: &std::path::Path) {
    let mut failures = Vec::new();
    let mut next = 1000;
    for kind in [
        Kind::QtWayland,
        Kind::QtXwayland,
        Kind::GtkWayland,
        Kind::GtkXwayland,
    ] {
        for start in [
            Start::Normal,
            Start::Maximized,
            Start::QuickTiled,
            Start::Fullscreen,
            Start::Fixed,
        ] {
            let case = format!("{kind:?} {start:?}");
            let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let (spawned, window) = open_window(client, dir, kind, start);
                let f = settled_frame(client, window);
                // A long matrix may outlast one session: a command that outlasts the call
                // timeout drops the session and the script re-Hellos on a new epoch instead
                // of replaying into the new one. Submit each case on the live epoch; epoch
                // stability is asserted before the matrix, not inside it.
                let live = client.epoch();
                if live != epoch {
                    eprintln!(
                        "move_resize_matrix: session renewed mid-matrix (was {epoch}, now {live}); continuing {case} on the live epoch"
                    );
                }
                let mut probe = Probe {
                    client,
                    epoch: live,
                    window,
                    next: &mut next,
                };
                // A client cannot hold a frame below its minimum, so a move keeps the settled
                // size floored at that minimum.
                let moved = Rect::new(
                    f.x() + 40,
                    f.y() + 30,
                    f.width().max(MIN_WIDTH),
                    f.height().max(MIN_HEIGHT),
                )
                .unwrap();
                let grown = Rect::new(f.x(), f.y(), f.width() + 100, f.height() + 80).unwrap();
                let shrunk = Rect::new(f.x(), f.y(), 600, 450).unwrap();
                let tiny = Rect::new(f.x(), f.y(), MIN_WIDTH / 2, MIN_HEIGHT / 2).unwrap();
                match start {
                    Start::Fullscreen => {
                        for (what, target) in [("move", moved), ("grow", grown), ("shrink", shrunk)]
                        {
                            probe.denied(what, target, DiagnosticCode::WindowFullscreen);
                        }
                    }
                    Start::Fixed => {
                        probe.exact_or_window_fixed("move", moved);
                        probe.denied("grow", grown, DiagnosticCode::WindowFixed);
                    }
                    Start::Maximized => {
                        // A tiled frame fits inside the maximized work area. Growing the
                        // full area itself would test an independent compositor size limit.
                        let half = Rect::new(f.x(), f.y(), f.width() / 2, f.height() / 2).unwrap();
                        let wider =
                            Rect::new(f.x(), f.y(), f.width() - f.width() / 4, half.height())
                                .unwrap();
                        let moved = Rect::new(
                            f.x() + f.width() as i32 / 8,
                            f.y() + f.height() as i32 / 8,
                            wider.width(),
                            wider.height(),
                        )
                        .unwrap();
                        for (what, target) in [
                            ("half tile", half),
                            ("wider tile", wider),
                            ("move tile", moved),
                        ] {
                            probe.exact(what, target);
                            assert!(
                                !probe.maximized(),
                                "{case}: {what} is still marked maximized"
                            );
                        }
                        probe.clamped("below the minimum", tiny);
                        probe.remaximize();
                        println!("{case}: exact in-work-area frames, restored, maximized again");
                    }
                    _ => {
                        probe.exact("move", moved);
                        probe.exact("grow", grown);
                        probe.exact("shrink", shrunk);
                        probe.clamped("below the minimum", tiny);
                    }
                }
                (spawned, window)
            }));
            match run {
                Ok((spawned, window)) => {
                    drop(spawned);
                    wait_for("the window to close", || {
                        client
                            .fetch_snapshot()
                            .ok()?
                            .window(window)
                            .is_none()
                            .then_some(())
                    });
                }
                Err(panic) => {
                    let message = panic
                        .downcast_ref::<String>()
                        .cloned()
                        .or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                        .unwrap_or_default();
                    failures.push(format!("{case}: {message}"));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "move/resize matrix:\n{}",
        failures.join("\n")
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn shipped_script_settles_geometry_and_observes_focus_with_epoch_and_seq() {
    if !test_env::require_profile("wayland_live", &["kwin-wayland"]) {
        return;
    }
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let _isolated = isolated();
    let dir = tempfile::tempdir().unwrap();
    // The daemon installs the same executable gate (`OwnerProcessOrigin`); here the live run also
    // proves `/proc/<pid>/exe` of the real compositor passes it.
    let origin = tessera_backend_kwin::OwnerProcessOrigin::for_session_bus()
        .expect("own uid readable from /proc/self");
    let client = KWinIpcClient::with_origin(Timeouts::default(), Arc::new(origin));
    client.capture_wire_sequence();
    let (client, _service) = kwin_live::serve_client(client);
    let mut clients = vec![Client::spawn_kind(
        dir.path(),
        Kind::QtWayland,
        Start::Normal,
        "tessera-acc-a",
    )];
    await_hello(&client, dir.path(), &mut clients);

    // Handshake: a real epoch and the operations the script announced.
    let epoch = client.epoch();
    assert_ne!(epoch, 0, "Hello assigns the session epoch");
    let announced = client.announced_operations();
    assert!(!announced.is_empty(), "the script announced nothing");

    // Two windows, so focus has somewhere to go.
    if clients.len() < 2 {
        clients.push(Client::spawn_kind(
            dir.path(),
            Kind::QtWayland,
            Start::Normal,
            "tessera-acc-second",
        ));
    }
    // The session also keeps windows of earlier clients, so pick this test's own by process.
    let pids = [clients[0].0.id(), clients[1].0.id()];
    let (first, second) = wait_for("both clients' windows in the snapshot", || {
        let snapshot = client.fetch_snapshot().ok()?;
        let window_of = |pid: u32| {
            snapshot
                .windows
                .iter()
                .find(|w| client.window_pid(w.window) == Some(pid))
                .cloned()
        };
        Some((window_of(pids[0])?, window_of(pids[1])?))
    });
    let mut next = OperationId::FIRST.0;
    let mut id = || {
        let id = OperationId(next);
        next += 1;
        id
    };

    // Grow first to a size the client holds: a width below its minimum (MIN_WIDTH) is refused.
    let start = settled_frame(&client, first.window);
    let grown = Rect::new(start.x(), start.y(), 700, 600).unwrap();
    let grew = applied(
        submit_and_observe_geometry(&mut transport(&client), epoch, id(), first.window, grown)
            .unwrap(),
    );
    assert_eq!(grew.effective, grown, "{grew:?}");

    // A move keeps the size and settles exactly.
    let moved = Rect::new(
        grown.x() + 40,
        grown.y() + 30,
        grown.width(),
        grown.height(),
    )
    .unwrap();
    let outcome: GeometryOutcome = applied(
        submit_and_observe_geometry(&mut transport(&client), epoch, id(), first.window, moved)
            .unwrap(),
    );
    assert_eq!(outcome.status, GeometryStatus::Applied, "{outcome:?}");
    assert_eq!(outcome.effective, moved);
    let reread = client.fetch_snapshot().unwrap();
    assert_eq!(
        reread.window(first.window).unwrap().frame,
        moved,
        "the reread frame is the observed one"
    );

    // A size the client refuses is reported Clamped from the settled frame, never Applied.
    let too_small = Rect::new(moved.x(), moved.y(), MIN_WIDTH / 2, MIN_HEIGHT / 2).unwrap();
    let result = submit_and_observe_geometry(
        &mut transport(&client),
        epoch,
        id(),
        first.window,
        too_small,
    )
    .unwrap();
    let outcome = result
        .observed()
        .copied()
        .unwrap_or_else(|| panic!("no observed frame: {result:?}"));
    assert_eq!(outcome.status, GeometryStatus::Clamped, "{outcome:?}");
    assert!(
        !result.is_applied(),
        "a clamped resize is not Applied: {result:?}"
    );
    assert_ne!(outcome.effective, too_small);
    assert!(
        outcome.effective.width() >= MIN_WIDTH && outcome.effective.height() >= MIN_HEIGHT,
        "{outcome:?}"
    );
    let reread = client.fetch_snapshot().unwrap();
    assert_eq!(
        reread.window(first.window).unwrap().frame,
        outcome.effective
    );

    // Focus is Executed only after the script reads the window back as active.
    let target: WindowId = if reread.active_window == Some(first.window) {
        second.window
    } else {
        first.window
    };
    let focus = applied(submit_focus(&mut transport(&client), epoch, id(), target).unwrap());
    assert_eq!(focus, FocusOutcome::Executed { window: target });
    assert_eq!(client.fetch_snapshot().unwrap().active_window, Some(target));

    // The gate may omit obsolete frame and command-only events from its application drain.
    assert_eq!(client.epoch(), epoch);
    let wire = client.take_wire_sequence().expect("wire capture started");
    assert!(!wire.is_empty(), "moving and focusing pushed no event");
    for (index, &(event_epoch, seq)) in wire.iter().enumerate() {
        assert_eq!((event_epoch, seq), (epoch, index as u64 + 1), "{wire:?}");
    }

    // Every client kind and start state.
    move_resize_matrix(&client, epoch, dir.path());
}

/// Every test shares the one compositor and the bus names, so they take turns.
static TURN: Mutex<()> = Mutex::new(());

/// Idle `Poll`s longer than Qt's `callDBus` timeout (~25 s) keep the session: the daemon answers
/// `Idle` after `Timeouts::poll` (20 s), so the script re-polls before Qt gives up, with no new
/// `Hello` and no new epoch.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_idle_session_outlives_the_qt_dbus_timeout() {
    if !test_env::require_profile("wayland_live", &["kwin-wayland"]) {
        return;
    }
    const QT_CALL_TIMEOUT: Duration = Duration::from_secs(25);
    let timeouts = Timeouts::default();
    assert!(
        timeouts.poll < QT_CALL_TIMEOUT,
        "the daemon must answer a Poll before Qt's call timeout"
    );
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let _isolated = isolated();
    let dir = tempfile::tempdir().unwrap();
    let (client, _service) = serving(timeouts);
    let mut clients = vec![Client::spawn_kind(
        dir.path(),
        Kind::QtWayland,
        Start::Normal,
        "tessera-idle-a",
    )];
    await_hello(&client, dir.path(), &mut clients);
    let epoch = client.epoch();
    assert_ne!(epoch, 0);

    // Nothing changes on the desktop: the script sits in one parked Poll after another. Every
    // second the session must still be the same one.
    let idle_until = Instant::now() + QT_CALL_TIMEOUT + Duration::from_secs(10);
    while Instant::now() < idle_until {
        assert!(client.is_connected(), "the idle session dropped");
        assert_eq!(client.epoch(), epoch, "the idle session was reopened");
        thread::sleep(Duration::from_secs(1));
    }
    assert_eq!(client.last_refused_hello(), None);
    // The script still answers requests on the same epoch.
    client
        .fetch_snapshot()
        .expect("a snapshot after the idle period");
    assert_eq!(client.epoch(), epoch);
}

/// A `Hello` from `connection`, as one blocking call: what the script's `callDBus` does.
fn hello_from(connection: &zbus::Connection) -> KWinReply {
    let request = HelloRequest {
        protocol_version: PROTOCOL_VERSION,
        script_plugin_id: SCRIPT_PLUGIN_ID.to_owned(),
        supported_operations: CommandKind::ALL
            .into_iter()
            .map(|kind| kind.wire_name().to_owned())
            .collect(),
    };
    let frame = serde_json::to_string(&request).expect("a Hello serializes");
    let reply = futures_lite::future::block_on(connection.call_method(
        Some(BUS_NAME),
        OBJECT_PATH,
        Some(INTERFACE),
        "Hello",
        &frame,
    ))
    .expect("the Hello call is answered");
    let body: String = reply.body().deserialize().expect("a reply is one string");
    serde_json::from_str(&body).expect("a reply is a KWinReply")
}

/// Against the real compositor, the real `org.kde.KWin` is
/// admitted by the production gate (`OwnerProcessOrigin`), while another process of the same
/// user, which owns no compositor name, is refused with the typed reason and leaves the live
/// session and the displayed status (`last_refused_hello`) untouched.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_stranger_hello_is_refused_while_the_real_compositor_session_stands() {
    if !test_env::require_profile("wayland_live", &["kwin-wayland"]) {
        return;
    }
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let _isolated = isolated();
    let dir = tempfile::tempdir().unwrap();
    let (client, _service) = serving(Timeouts::default());
    let mut clients = vec![Client::spawn_kind(
        dir.path(),
        Kind::QtWayland,
        Start::Normal,
        "tessera-stranger-a",
    )];
    await_hello(&client, dir.path(), &mut clients);
    let epoch = client.epoch();
    assert_ne!(epoch, 0, "the real compositor was admitted");
    assert_eq!(client.last_refused_hello(), None);

    let stranger = futures_lite::future::block_on(
        zbus::connection::Builder::session()
            .method_timeout(Duration::from_secs(10))
            .build(),
    )
    .expect("the stranger reaches the session bus");
    match hello_from(&stranger) {
        KWinReply::Refused { reason } => assert!(
            reason.starts_with(PEER_UNVERIFIED),
            "expected the unverified-peer refusal, got {reason}"
        ),
        other => panic!("the stranger's Hello must be refused, got {other:?}"),
    }
    assert_eq!(client.last_refused_hello(), None, "status left untouched");
    assert!(client.is_connected(), "the session stands");
    assert_eq!(client.epoch(), epoch, "no new epoch");
    client
        .fetch_snapshot()
        .expect("the compositor session still answers");
}

/// When the owner of `org.kde.KWin` fails the verification, the
/// refusal is recorded as unverified and no session opens.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_real_compositor_failing_verification_is_recorded_as_unverified() {
    if !test_env::require_profile("wayland_live", &["kwin-wayland"]) {
        return;
    }
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let _isolated = isolated();
    let dir = tempfile::tempdir().unwrap();
    let (client, _service) = serving_with_origin(Timeouts::default(), Arc::new(UnverifiableOrigin));
    let mut clients = vec![Client::spawn_kind(
        dir.path(),
        Kind::QtWayland,
        Start::Normal,
        "tessera-unverified-a",
    )];
    let refusal = wait_for("the owner's Hello refused as unverified", || {
        if let Some(refusal) = client.last_refused_hello() {
            return Some(refusal);
        }
        clients.push(Client::spawn_kind(
            dir.path(),
            Kind::QtWayland,
            Start::Normal,
            &format!("tessera-unverified-{}", clients.len()),
        ));
        thread::sleep(Duration::from_secs(2));
        client.last_refused_hello()
    });
    assert!(
        matches!(refusal, HelloRefusal::Unverified(_)),
        "{refusal:?}"
    );
    assert!(
        !client.is_connected(),
        "no session opens for an unverified owner"
    );
}

/// `gdbus` call on the private session bus; the stdout of a successful call.
fn gdbus(path: &str, method: &str, args: &[&str]) -> String {
    let output = Command::new("gdbus")
        .args(["call", "--session", "--dest", "org.kde.KWin"])
        .args(["--object-path", path, "--method", method])
        .args(args)
        .output()
        .expect("gdbus is part of the kwin-session image");
    assert!(
        output.status.success(),
        "{method}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Every file under `dir` with its bytes, in a stable order: what "no residual" compares.
fn tree(dir: &std::path::Path) -> Vec<(std::path::PathBuf, Vec<u8>)> {
    let mut files = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(next) = stack.pop() {
        for entry in fs::read_dir(&next).expect("the directory is readable") {
            let path = entry.expect("a directory entry").path();
            if path.is_dir() {
                stack.push(path);
            } else {
                let bytes = fs::read(&path).expect("the file is readable");
                files.push((path, bytes));
            }
        }
    }
    files.sort();
    files
}

/// 13.P7: removing the integration (the script unloaded through KWin's own scripting interface,
/// as the user's removal does) suspends control, writes nothing to the compositor configuration
/// or the installed script, and loading it again reconnects under a new epoch.
/// The script as KWin reports it: true once loaded and running.
fn script_loaded() -> bool {
    gdbus(
        "/Scripting",
        "org.kde.kwin.Scripting.isScriptLoaded",
        &["tessera-kwin-wayland"],
    )
    .contains("true")
}

/// One load attempt. Not `Script<id>.run`: KWin numbers a new script by its script count,
/// so after an unload the id can name another loaded script's D-Bus object. `start` runs
/// every loaded script not yet running.
fn load_script_once(installed: &std::path::Path) {
    gdbus(
        "/Scripting",
        "org.kde.kwin.Scripting.loadScript",
        &[
            installed
                .join("contents/code/main.js")
                .to_str()
                .expect("utf-8 path"),
            "tessera-kwin-wayland",
        ],
    );
    gdbus("/Scripting", "org.kde.kwin.Scripting.start", &[]);
}

/// Re-issues one KWin scripting call about every 2s until `ready` holds or
/// `kwin_live::DEADLINE` expires. A single `loadScript`/`unloadScript` can be lost on a
/// busy compositor, so one call plus a passive wait burns the deadline; converging
/// retries the command instead. A timeout names the last observed state.
fn converge_script(what: &str, ready: impl Fn(bool) -> bool, issue: impl Fn()) {
    let end = Instant::now() + kwin_live::DEADLINE;
    let mut last_loaded: bool;
    let mut last_call = Instant::now() - Duration::from_secs(10);
    let mut calls = 0;
    loop {
        last_loaded = script_loaded();
        if ready(last_loaded) {
            return;
        }
        if last_call.elapsed() >= Duration::from_secs(2) {
            issue();
            calls += 1;
            last_call = Instant::now();
        }
        assert!(
            Instant::now() < end,
            "timed out waiting for {what} after {calls} scripting calls (last loaded: {last_loaded:?})"
        );
        thread::sleep(Duration::from_millis(200));
    }
}

/// Loads and runs the installed script in the session unless it is loaded already.
fn ensure_script_loaded(installed: &std::path::Path) {
    converge_script(
        "the script to read as loaded",
        |loaded| loaded,
        || load_script_once(installed),
    );
}

/// Unloads the script, converging past a lost `unloadScript` on a busy compositor.
fn ensure_script_unloaded() {
    converge_script(
        "the script to read as unloaded",
        |loaded| !loaded,
        || {
            gdbus(
                "/Scripting",
                "org.kde.kwin.Scripting.unloadScript",
                &["tessera-kwin-wayland"],
            );
        },
    );
}

/// Reloads the script when a test that reconfigured the outputs ends: its session starts fresh
/// for the next test instead of waiting out the script's reconnect backoff.
struct ScriptReload(std::path::PathBuf);

/// Every live test ends with a freshly loaded script, so no test inherits another's session.
fn isolated() -> ScriptReload {
    ScriptReload(
        std::path::PathBuf::from(std::env::var("XDG_DATA_HOME").expect("profile"))
            .join("kwin/scripts/tessera-kwin-wayland"),
    )
}

impl Drop for ScriptReload {
    fn drop(&mut self) {
        ensure_script_unloaded();
        // The output restore of the test that just ended is still settling in the compositor.
        thread::sleep(Duration::from_secs(3));
        ensure_script_loaded(&self.0);
    }
}

/// Puts the script back however the test that removed it ends, so later tests find it loaded.
struct ScriptGuard(std::path::PathBuf);

impl Drop for ScriptGuard {
    fn drop(&mut self) {
        ensure_script_loaded(&self.0);
    }
}

fn removing_the_script_suspends_control_leaves_no_residual_and_a_reload_reconnects_for(kind: Kind) {
    if !test_env::require_profile("wayland_live", &["kwin-wayland"]) {
        return;
    }
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let _isolated = isolated();
    let dir = tempfile::tempdir().unwrap();
    let config = std::path::PathBuf::from(std::env::var("XDG_CONFIG_HOME").expect("profile"));
    let data = std::path::PathBuf::from(std::env::var("XDG_DATA_HOME").expect("profile"));
    let installed = data.join("kwin/scripts/tessera-kwin-wayland");
    let _restore = ScriptGuard(installed.clone());
    // A short liveness window keeps the wait for the removed script's silence small.
    let timeouts = Timeouts {
        liveness: Duration::from_secs(4),
        ..Timeouts::default()
    };
    let (client, _service) = serving(timeouts);
    let mut clients = vec![Client::spawn_kind(
        dir.path(),
        kind,
        Start::Normal,
        "tessera-remove-a",
    )];
    await_hello(&client, dir.path(), &mut clients);
    let former = client.epoch();
    assert_ne!(former, 0);
    client
        .fetch_snapshot()
        .expect("control works while the script is loaded");
    let (config_before, installed_before) = (tree(&config), tree(&installed));

    ensure_script_unloaded();
    assert!(
        !script_loaded(),
        "the script reads as unloaded after converge"
    );

    // Control is suspended: the silent script's session is dropped and nothing is served.
    wait_for("the removed script's session to be dropped", || {
        (!client.is_connected()).then_some(())
    });
    assert!(
        client.fetch_snapshot().is_err(),
        "a removed integration serves no snapshot"
    );
    assert_eq!(tree(&config), config_before, "kwinrc is untouched");
    assert_eq!(
        tree(&installed),
        installed_before,
        "the installed script is untouched"
    );

    // Reconnect: the user loads it again; its `Hello` opens a session under a new epoch.
    ensure_script_loaded(&installed);
    let mut clients = Vec::new();
    wait_for("the reloaded script's Hello", || {
        if client.is_connected() && client.epoch() > former {
            return Some(());
        }
        clients.push(Client::spawn_kind(
            dir.path(),
            kind,
            Start::Normal,
            &format!("tessera-reload-{}", clients.len()),
        ));
        thread::sleep(Duration::from_secs(2));
        (client.is_connected() && client.epoch() > former).then_some(())
    });
    client
        .fetch_snapshot()
        .expect("control is back after the reload");
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn removing_the_script_suspends_control_leaves_no_residual_and_a_reload_reconnects() {
    removing_the_script_suspends_control_leaves_no_residual_and_a_reload_reconnects_for(
        Kind::QtWayland,
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn removing_the_script_suspends_control_leaves_no_residual_and_a_reload_reconnects_with_an_xwayland_client()
 {
    removing_the_script_suspends_control_leaves_no_residual_and_a_reload_reconnects_for(
        Kind::QtXwayland,
    );
}

/// Every `pointer_entered` the script has pushed since the last call, as window ids.
fn collect_entries(client: &KWinIpcClient, entered: &mut Vec<u64>) {
    use tessera_backend_bridge::WireWindowType;
    use tessera_backend_kwin::protocol::KWinEvent;
    for event in client.drain_events() {
        if let KWinEvent::PointerEntered {
            window_id,
            window_type,
            ..
        } = event
            && matches!(window_type, WireWindowType::Normal)
        {
            entered.push(window_id);
        }
    }
}
/// The shipped script pushes `pointer_entered` once per entry of the
/// pointer into a window (`cursorPosChanged` + `windowAt(cursorPos)`), not for motion inside it and
/// not for leaving into empty desktop. The pointer is real compositor input, not the fake KWin of
/// `tests/js/lifecycle.js`.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_pointer_entering_a_window_pushes_one_pointer_entered_per_entry() {
    if !test_env::require_profile("wayland_live", &["kwin-wayland"]) {
        return;
    }
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let _isolated = isolated();
    let dir = tempfile::tempdir().unwrap();
    let (client, _service) = serving(Timeouts::default());
    let mut clients = vec![Client::spawn_kind(
        dir.path(),
        Kind::QtWayland,
        Start::Normal,
        "tessera-ptr-a",
    )];
    await_hello(&client, dir.path(), &mut clients);
    if clients.len() < 2 {
        clients.push(Client::spawn_kind(
            dir.path(),
            Kind::QtWayland,
            Start::Normal,
            "tessera-ptr-b",
        ));
    }
    let pids = [clients[0].0.id(), clients[1].0.id()];
    let (a_info, b_info) = wait_for("both pointer clients' windows in the snapshot", || {
        let snapshot = client.fetch_snapshot().ok()?;
        let of_pid = |pid: u32| {
            snapshot
                .windows
                .iter()
                .find(|w| client.window_pid(w.window) == Some(pid))
                .cloned()
        };
        Some((of_pid(pids[0])?, of_pid(pids[1])?))
    });
    let epoch = client.epoch();
    let (a, b) = (a_info.window, b_info.window);
    kwin_live::clear_desktop(&client, &[a, b]);
    let output = a_info.output.expect("window A output");
    let wa = wait_for("output work area", || {
        client.output_geometry_record(output)?.work_area
    });
    let win_w = 420.min(wa.width());
    let win_h = 340.min(wa.height());
    let b_x = wa.x() + i32::try_from(wa.width() - win_w).unwrap();
    let b_y = wa.y() + i32::try_from(wa.height() - win_h).unwrap();

    // Place A at top-left and B at bottom-right of work_area; focus B so its bottom-right stays
    // on top while A's top-left and the top-right desktop remain disjoint even on 640x480.
    let mut next = OperationId::FIRST.0;
    let mut place = |window: WindowId, x: i32, y: i32| {
        let id = OperationId(next);
        next += 1;
        let frame = Rect::new(x, y, win_w, win_h).unwrap();
        let outcome: GeometryOutcome = applied(
            submit_and_observe_geometry(&mut transport(&client), epoch, id, window, frame).unwrap(),
        );
        assert_eq!(outcome.effective, frame, "{outcome:?}");
    };
    place(a, wa.x(), wa.y());
    place(b, b_x, b_y);
    // Raise A then B above any pre-existing windows on the shared VM desktop, leaving B topmost.
    applied(submit_focus(&mut transport(&client), epoch, OperationId(next), a).unwrap());
    next += 1;
    applied(submit_focus(&mut transport(&client), epoch, OperationId(next), b).unwrap());

    let desk = (
        wa.x() + i32::try_from(wa.width()).unwrap() - 30,
        wa.y() + 30,
    );
    let in_a1 = (wa.x() + 30, wa.y() + 30);
    let in_a2 = (wa.x() + 60, wa.y() + 50);
    let in_b = (
        wa.x() + i32::try_from(wa.width()).unwrap() - 30,
        wa.y() + i32::try_from(wa.height()).unwrap() - 30,
    );

    let mut pointer = Pointer::start();
    // Park the pointer on the desktop and discard whatever the placement raised.
    pointer.move_to(desk.0, desk.1);
    thread::sleep(Duration::from_millis(500));
    let _ = client.drain_events();

    let mut entered = Vec::new();
    let mut step = |pointer: &mut Pointer, x: i32, y: i32, expect: usize, what: &str| {
        pointer.move_to(x, y);
        let end =
            Instant::now() + Duration::from_secs(if expect == entered.len() { 2 } else { 15 });
        while Instant::now() < end && entered.len() < expect {
            collect_entries(&client, &mut entered);
            thread::sleep(Duration::from_millis(100));
        }
        // A short grace so an extra, wrong event would also be seen before the count is checked.
        thread::sleep(Duration::from_millis(500));
        collect_entries(&client, &mut entered);
        assert_eq!(entered.len(), expect, "{what}: {entered:?}");
        entered.clone()
    };
    let entered = step(&mut pointer, in_a1.0, in_a1.1, 1, "entering A");
    let frames: Vec<_> = client
        .fetch_snapshot()
        .unwrap()
        .windows
        .iter()
        .map(|w| (w.window.raw(), w.frame))
        .collect();
    assert_eq!(
        entered[0],
        a.raw(),
        "first entry is window A (a={}, b={}, frames={frames:?})",
        a.raw(),
        b.raw()
    );
    step(&mut pointer, in_a2.0, in_a2.1, 1, "moving inside A");
    let entered = step(&mut pointer, in_b.0, in_b.1, 2, "entering B");
    assert_eq!(
        entered[1],
        b.raw(),
        "the second entry is window B (a={}, b={}, in_b={in_b:?}, frames={frames:?})",
        a.raw(),
        b.raw()
    );
    step(
        &mut pointer,
        desk.0,
        desk.1,
        2,
        "leaving into the empty desktop",
    );
    let entered = step(&mut pointer, in_a1.0, in_a1.1, 3, "entering A again");
    assert_eq!(entered[2], a.raw(), "the third entry is window A again");
    drop(clients);
}

/// The user's way in and out is the KWin Scripts page of System Settings
/// (`kcmshell6 kcm_kwin_scripts`). Unticking the shipped script and pressing Apply unloads it and
/// drops its `kwinrc` entry; ticking it again loads it back. The clicks are real compositor input
/// (EIS). The coordinates are the page's layout in the 1920x1080 virtual output of the pinned
/// kwin-session image (the window opens centred, Breeze style): the checkbox of "Tessera Wayland
/// Integration" and the Apply button. A change of the image's Qt/KDE packages can move them.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_system_settings_scripts_page_unloads_and_reloads_the_script() {
    if !test_env::require_profile("wayland_live", &["kwin-wayland"]) {
        return;
    }
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let _isolated = isolated();
    let config = std::path::PathBuf::from(std::env::var("XDG_CONFIG_HOME").expect("profile"));
    let enabled = || {
        fs::read_to_string(config.join("kwinrc"))
            .unwrap_or_default()
            .contains("tessera-kwin-waylandEnabled=true")
    };
    let loaded = || {
        gdbus(
            "/Scripting",
            "org.kde.kwin.Scripting.isScriptLoaded",
            &["tessera-kwin-wayland"],
        )
        .contains("true")
    };
    let setting = tessera_backend_test_support::kwin_settings::ScriptSetting::live(&config);
    setting.set(true);
    assert!(
        loaded() && enabled(),
        "the profile starts with the script loaded and enabled"
    );

    let dir = tempfile::tempdir().unwrap();
    let (client, _service) = serving(Timeouts::default());
    let mut dummy = Vec::new();
    await_hello(&client, dir.path(), &mut dummy);
    drop(dummy);
    struct Guard(std::process::Child);
    impl Drop for Guard {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let page = Guard(
        Command::new("kcmshell6")
            .arg("kcm_kwin_scripts")
            .env("QT_QPA_PLATFORM", "wayland")
            .env("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "1")
            .env("QT_ACCESSIBILITY", "1")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("kcmshell6 is part of the kwin-session image"),
    );
    let page_pid = page.0.id();
    let kcm_win = wait_for("kcmshell6 window in snapshot", || {
        client
            .fetch_snapshot()
            .ok()?
            .windows
            .into_iter()
            .find(|w| client.window_pid(w.window) == Some(page_pid))
    });
    applied(
        submit_focus(
            &mut transport(&client),
            client.epoch(),
            OperationId::FIRST,
            kcm_win.window,
        )
        .unwrap(),
    );
    let frame = settled_frame(&client, kcm_win.window);
    drop((client, _service));
    let (row, apply) = wait_for("kcmshell6 AT-SPI targets", || {
        let out = Command::new("python3")
            .args([
                "-c",
                "import sys, gi\ngi.require_version('Atspi','2.0')\nfrom gi.repository import Atspi\npid = int(sys.argv[1])\ndesk = Atspi.get_desktop(0)\ndlg = row = apply = None\ndef walk(n, d=0):\n global dlg, row, apply\n if d > 12: return\n r, nm = n.get_role_name(), n.get_name() or ''\n if r == 'dialog' and 'KWin Scripts' in nm:\n  c = n.get_component_iface()\n  if c: e = c.get_extents(Atspi.CoordType.SCREEN); dlg = (e.width, e.height)\n elif r == 'check box' and 'Tessera Wayland Integration' in nm:\n  c = n.get_component_iface()\n  if c: e = c.get_extents(Atspi.CoordType.SCREEN); row = (e.x + 25, e.y + e.height // 2)\n elif r in ('button', 'push button') and nm == 'Apply':\n  c = n.get_component_iface()\n  if c: e = c.get_extents(Atspi.CoordType.SCREEN); apply = (e.x + e.width // 2, e.y + e.height // 2)\n for i in range(n.get_child_count()):\n  ch = n.get_child_at_index(i)\n  if ch: walk(ch, d + 1)\nfor i in range(desk.get_child_count()):\n app = desk.get_child_at_index(i)\n if app and app.get_process_id() == pid:\n  walk(app)\nif dlg and row and apply:\n print(dlg[0], dlg[1], row[0], row[1], apply[0], apply[1])\n",
                &page_pid.to_string(),
            ])
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&out.stdout);
        let mut nums = text
            .split_whitespace()
            .filter_map(|s| s.parse::<i32>().ok());
        let (dw, dh) = (nums.next()?, nums.next()?);
        let off_x = frame.x() + (i32::try_from(frame.width()).unwrap() - dw) / 2;
        let off_y = frame.y() + (i32::try_from(frame.height()).unwrap() - dh);
        Some((
            (off_x + nums.next()?, off_y + nums.next()?),
            (off_x + nums.next()?, off_y + nums.next()?),
        ))
    });
    let mut pointer = Pointer::start();
    pointer.click_at(row.0, row.1);
    thread::sleep(Duration::from_secs(1));
    pointer.click_at(apply.0, apply.1);
    wait_for("Apply to unload the script", || (!loaded()).then_some(()));
    assert!(!enabled(), "Apply drops the script from kwinrc");

    pointer.click_at(row.0, row.1);
    thread::sleep(Duration::from_secs(1));
    pointer.click_at(apply.0, apply.1);
    wait_for("Apply to load the script again", || loaded().then_some(()));
    assert!(enabled(), "Apply writes the script back to kwinrc");
    drop(page);
}

/// The shipped script removes and gives back the border of a window KWin decorates, and says so
/// only after reading `noBorder` back from the real compositor: a hide and a restore each change
/// the state, a repeat changes nothing (KWin keeps the frame and gives the client the room, so
/// the snapshot frame proves nothing), a client that draws its own title bar keeps its border
/// (refused), and a full-screen window is refused before any write.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_shipped_script_hides_and_restores_the_border_it_reads_back() {
    use tessera_backend::facets::{DecorationOutcome, Decorations, FrameExtents};
    if !test_env::require_profile("wayland_live", &["kwin-wayland"]) {
        return;
    }
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let _isolated = isolated();
    let dir = tempfile::tempdir().unwrap();
    let (client, _service) = serving(Timeouts::default());
    let mut clients = Vec::new();
    await_hello(&client, dir.path(), &mut clients);
    let epoch = client.epoch();
    let mut next = OperationId::FIRST.0;
    let mut decorate = |window: WindowId, decorations: Decorations| {
        next += 1;
        submit_decoration(
            &mut transport(&client),
            epoch,
            OperationId(next),
            window,
            decorations,
        )
        .unwrap()
    };
    let denied = |code| OperationResult::Denied { reason: code };
    // KWin draws a title bar after it lists the window, so the snapshot is read until it shows it.
    let extents = |window: WindowId, what: &str, wanted: &dyn Fn(FrameExtents) -> bool| {
        wait_for(what, || {
            let info = client.fetch_snapshot().ok()?.window(window)?.clone();
            info.extents.filter(|extents| wanted(*extents))
        })
    };

    let (_qt, window) = open_window(&client, dir.path(), Kind::QtWayland, Start::Normal);
    let title_bar = extents(window, "the title bar in the snapshot", &|now| now.top > 0);
    let outcome = |executed| {
        let decorations = Decorations::Hidden;
        if executed {
            DecorationOutcome::Executed {
                window,
                decorations,
            }
        } else {
            DecorationOutcome::NoOp {
                window,
                decorations,
            }
        }
    };
    assert_eq!(
        applied(decorate(window, Decorations::Hidden)),
        outcome(true)
    );
    assert_eq!(
        applied(decorate(window, Decorations::Hidden)),
        outcome(false),
        "a repeat finds the border already gone"
    );
    extents(window, "a hidden border read as none", &|now| now.is_zero());
    let restored = |executed| {
        let decorations = Decorations::Restored;
        if executed {
            DecorationOutcome::Executed {
                window,
                decorations,
            }
        } else {
            DecorationOutcome::NoOp {
                window,
                decorations,
            }
        }
    };
    assert_eq!(
        applied(decorate(window, Decorations::Restored)),
        restored(true)
    );
    assert_eq!(
        applied(decorate(window, Decorations::Restored)),
        restored(false),
        "a window Tessera never hid is left as it is"
    );
    extents(window, "the title bar back in the snapshot", &|now| {
        now == title_bar
    });

    let (_bare, csd) = open_window(&client, dir.path(), Kind::QtWaylandFrameless, Start::Normal);
    assert_eq!(
        decorate(csd, Decorations::Hidden),
        denied(DiagnosticCode::ClientSideDecoratedRefused),
        "a client that draws its own title bar keeps its border"
    );
    extents(csd, "a title bar of the client read as no border", &|now| {
        now.is_zero()
    });

    let (_full, fullscreen) = open_window(&client, dir.path(), Kind::QtWayland, Start::Fullscreen);
    assert_eq!(
        decorate(fullscreen, Decorations::Hidden),
        denied(DiagnosticCode::WindowFullscreen)
    );
}

/// The entry titled `title` in the raw pages the daemon last read from the script, through its
/// read-only `Inspect` method after a fresh read: unlike the snapshot, the pages also list the
/// windows the tiler does not manage.
fn inspected_titled(client: &KWinIpcClient, title: &str) -> Option<KWinWindowDto> {
    client.fetch_snapshot().ok()?;
    let connection = futures_lite::future::block_on(zbus::Connection::session()).ok()?;
    let reply = futures_lite::future::block_on(connection.call_method(
        Some(BUS_NAME),
        OBJECT_PATH,
        Some(INTERFACE),
        "Inspect",
        &(),
    ))
    .ok()?;
    let body: String = reply.body().deserialize().ok()?;
    match serde_json::from_str(&body).ok()? {
        KWinInspectReply::Pages(pages) => pages
            .into_iter()
            .flat_map(|page| page.windows)
            .find(|window| window.title.as_deref() == Some(title)),
        KWinInspectReply::NoSnapshot => None,
    }
}

/// The core placement projection of a listed window, from the facts the snapshot reports for it.
fn placement(info: &WindowInfo, metadata: Option<&WindowMetadata>) -> PlacementVerdict {
    let mut window = Window::new(
        info.window,
        OutputId::new(0),
        info.membership.workspace_or(WorkspaceId::new(0)),
    );
    let observed = &mut window.observed;
    observed.membership = info.membership.clone();
    observed.minimized = info.state.iconic;
    observed.off_space = info.state.off_space;
    observed.fullscreen = info.state.fullscreen;
    observed.maximized = info.state.maximized;
    observed.modal = info.state.modal;
    observed.fixed_size = info.state.fixed_size;
    observed.parent = metadata.map_or(ParentRelation::Unknown, |m| m.parent);
    window.placement()
}

/// Baseline of a normal-type transient: a Qt Wayland window whose `transientParent` is the main
/// window and that is not modal, so its xdg_toplevel has a real parent. Records, each on its own
/// line, what the wire says of the child's parent, its native type, what the snapshot lists and
/// its frame at first sight and after a settle; then asserts that the child is not an independent
/// tileable window: the snapshot does not list it as tileable unless it names the main window as
/// its parent.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_normal_type_transient_is_not_an_independent_tileable_window() {
    if !test_env::require_profile("wayland_live", &["kwin-wayland"]) {
        return;
    }
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let dir = tempfile::tempdir().unwrap();
    let (client, _service) = serving(Timeouts::default());
    let mut clients = Vec::new();
    await_hello(&client, dir.path(), &mut clients);
    let _transient = Client::spawn_transient(
        dir.path(),
        "tessera-transient-main",
        "tessera-transient-child",
    );
    let main = wait_for("the main window on the wire", || {
        inspected_titled(&client, "tessera-transient-main")
    });
    let child = wait_for("the transient child on the wire", || {
        inspected_titled(&client, "tessera-transient-child")
    });
    let (main_id, child_id) = (WindowId::new(main.id), WindowId::new(child.id));
    let snapshot = client.fetch_snapshot().unwrap();
    let listed = snapshot.window(child_id).cloned();
    let metadata = client.window_metadata(child_id);
    eprintln!(
        "EVIDENCE kwin parent: the wire entry parent={:?} (main id={}); snapshot metadata parent={:?}",
        child.parent,
        main.id,
        metadata.as_ref().map(|m| m.parent)
    );
    eprintln!(
        "EVIDENCE kwin native type: child window_type={:?} modal={:?}; main window_type={:?}; snapshot metadata window_types={:?}",
        child.window_type,
        child.state.modal,
        main.window_type,
        metadata.as_ref().map(|m| m.window_types.clone())
    );
    eprintln!(
        "EVIDENCE kwin wire output: snapshot lists child={} state={:?} placement={:?}; main listed={}; raw wire child={child:?}",
        listed.is_some(),
        listed.as_ref().map(|info| info.state),
        listed
            .as_ref()
            .map(|info| placement(info, metadata.as_ref())),
        snapshot.window(main_id).is_some()
    );
    let first_child = child.frame;
    let first_main = main.frame;
    thread::sleep(Duration::from_secs(2));
    let settled_child = inspected_titled(&client, "tessera-transient-child").map(|w| w.frame);
    let settled_main = inspected_titled(&client, "tessera-transient-main").map(|w| w.frame);
    let settled_listed = client
        .fetch_snapshot()
        .unwrap()
        .window(child_id)
        .map(|info| info.frame);
    eprintln!(
        "EVIDENCE kwin frame changes: child first={first_child:?} settled={settled_child:?} changed={}; main first={first_main:?} settled={settled_main:?} changed={}; child snapshot frame first={:?} settled={settled_listed:?}",
        Some(first_child) != settled_child,
        Some(first_main) != settled_main,
        listed.as_ref().map(|info| info.frame)
    );
    // Independent: listed, given a frame by the core placement projection, and known to have no
    // parent.
    let independent = listed
        .as_ref()
        .is_some_and(|info| placement(info, metadata.as_ref()).is_tiled())
        && metadata.as_ref().map(|m| m.parent) == Some(ParentRelation::KnownNone);
    assert!(
        !independent,
        "a normal-type transient of {main_id:?} is listed as an independent tileable window: {listed:?}"
    );
}

/// Runs `kscreen-doctor` against the live session; restores the output on drop.
struct Output {
    name: String,
}

impl Output {
    fn set(name: &str, setting: &str) {
        let status = Command::new("kscreen-doctor")
            .arg(format!("output.{name}.{setting}"))
            .env("QT_QPA_PLATFORM", "wayland")
            .stdout(Stdio::null())
            .status()
            .expect("kscreen-doctor is part of the kwin-session image");
        assert!(status.success(), "kscreen-doctor output.{name}.{setting}");
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        // No assert here: a failing restore must not abort an unwinding test.
        for setting in ["rotation.normal", "scale.1"] {
            let _ = Command::new("kscreen-doctor")
                .arg(format!("output.{}.{setting}", self.name))
                .env("QT_QPA_PLATFORM", "wayland")
                .stdout(Stdio::null())
                .status();
        }
    }
}

fn outputs(client: &KWinIpcClient) -> Vec<(tessera_backend::facets::OutputInfo, Rect)> {
    wait_for("an output snapshot", || {
        client
            .fetch_snapshot()
            .map_err(|e| eprintln!("snapshot: {e:?}"))
            .ok()
    })
    .outputs
    .into_iter()
    .filter_map(|o| Some((o.clone(), o.frame?)))
    .collect()
}

fn an_output_rotation_and_scale_reach_the_snapshot_with_the_same_output_identity_for(kind: Kind) {
    use tessera_core::geometry::RationalScale;
    if !test_env::require_profile("wayland_live", &["kwin-wayland"]) {
        return;
    }
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let _isolated = isolated();
    let dir = tempfile::tempdir().unwrap();
    let (client, _service) = serving(Timeouts::default());
    let mut clients = Vec::new();
    await_hello(&client, dir.path(), &mut clients);
    let _window = open_window(&client, dir.path(), kind, Start::Normal);

    let before = outputs(&client);
    let (info, frame) = before.first().cloned().expect("the session has an output");
    let name = info.connector.clone().expect("the port");
    let _restore = Output { name: name.clone() };
    let frame_of = |id| {
        outputs(&client)
            .into_iter()
            .find(|(o, _)| o.output == id)
            .map(|(_, f)| f)
    };

    Output::set(&name, "rotation.left");
    let rotated = wait_for("rotated frame", || {
        frame_of(info.output).filter(|f| f.width() == frame.height() && f.height() == frame.width())
    });
    assert_eq!(
        (rotated.width(), rotated.height()),
        (frame.height(), frame.width()),
        "a quarter turn swaps the output's logical width and height under the same identity"
    );
    Output::set(&name, "rotation.normal");
    wait_for("normal frame", || {
        frame_of(info.output).filter(|f| *f == frame)
    });

    Output::set(&name, "scale.1.5");
    wait_for("scaled output", || {
        client.fetch_snapshot().ok()?;
        client
            .output_geometry_record(info.output)
            .filter(|g| g.scale == Some(RationalScale::new(3, 2).unwrap()))
    });
    let scaled = frame_of(info.output).expect("same identity after a scale change");
    assert!(
        scaled.width() < frame.width(),
        "a 1.5 scale shrinks the logical frame: {scaled:?} vs {frame:?}"
    );

    if let Some((other, _)) = before.get(1) {
        let other_scale = client.output_geometry_record(other.output).unwrap().scale;
        assert_ne!(
            other_scale,
            Some(RationalScale::new(3, 2).unwrap()),
            "mixed DPI: the second output keeps its own scale"
        );
    }
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_output_rotation_and_scale_reach_the_snapshot_with_the_same_output_identity() {
    an_output_rotation_and_scale_reach_the_snapshot_with_the_same_output_identity_for(
        Kind::QtWayland,
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_output_rotation_and_scale_reach_the_snapshot_with_the_same_output_identity_with_an_xwayland_client()
 {
    an_output_rotation_and_scale_reach_the_snapshot_with_the_same_output_identity_for(
        Kind::QtXwayland,
    );
}

fn mixed_dpi_outputs_keep_their_own_scale_and_identity_for(kind: Kind) {
    use tessera_core::geometry::RationalScale;
    if !test_env::require_profile("wayland_live", &["kwin-wayland"]) {
        return;
    }
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let _isolated = isolated();
    let dir = tempfile::tempdir().unwrap();
    let (client, _service) = serving(Timeouts::default());
    let mut clients = Vec::new();
    await_hello(&client, dir.path(), &mut clients);
    let _window = open_window(&client, dir.path(), kind, Start::Normal);

    let before = outputs(&client);
    let [(first, _), (second, _), ..] = before.as_slice() else {
        panic!(
            "the session has {} output(s); start it with TESSERA_KWIN_OUTPUT_COUNT=2",
            before.len()
        );
    };
    assert_ne!(
        first.output, second.output,
        "each output has its own identity"
    );
    let restore = (
        Output {
            name: first.connector.clone().expect("the port"),
        },
        Output {
            name: second.connector.clone().expect("the port"),
        },
    );
    let scale_of = |id| {
        client.fetch_snapshot().ok()?;
        client.output_geometry_record(id).and_then(|g| g.scale)
    };
    Output::set(&restore.0.name, "scale.1.5");
    let one_and_a_half = RationalScale::new(3, 2).unwrap();
    wait_for("the first output at 1.5", || {
        (scale_of(first.output) == Some(one_and_a_half)).then_some(())
    });
    assert_eq!(
        scale_of(second.output),
        Some(RationalScale::ONE),
        "mixed DPI: the second output keeps its own scale"
    );
    assert_eq!(
        outputs(&client)
            .iter()
            .map(|(o, _)| o.output)
            .collect::<Vec<_>>(),
        before.iter().map(|(o, _)| o.output).collect::<Vec<_>>(),
        "a scale change keeps both output identities"
    );
}

#[test]
#[ignore = "needs a 2-output session: TESSERA_KWIN_OUTPUT_COUNT=2 scripts/vm.sh test kde --headless misc ... -- --ignored"]
fn mixed_dpi_outputs_keep_their_own_scale_and_identity() {
    mixed_dpi_outputs_keep_their_own_scale_and_identity_for(Kind::QtWayland);
}

#[test]
#[ignore = "needs a 2-output session: TESSERA_KWIN_OUTPUT_COUNT=2 scripts/vm.sh test kde --headless misc ... -- --ignored"]
fn mixed_dpi_outputs_keep_their_own_scale_and_identity_with_an_xwayland_client() {
    mixed_dpi_outputs_keep_their_own_scale_and_identity_for(Kind::GtkXwayland);
}

/// An X11 client whose maximum is 0 wide and 500 tall: no toolkit sets a maximum of 0 itself.
const X11_ZERO_MAXIMUM: &str = r#"
import ctypes, os, sys
from ctypes import c_char_p, c_int, c_long, c_ulong, c_void_p, byref
x = ctypes.CDLL("libX11.so.6")
x.XOpenDisplay.restype = c_void_p
x.XOpenDisplay.argtypes = [c_char_p]
x.XDefaultRootWindow.restype = c_ulong
x.XDefaultRootWindow.argtypes = [c_void_p]
x.XCreateSimpleWindow.restype = c_ulong
x.XCreateSimpleWindow.argtypes = [c_void_p, c_ulong, c_int, c_int, c_int, c_int, c_int, c_ulong, c_ulong]
x.XInternAtom.restype = c_ulong
x.XInternAtom.argtypes = [c_void_p, c_char_p, c_int]
x.XStoreName.argtypes = [c_void_p, c_ulong, c_char_p]
x.XSetWMNormalHints.argtypes = [c_void_p, c_ulong, c_void_p]
x.XChangeProperty.argtypes = [c_void_p, c_ulong, c_ulong, c_ulong, c_int, c_int, c_void_p, c_int]
x.XMapWindow.argtypes = [c_void_p, c_ulong]
x.XNextEvent.argtypes = [c_void_p, c_void_p]
class SizeHints(ctypes.Structure):
    _fields_ = [("flags", c_long)] + [(name, c_int) for name in (
        "x y width height min_width min_height max_width max_height width_inc height_inc "
        "min_aspect_x min_aspect_y max_aspect_x max_aspect_y base_width base_height gravity").split()]
display = x.XOpenDisplay(None)
window = x.XCreateSimpleWindow(display, x.XDefaultRootWindow(display), 0, 0, 500, 400, 0, 0, 0xffffff)
hints = SizeHints(flags=16 | 32, min_width=100, min_height=100, max_width=0, max_height=500)
x.XSetWMNormalHints(display, window, byref(hints))
x.XStoreName(display, window, sys.argv[1].encode())
pid = c_long(os.getpid())
x.XChangeProperty(display, window, x.XInternAtom(display, b"_NET_WM_PID", 0), 6, 32, 0, byref(pid), 1)
x.XMapWindow(display, window)
event = (c_long * 24)()
while True:
    x.XNextEvent(display, event)
"#;

/// Sends KWin's own `maxSize` and decoration size of every probed window over the session bus, where the test reads
/// it: the snapshot turns both 0 and a huge maximum into "unlimited".
const CLAMP_PROBE: &str = "for (const w of workspace.windowList()) {
    if (w.caption.startsWith('tessera-clamp'))
        callDBus('org.tessera.Probe', '/probe', 'org.tessera.Probe', 'Report',
            w.caption + ' max ' + w.maxSize.width + ' x ' + w.maxSize.height + ' decoration '
            + Math.round(w.frameGeometry.width - w.clientGeometry.width) + ' x '
            + Math.round(w.frameGeometry.height - w.clientGeometry.height));
}
";

fn kwin_maximum_sizes(dir: &std::path::Path) -> String {
    let script = dir.join("clamp_probe.js");
    std::fs::write(&script, CLAMP_PROBE).unwrap();
    let mut monitor = Command::new("dbus-monitor")
        .args(["--session", "interface='org.tessera.Probe'"])
        .stdout(Stdio::piped())
        .spawn()
        .expect("dbus-monitor is part of the kwin-session image");
    thread::sleep(Duration::from_millis(500));
    let name = "tessera-clamp-probe";
    gdbus(
        "/Scripting",
        "org.kde.kwin.Scripting.loadScript",
        &[script.to_str().expect("utf-8 path"), name],
    );
    gdbus("/Scripting", "org.kde.kwin.Scripting.start", &[]);
    thread::sleep(Duration::from_secs(2));
    monitor.kill().unwrap();
    let output = monitor.wait_with_output().unwrap();
    gdbus("/Scripting", "org.kde.kwin.Scripting.unloadScript", &[name]);
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| line.trim().strip_prefix("string \""))
        .map(|line| format!("{}\n", line.trim_end_matches('"')))
        .collect()
}

/// Where the shipped script clamps a resize on a real KWin: at the window's maximum plus its
/// decoration, and nowhere for a maximum of 16384 and above. KWin reports no maximum of 0: an unset
/// axis is `i32::MAX`, and an X11 hint of 0 is 1.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_script_clamps_a_resize_by_the_maximum_of_the_window() {
    if !test_env::require_profile("wayland_live", &["kwin-wayland"]) {
        return;
    }
    let _turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    let _isolated = isolated();
    let dir = tempfile::tempdir().unwrap();
    let (client, _service) = serving(Timeouts::default());
    let mut clients = vec![Client::spawn_kind(
        dir.path(),
        Kind::QtWayland,
        Start::Normal,
        "tessera-acc-a",
    )];
    await_hello(&client, dir.path(), &mut clients);
    let epoch = client.epoch();

    // title, QML size rules (none: the X11 client), requested width, client maximum per axis
    let cases = [
        (
            "tessera-clamp-height",
            Some("maximumHeight: 500"),
            900,
            None,
            Some(500),
        ),
        (
            "tessera-clamp-16383",
            Some("maximumWidth: 16383"),
            16_500,
            Some(16_383),
            None,
        ),
        (
            "tessera-clamp-16384",
            Some("maximumWidth: 16384"),
            16_500,
            None,
            None,
        ),
        (
            "tessera-clamp-both",
            Some("maximumWidth: 700; maximumHeight: 500"),
            900,
            Some(700),
            Some(500),
        ),
        ("tessera-clamp-x11-zero", None, 900, Some(1), Some(500)),
    ];
    let windows: Vec<_> = cases
        .iter()
        .map(|&(title, rules, ..)| {
            let mut command = match rules {
                Some(rules) => {
                    let qml = dir.path().join(format!("{title}.qml"));
                    std::fs::write(
                        &qml,
                        format!(
                            "import QtQuick\nimport QtQuick.Window\nWindow {{ visible: true; \
                             width: 500; height: 400; {rules}; title: \"{title}\" }}\n"
                        ),
                    )
                    .unwrap();
                    let mut command = Command::new("qml6");
                    command
                        .arg(&qml)
                        .env("QT_QPA_PLATFORM", "wayland")
                        .env("QT_QUICK_BACKEND", "software");
                    command
                }
                None => {
                    let mut command = Command::new("python3");
                    command.args(["-c", X11_ZERO_MAXIMUM, title]);
                    command
                }
            };
            let child = command.stdout(Stdio::null()).spawn().expect(title);
            let pid = child.id();
            let process = Client(child, dir.path().join(format!("{title}.stderr.log")));
            let window = wait_for(title, || {
                client
                    .fetch_snapshot()
                    .ok()?
                    .windows
                    .iter()
                    .map(|w| w.window)
                    .find(|id| client.window_pid(*id) == Some(pid))
            });
            settled_frame(&client, window);
            (process, window)
        })
        .collect();
    let version = Command::new("kwin_wayland")
        .arg("--version")
        .output()
        .expect("kwin_wayland is part of the kwin-session image");
    let reported = kwin_maximum_sizes(dir.path());
    eprintln!("{}{reported}", String::from_utf8_lossy(&version.stdout));

    let mut next = 2000;
    let mut failures = Vec::new();
    for (&(title, _, width, max_width, max_height), (_, window)) in cases.iter().zip(&windows) {
        let info = client
            .fetch_snapshot()
            .unwrap()
            .window(*window)
            .unwrap()
            .clone();
        let extra = reported
            .lines()
            .find_map(|line| {
                line.strip_prefix(title)?
                    .split_once(" decoration ")?
                    .1
                    .split_once(" x ")
            })
            .map(|(width, height)| {
                (
                    width.parse::<u32>().unwrap(),
                    height.parse::<u32>().unwrap(),
                )
            })
            .unwrap_or_else(|| panic!("KWin reported no decoration of {title}: {reported}"));
        let read = info
            .extents
            .map(|extents| (extents.horizontal(), extents.vertical()));
        assert_eq!(read, Some(extra), "{title}: the decoration in the snapshot");
        let target = Rect::new(info.frame.x(), info.frame.y(), width, 700).unwrap();
        let expected = (
            max_width.map_or(width, |max: u32| width.min(max + extra.0)),
            max_height.map_or(700, |max: u32| 700.min(max + extra.1)),
        );
        next += 1;
        submit_and_observe_geometry(
            &mut transport(&client),
            epoch,
            OperationId(next),
            *window,
            target,
        )
        .unwrap();
        let until = Instant::now() + Duration::from_secs(5);
        let size = loop {
            let frame = client
                .fetch_snapshot()
                .unwrap()
                .window(*window)
                .unwrap()
                .frame;
            let size = (frame.width(), frame.height());
            if size == expected || Instant::now() >= until {
                break size;
            }
            thread::sleep(Duration::from_millis(100));
        };
        eprintln!("{title}: decoration {extra:?}, requested {width}x700, got {size:?}");
        if size != expected {
            failures.push(format!("{title}: got {size:?}, expected {expected:?}"));
        }
    }
    assert!(failures.is_empty(), "{reported}{}", failures.join("\n"));
}
