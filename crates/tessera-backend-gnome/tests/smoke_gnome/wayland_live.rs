// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Contract tests against the shipped `extension.js` loaded into a real headless
//! GNOME Shell: the `gnome-wayland` live session runs `<this test binary>`. The extension is the one
//! the container copied from the repo into a private data home. Outside that profile the test
//! reports UNRUN and does nothing.
//!
//! The tests of this binary share one Shell and its window list, so they run one at a time. Tests
//! that disable the extension or replace the Shell are their own binaries (`wayland_restart`).

use std::fs;
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::process::Command;
use tessera_backend_bridge::{submit_and_observe_geometry, submit_focus, submit_maximize};
use tessera_backend_gnome::doubles::transport::submitted;

use tessera_backend::facets::{
    FocusOutcome, GeometryOutcome, GeometryStatus, MinimumClientSize, WindowInfo, WindowMetadata,
};
use tessera_backend::operation::{Clock, OperationId};
use tessera_backend::registry::{BackendEvent, BackendFactory};
use tessera_backend_gnome::client::{GnomeIpcClient, GnomeTraceClock};
use tessera_core::geometry::Rect;
use tessera_core::layout::WindowId;
use tessera_core::model::{OutputId, WorkspaceId};
use tessera_core::observed::{Observed, ParentRelation, Window};
use tessera_core::rules::PlacementVerdict;

use crate::support;
use crate::test_env;
use tessera_backend_gnome::doubles::gnome_live;

use gnome_live::{
    Client, applied, connect, connect_observer, inspected_titled, socket, wait_for, window_titled,
};

const MIN_WIDTH: u32 = 400;
const MIN_HEIGHT: u32 = 300;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn shipped_extension_settles_geometry_and_keeps_epoch_and_seq_per_connection() {
    if !test_env::require_profile("wayland_live", &["gnome-wayland"]) {
        return;
    }
    let _exclusive = crate::exclusive();
    let path = socket();

    // The extension's socket is private to the user.
    let meta = fs::symlink_metadata(&path).expect("the shipped extension listens on its socket");
    assert!(meta.file_type().is_socket());
    assert_eq!(meta.permissions().mode() & 0o777, 0o600);

    // Handshake with the real extension.
    let (mut client, epoch) = connect_capturing_sequence(&path);
    assert_ne!(epoch, 0);
    assert!(client.is_connected());
    assert!(!client.announced_operations().is_empty());

    // Two windows, so focus has somewhere to go.
    let dir = std::env::temp_dir().join(format!("tessera-gnome-live-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let _windows = [
        Client::spawn(&[], &dir, "tessera-acc-a"),
        Client::spawn(&[], &dir, "tessera-acc-b"),
    ];
    let snapshot = wait_for("two managed windows in the snapshot", || {
        let snapshot = client.fetch_snapshot().ok()?;
        (snapshot.windows.len() >= 2).then_some(snapshot)
    });
    let first = snapshot.windows[0].clone();
    let second = snapshot.windows[1].clone();
    let mut next = OperationId::FIRST.0;
    let mut id = || {
        let id = OperationId(next);
        next += 1;
        id
    };

    // A move keeps the size and settles exactly.
    let moved = Rect::new(
        first.frame.x() + 40,
        first.frame.y() + 30,
        first.frame.width(),
        first.frame.height(),
    )
    .unwrap();
    let outcome: GeometryOutcome = applied(
        submitted(&mut client, |t| {
            submit_and_observe_geometry(t, epoch, id(), first.window, moved)
        })
        .unwrap(),
    );
    assert_eq!(outcome.status, GeometryStatus::Applied, "{outcome:?}");
    assert_eq!(outcome.effective, moved);
    assert_eq!(
        client
            .fetch_snapshot()
            .unwrap()
            .window(first.window)
            .unwrap()
            .frame,
        moved,
        "the reread frame is the observed one"
    );

    // A resize may wait on the client's size-changed: the daemon dates that signal on receipt, after the
    // request and before the re-read.
    let wider = Rect::new(moved.x(), moved.y(), moved.width() + 60, moved.height()).unwrap();
    let sent = GnomeTraceClock.trace_now();
    let outcome: GeometryOutcome = applied(
        submitted(&mut client, |t| {
            submit_and_observe_geometry(t, epoch, id(), first.window, wider)
        })
        .unwrap(),
    );
    assert_eq!(outcome.status, GeometryStatus::Applied, "{outcome:?}");
    let read = outcome.read_at.expect("read dated");
    // A Shell that had already committed the frame at the read needs no signal; one that had not
    // is dated on receipt, after the request and before the re-read.
    if let Some(signalled) = outcome.signalled_at {
        assert!(
            sent <= signalled && signalled < read,
            "{sent:?} {signalled:?} {read:?}"
        );
    } else {
        assert!(sent < read, "{sent:?} {read:?}");
    }
    let moved = wider;

    // A size below the client's minimum is reported Clamped from the settled frame.
    let too_small = Rect::new(moved.x(), moved.y(), MIN_WIDTH / 2, MIN_HEIGHT / 2).unwrap();
    let result = submitted(&mut client, |t| {
        submit_and_observe_geometry(t, epoch, id(), first.window, too_small)
    })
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
    assert!(outcome.effective.width() >= MIN_WIDTH && outcome.effective.height() >= MIN_HEIGHT);

    // Focus is Executed only after the extension reads the window back as focused.
    let reread = client.fetch_snapshot().unwrap();
    let target = if reread.active_window == Some(first.window) {
        second.window
    } else {
        first.window
    };
    let focus = applied(submitted(&mut client, |t| submit_focus(t, epoch, id(), target)).unwrap());
    assert_eq!(focus, FocusOutcome::Executed { window: target });
    assert_eq!(client.fetch_snapshot().unwrap().active_window, Some(target));

    assert_wire_sequence(&mut client, epoch);

    // While this controller is attached a second one is refused by name.
    let mut intruder = tessera_backend_gnome::client::GnomeIpcClient::new();
    let refused = gnome_live::dial(&path, &mut intruder);
    assert!(
        matches!(
            &refused,
            tessera_backend_gnome::connector::ConnectorState::Unavailable { last_error, .. }
                if *last_error == tessera_backend_gnome::error::GnomeIpcError::ControllerBusy
        ),
        "a second controller must be refused: {refused:?}"
    );
    assert!(
        client.is_connected(),
        "the refusal leaves the controller attached"
    );

    // Losing the controller frees the slot; the next connection gets a new epoch and its own
    // seq from 1; the first connection's counter does not leak into it (no spurious resnapshot).
    drop(client);
    let (mut late, late_epoch) = connect_capturing_sequence(&path);
    assert!(late_epoch > epoch, "a reconnect must never reuse an epoch");
    let back = Rect::new(
        moved.x() - 10,
        moved.y(),
        outcome.effective.width(),
        outcome.effective.height(),
    )
    .unwrap();
    applied(
        submitted(&mut late, |t| {
            submit_and_observe_geometry(t, late_epoch, id(), first.window, back)
        })
        .unwrap(),
    );
    late.fetch_snapshot()
        .expect("the late connection reads the first event as seq 1");
    assert_wire_sequence(&mut late, late_epoch);
}

fn connect_capturing_sequence(path: &std::path::Path) -> (GnomeIpcClient, u64) {
    let mut client = GnomeIpcClient::new();
    client.capture_wire_sequence();
    match gnome_live::dial(path, &mut client) {
        tessera_backend_gnome::connector::ConnectorState::Connected { epoch, .. } => {
            (client, epoch)
        }
        other => panic!("could not connect to the shipped extension: {other:?}"),
    }
}

fn assert_wire_sequence(client: &mut GnomeIpcClient, epoch: u64) {
    // The gate deliberately omits obsolete frame events from its application drain.
    assert_eq!(client.epoch(), epoch);
    let wire = client.take_wire_sequence().expect("wire capture started");
    assert!(!wire.is_empty(), "moving and resizing pushed no event");
    for (index, &(event_epoch, seq)) in wire.iter().enumerate() {
        assert_eq!((event_epoch, seq), (epoch, index as u64 + 1), "{wire:?}");
    }
}

/// An observer reads the Shell next to the attached controller: it takes no slot and no token, and
/// both see the same window.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_observer_reads_the_shell_while_the_controller_is_attached() {
    if !test_env::require_profile("wayland_live", &["gnome-wayland"]) {
        return;
    }
    let _exclusive = crate::exclusive();
    let (mut controller, _epoch) = connect(&socket());
    let dir = tempfile::tempdir().unwrap();
    let _window = Client::spawn(&[], dir.path(), "tessera-observer-probe");
    let (mut observer, _epoch) = connect_observer(&socket());
    let seen = window_titled(&mut observer, "tessera-observer-probe");
    assert_eq!(
        window_titled(&mut controller, "tessera-observer-probe").window,
        seen.window,
        "controller and observer see the same window"
    );
}

/// F3: a GTK4 window that is `modal` and `transient_for` its parent reads as modal through the
/// documented Meta API (`get_window_type() == MODAL_DIALOG || is_attached_dialog()`), and the
/// parent does not. The snapshot lists only what the tiler may tile, so a modal is read through
/// the inspection, which lists every window; the snapshot never lists it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_gtk4_modal_dialog_reads_as_modal_and_its_parent_does_not() {
    if !test_env::require_profile("wayland_live", &["gnome-wayland"]) {
        return;
    }
    let _exclusive = crate::exclusive();
    let (mut client, _epoch) = connect(&socket());
    let dir = tempfile::tempdir().unwrap();
    let _windows = Client::spawn_modal(
        &[],
        dir.path(),
        "tessera-modal-main",
        "tessera-modal-dialog",
        "tessera-modal-plain",
    );
    let dialog = inspected_titled(&mut client, "tessera-modal-dialog");
    let main = inspected_titled(&mut client, "tessera-modal-main");
    let plain = inspected_titled(&mut client, "tessera-modal-plain");
    assert_eq!(
        dialog.state.modal,
        Some(true),
        "the modal transient dialog must read as modal: {dialog:?}"
    );
    assert_eq!(
        main.state.modal,
        Some(false),
        "the parent of a modal is not modal: {main:?}"
    );
    assert_eq!(
        plain.state.modal,
        Some(false),
        "a transient window that is not modal does not read as modal: {plain:?}"
    );
    let snapshot = client.fetch_snapshot().unwrap();
    assert!(
        snapshot.window(WindowId::new(dialog.id)).is_none(),
        "a modal is never tiled, so the snapshot does not list it: {dialog:?}"
    );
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

/// Baseline of a normal-type transient: a GTK4 window `transient_for` its main window and not
/// modal, so its xdg_toplevel has a real parent. Waits until both windows are mapped (the main
/// window listed with a non-zero frame, the child inspected with a non-zero frame), then records,
/// each on its own line, what the Shell says of the child's parent, its native type, what the wire
/// lists and its frame at first sight and after a settle; then asserts on the settled snapshot that
/// the child is not an independent tileable window: it is not listed as tileable unless it names
/// the main window as its parent.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_normal_type_transient_is_not_an_independent_tileable_window() {
    if !test_env::require_profile("wayland_live", &["gnome-wayland"]) {
        return;
    }
    let _exclusive = crate::exclusive();
    let (mut client, _epoch) = connect(&socket());
    let dir = tempfile::tempdir().unwrap();
    let _windows = Client::spawn_modal(
        &[],
        dir.path(),
        "tessera-transient-main",
        "tessera-transient-modal",
        "tessera-transient-child",
    );
    let main_listed = wait_for("the transient's main window listed with a frame", || {
        Some(window_titled(&mut client, "tessera-transient-main"))
            .filter(|info| info.frame.width() > 0 && info.frame.height() > 0)
    });
    let child = wait_for("the transient child inspected with a frame", || {
        Some(inspected_titled(&mut client, "tessera-transient-child"))
            .filter(|window| window.frame.width > 0 && window.frame.height > 0)
    });
    let main = inspected_titled(&mut client, "tessera-transient-main");
    let (main_id, child_id) = (WindowId::new(main.id), WindowId::new(child.id));
    assert_eq!(main_listed.window, main_id, "{main_listed:?} {main:?}");
    let snapshot = client.fetch_snapshot().unwrap();
    let listed = snapshot.window(child_id).cloned();
    let metadata = client.window_metadata(child_id);
    eprintln!(
        "EVIDENCE gnome parent: inspection parent={:?} (main id={}); snapshot metadata parent={:?}",
        child.parent,
        main.id,
        metadata.as_ref().map(|m| m.parent)
    );
    eprintln!(
        "EVIDENCE gnome native type: child window_type={:?} modal={:?}; main window_type={:?}; snapshot metadata window_types={:?}",
        child.window_type,
        child.state.modal,
        main.window_type,
        metadata.as_ref().map(|m| m.window_types.clone())
    );
    eprintln!(
        "EVIDENCE gnome wire output: snapshot lists child={} state={:?} placement={:?}; main listed={}; raw inspection child={child:?}",
        listed.is_some(),
        listed.as_ref().map(|info| info.state),
        listed
            .as_ref()
            .map(|info| placement(info, metadata.as_ref())),
        snapshot.window(main_id).is_some()
    );
    let first_child = child.frame;
    let first_main = main.frame;
    std::thread::sleep(std::time::Duration::from_secs(2));
    let settled_child = inspected_titled(&mut client, "tessera-transient-child").frame;
    let settled_main = inspected_titled(&mut client, "tessera-transient-main").frame;
    let settled_snapshot = client.fetch_snapshot().unwrap();
    let settled_listed = settled_snapshot.window(child_id).cloned();
    let settled_metadata = client.window_metadata(child_id);
    eprintln!(
        "EVIDENCE gnome frame changes: child first={first_child:?} settled={settled_child:?} changed={}; main first={first_main:?} settled={settled_main:?} changed={}; child snapshot frame first={:?} settled={:?}",
        first_child != settled_child,
        first_main != settled_main,
        listed.as_ref().map(|info| info.frame),
        settled_listed.as_ref().map(|info| info.frame)
    );
    eprintln!(
        "EVIDENCE gnome settled snapshot: child listed={} state={:?} placement={:?} parent={:?} window_types={:?}; main listed={}",
        settled_listed.is_some(),
        settled_listed.as_ref().map(|info| info.state),
        settled_listed
            .as_ref()
            .map(|info| placement(info, settled_metadata.as_ref())),
        settled_metadata.as_ref().map(|m| m.parent),
        settled_metadata.as_ref().map(|m| m.window_types.clone()),
        settled_snapshot.window(main_id).is_some()
    );
    // Independent: listed, given a frame by the core placement projection, and known to have no
    // parent.
    let independent = settled_listed
        .as_ref()
        .is_some_and(|info| placement(info, settled_metadata.as_ref()).is_tiled())
        && settled_metadata.as_ref().map(|m| m.parent) == Some(ParentRelation::KnownNone);
    assert!(
        !independent,
        "a normal-type transient of {main_id:?} is listed as an independent tileable window: {settled_listed:?}"
    );
}

/// The window titled `title` once the Shell placed it: its frame is the same for a second.
fn resting(client: &mut GnomeIpcClient, title: &str) -> WindowInfo {
    let (mut last, mut same) = (None, 0);
    wait_for(&format!("{title:?} at rest"), || {
        let window = window_titled(client, title);
        same = if last == Some(window.frame) {
            same + 1
        } else {
            0
        };
        last = Some(window.frame);
        (same == 5).then_some(window)
    })
}

/// Asks for a size below the minimum of the window, 40 px right and 30 px below of where it is,
/// and checks that it goes there with exactly the minimum that the Shell reports for its frame.
fn goes_to_the_requested_place(
    client: &mut GnomeIpcClient,
    epoch: u64,
    title: &str,
) -> MinimumClientSize {
    let window = resting(client, title);
    let asked = Rect::new(window.frame.x() + 40, window.frame.y() + 30, 1, 1).unwrap();
    submitted(client, |t| {
        submit_and_observe_geometry(t, epoch, OperationId::FIRST, window.window, asked)
    })
    .unwrap();
    let frame = resting(client, title).frame;
    assert_eq!((frame.x(), frame.y()), (asked.x(), asked.y()));
    let minimum = client.window_metadata(window.window).unwrap().minimum_size;
    let minimum = minimum.expect("the window declares a minimum");
    eprintln!("{title}: {frame:?}, {minimum:?}");
    assert_eq!(
        (frame.width(), frame.height()),
        (minimum.width, minimum.height)
    );
    minimum
}

/// A window that refuses the size asked for still goes to the place asked for.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_window_that_keeps_a_larger_size_goes_to_the_requested_place() {
    if !test_env::require_profile("wayland_live", &["gnome-wayland"]) {
        return;
    }
    let _exclusive = crate::exclusive();
    let (mut client, epoch) = connect(&socket());
    let dir = tempfile::tempdir().unwrap();
    let _x11 = Client::spawn_x11(&[], dir.path(), "tessera-x11-fitted");
    goes_to_the_requested_place(&mut client, epoch, "tessera-x11-fitted");
    let _wayland = Client::spawn(&[], dir.path(), "tessera-wayland-fitted");
    // GTK draws the shadow of this window itself, outside the frame.
    let minimum = goes_to_the_requested_place(&mut client, epoch, "tessera-wayland-fitted");
    assert_eq!(
        (minimum.width, minimum.height),
        (gnome_live::MIN_WIDTH, gnome_live::MIN_HEIGHT)
    );
}

/// An XWayland client (`GDK_BACKEND=x11` on the Shell's own Xwayland) is inventoried and moved
/// by the same extension code as a native Wayland window: the move settles on the exact frame.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_xwayland_window_is_listed_and_settles_a_move() {
    if !test_env::require_profile("wayland_live", &["gnome-wayland"]) {
        return;
    }
    let _exclusive = crate::exclusive();
    let (mut client, epoch) = connect(&socket());
    let dir = tempfile::tempdir().unwrap();
    let _window = Client::spawn_x11(&[], dir.path(), "tessera-x11");
    let window = window_titled(&mut client, "tessera-x11");
    assert!(
        window.frame.width() > 0 && window.frame.height() > 0,
        "{window:?}"
    );
    assert!(window.state.modal.is_known_false(), "{window:?}");

    let moved = Rect::new(
        window.frame.x() + 40,
        window.frame.y() + 30,
        window.frame.width(),
        window.frame.height(),
    )
    .unwrap();
    let outcome: GeometryOutcome = applied(
        submitted(&mut client, |t| {
            submit_and_observe_geometry(t, epoch, OperationId::FIRST, window.window, moved)
        })
        .unwrap(),
    );
    assert_eq!(outcome.status, GeometryStatus::Applied, "{outcome:?}");
    assert_eq!(outcome.effective, moved);
    assert_eq!(
        client
            .fetch_snapshot()
            .unwrap()
            .window(window.window)
            .unwrap()
            .frame,
        moved,
        "the reread frame is the observed one"
    );
}

/// Dials `path` as another UID and returns what the
/// probe printed. `None` is UNRUN, reported on stderr, and only for the one failure that means
/// "no second UID is possible" (`setresuid failed: Operation not permitted`); any other failing
/// probe is a harness fault and panics with its stderr.
fn dial_as_other_uid(test: &str, script: &str, path: &std::path::Path) -> Option<String> {
    let launcher = std::path::PathBuf::from(std::env::var_os("HOME").expect("HOME"))
        .join(".local/bin/tessera-cross-uid-probe");
    if launcher.is_file() {
        use std::io::Write;
        use std::process::Stdio;
        let mut child = Command::new(launcher)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("cross-UID probe");
        writeln!(child.stdin.take().unwrap(), "{}", path.display()).unwrap();
        let output = child.wait_with_output().expect("cross-UID probe result");
        assert!(output.status.success(), "cross-UID probe failed");
        let result = String::from_utf8(output.stdout).expect("probe output");
        let (uid, outcome) = result.trim().split_once(' ').expect("probe UID and result");
        assert_ne!(uid.parse::<u32>().expect("probe UID"), gnome_live::uid());
        return Some(outcome.to_owned());
    }
    let other = (gnome_live::uid() + 1).to_string();
    let output = Command::new("setpriv")
        .args([&format!("--reuid={other}"), &format!("--regid={other}")])
        .args(["--clear-groups", "python3", "-c", script])
        .arg(path)
        .output()
        .expect("setpriv is part of the gnome-session image");
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() && stderr.contains("setresuid failed: Operation not permitted") {
        test_env::unrun(
            test,
            "setpriv",
            &format!(
                "no second UID in the container (setpriv --reuid={other}: {})",
                stderr.trim()
            ),
        );
        return None;
    }
    assert!(
        output.status.success(),
        "the probe as UID {other} failed: {:?}, stderr: {}",
        output.status,
        stderr.trim()
    );
    Some(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// Widens the mode of a path for the lifetime of the guard and puts the saved one back on drop,
/// also when the test panics.
struct Relaxed {
    saved: Vec<(std::path::PathBuf, u32)>,
}

impl Relaxed {
    fn new() -> Self {
        Self { saved: Vec::new() }
    }

    fn set(&mut self, path: &std::path::Path, mode: impl FnOnce(u32) -> u32) {
        let current = fs::metadata(path)
            .expect("path to relax")
            .permissions()
            .mode()
            & 0o7777;
        fs::set_permissions(path, fs::Permissions::from_mode(mode(current))).expect("relax mode");
        self.saved.push((path.to_path_buf(), current));
    }
}

impl Drop for Relaxed {
    fn drop(&mut self) {
        for (path, mode) in self.saved.iter().rev() {
            let _ = fs::set_permissions(path, fs::Permissions::from_mode(*mode));
        }
    }
}

/// Connects, sends nothing, and reports how the peer ended the connection: `eof` (closed),
/// `reset` (ECONNRESET), `open` (it sent bytes), `timeout` (still open after 3 s, well under the
/// extension's 8 s handshake deadline).
const DIAL_AND_WAIT: &str = "import socket,sys\ns=socket.socket(socket.AF_UNIX)\ns.connect(sys.argv[1])\ns.settimeout(3)\ntry:\n d=s.recv(1)\n print('eof' if d==b'' else 'open')\nexcept ConnectionResetError:\n print('reset')\nexcept socket.timeout:\n print('timeout')\n";

/// The extension's own peer check (`_handleIncoming`: `get_unix_user()` against the Shell's uid).
/// The owner temporarily opens the way for another UID (home and runtime directory traversal, socket `0666`;
/// a guard restores the modes), so the kernel accepts the connection and only the extension can
/// turn it down: it must close the connection without a handshake, while the owner's own
/// connection keeps working.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_extension_closes_a_connection_of_another_uid() {
    const TEST: &str = "the_extension_closes_a_connection_of_another_uid";
    if !test_env::require_profile("wayland_live", &["gnome-wayland"]) {
        return;
    }
    let _exclusive = crate::exclusive();
    let path = socket();
    let (client, _) = connect(&path);
    let home = std::path::PathBuf::from(std::env::var_os("HOME").expect("the profile sets HOME"));
    let runtime = path.parent().expect("the socket is in the runtime dir");
    let printed = {
        let mut relaxed = Relaxed::new();
        relaxed.set(&home, |m| m | 0o011);
        relaxed.set(runtime, |m| m | 0o011);
        relaxed.set(&path, |_| 0o666);
        dial_as_other_uid(TEST, DIAL_AND_WAIT, &path)
    };
    let Some(printed) = printed else {
        return;
    };
    assert!(
        printed == "eof" || printed == "reset",
        "the extension must close a different-UID connection that the kernel accepted, probe saw: {printed}"
    );
    assert!(
        client.is_connected(),
        "the owner's connection keeps working"
    );
    drop(client);
    let (second, epoch) = connect(&path);
    assert_ne!(epoch, 0);
    assert!(second.is_connected());
}

/// Live: work_area reported by OutputGeometry excludes the GNOME Shell top bar.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn work_area_excludes_the_top_bar_in_live_gnome_shell() {
    if !test_env::require_profile("wayland_live", &["gnome-wayland"]) {
        return;
    }
    let _exclusive = crate::exclusive();
    let path = socket();
    let (client, _) = connect(&path);
    let adapter = tessera_backend_gnome::adapter::GnomeWaylandAdapter::with_client(client);
    let driver = adapter.open(&adapter.probe()).expect("session driver");
    let geometry = driver.output_geometry().expect("OutputGeometry facet");
    let enumeration = driver
        .output_enumeration()
        .expect("OutputEnumeration facet");
    let outputs = enumeration.outputs().expect("outputs list");
    assert!(
        !outputs.is_empty(),
        "live GNOME Shell must have at least one output"
    );
    let primary = outputs
        .iter()
        .find(|o| o.primary)
        .expect("must have a primary monitor");
    let frame = primary.frame.expect("primary output frame");
    let work = geometry
        .work_area(primary.output)
        .expect("primary work area");
    assert!(
        work.height() < frame.height() || work.y() > frame.y(),
        "primary work area {work:?} must exclude the top bar from primary frame {frame:?}"
    );
    assert!(
        outputs.iter().any(|o| {
            let f = o.frame.expect("frame");
            let w = geometry.work_area(o.output).expect("work");
            w.height() < f.height() || w.y() > f.y()
        }),
        "at least the primary monitor must exclude the top bar"
    );
}

/// Live: maximizing then restoring a window announces the state the snapshot reads.
/// The first harnessed GNOME state check: the extension emits `window_state_changed` on the
/// Shell's state notifies, and the driver surfaces each as `BackendEvent::WindowStateChanged`.
/// A maximize fires two notifies (horizontal then vertical); an intermediate event may carry
/// the pre-flip state, so each direction waits for the settled event the snapshot agrees with.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_maximized_window_announces_the_state_the_snapshot_reads() {
    if !test_env::require_profile("wayland_live", &["gnome-wayland"]) {
        return;
    }
    let _exclusive = crate::exclusive();
    let (client, epoch) = connect(&socket());
    let adapter = tessera_backend_gnome::adapter::GnomeWaylandAdapter::with_client(client);
    let probe = adapter.probe();
    let driver = adapter.open(&probe).expect("session driver");
    let mut next = OperationId::FIRST.0;
    let mut id = || {
        let op = OperationId(next);
        next += 1;
        op
    };
    let dir = tempfile::tempdir().unwrap();
    let _window = Client::spawn(&[], dir.path(), "tessera-state-live");
    let info = {
        let locked = adapter.client();
        let mut guard = locked.lock().unwrap();
        window_titled(&mut guard, "tessera-state-live")
    };
    assert_eq!(
        info.state.maximized,
        Observed::Known(false),
        "a fresh probe window starts unmaximized: {info:?}"
    );
    // Prime the off_space judge: it reads the last snapshot's membership, so the probe
    // window must be in a snapshot the driver read before its state flips.
    wait_for("the driver snapshot to list the probe window", || {
        driver.snapshot().ok()?.window(info.window).map(|_| ())
    });
    for maximized in [true, false] {
        {
            let locked = adapter.client();
            let mut guard = locked.lock().unwrap();
            applied(
                submitted(&mut guard, |t| {
                    submit_maximize(t, epoch, id(), info.window, maximized)
                })
                .unwrap(),
            );
        }
        let seen = support::tick::events_until(
            &*driver,
            "the announced window state",
            gnome_live::DEADLINE,
            std::time::Duration::from_millis(50),
            |events| {
                events.iter().any(|event| {
                    matches!(
                        event,
                        BackendEvent::WindowStateChanged { window, state }
                        if *window == info.window
                            && state.maximized == Observed::Known(maximized)
                    )
                })
            },
        );
        // The last state event for the window is the settled one: a maximize fires two
        // notifies and an earlier one may still carry the pre-flip state.
        let announced = seen
            .iter()
            .filter_map(|event| match event {
                BackendEvent::WindowStateChanged { window, state } if *window == info.window => {
                    Some(*state)
                }
                _ => None,
            })
            .next_back();
        let snapshot = {
            let locked = adapter.client();
            let mut guard = locked.lock().unwrap();
            guard
                .fetch_snapshot()
                .expect("the Shell answers a snapshot")
                .window(info.window)
                .expect("the probe window is listed")
                .state
        };
        let trail: Vec<_> = seen
            .iter()
            .filter_map(|event| match event {
                BackendEvent::WindowStateChanged { window, state } if *window == info.window => {
                    Some(state.maximized)
                }
                _ => None,
            })
            .collect();
        assert_eq!(
            announced,
            Some(snapshot),
            "the announced state is what the snapshot reads (maximized={maximized}); state trail: {trail:?}"
        );
    }
}
