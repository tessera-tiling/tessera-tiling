// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Against the shipped `main.js` in a real headless `kwin_wayland --virtual`, the compositor
//! is killed and restarted, and the daemon must reconnect under a new epoch.
//! the `kwin-wayland` live session runs `<compiled smoke_kwin_restart test binary>`. It is its own test
//! binary, hence its own container run, because it replaces the profile's compositor: tests that
//! share the first compositor must not run after it. Outside that profile, or outside a disposable
//! container (a VM's real Plasma session), it reports UNRUN: it kills every `kwin_wayland` it sees.

use std::fs;
use std::process::{Command, Stdio};
use std::thread;
use std::time::Duration;
use tessera_backend_bridge::submit_focus;
use tessera_backend_kwin::fake_script::transport;

use tessera_backend::operation::OperationId;
use tessera_backend_kwin::Timeouts;
use tessera_backend_kwin::protocol::LIVENESS_MS;
use tessera_core::layout::WindowId;

const TEST_LIVENESS: Duration = Duration::from_millis(LIVENESS_MS * 2 / 15);

#[path = "smoke_kwin/kwin_live.rs"]
mod kwin_live;
#[path = "support/test_env.rs"]
mod test_env;

use kwin_live::{Client, Kind, Start, await_hello, serving, wait_for};

/// Starts a replacement `kwin_wayland`, the way `entrypoint-wayland.sh` started the first one;
/// the environment (bus, runtime dir, data home, socket name) is inherited from the container.
/// Never killed: the container ends with its processes. A thread reaps it if it exits earlier.
fn start_replacement_kwin() {
    let socket = std::env::var("WAYLAND_DISPLAY").expect("the profile sets WAYLAND_DISPLAY");
    let mut child = Command::new("kwin_wayland")
        .args(["--virtual", "--xwayland", "--no-lockscreen", "--socket"])
        .arg(socket)
        .args(["--width", "1920", "--height", "1080", "--output-count", "2"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("kwin_wayland is part of the kwin-session image");
    thread::spawn(move || child.wait());
}

/// The pids of the live `kwin_wayland` processes. A killed one stays a zombie (its parent, the
/// entrypoint's shell, became this test binary by `exec`), so state `Z` does not count.
fn kwin_pids() -> Vec<String> {
    let mut pids = Vec::new();
    for entry in fs::read_dir("/proc").expect("/proc is readable") {
        let path = entry.expect("a /proc entry").path();
        let Ok(stat) = fs::read_to_string(path.join("stat")) else {
            continue;
        };
        // `pid (comm) state ...`: comm may hold spaces and parentheses, so cut at the last `)`.
        let Some((head, tail)) = stat.rsplit_once(')') else {
            continue;
        };
        let alive = tail
            .trim_start()
            .chars()
            .next()
            .is_some_and(|state| state != 'Z');
        if alive && head.ends_with("(kwin_wayland") {
            pids.push(path.file_name().unwrap().to_string_lossy().into_owned());
        }
    }
    pids
}

/// After `kwin_wayland` restarts, the new compositor's script says `Hello` again; the daemon
/// admits it once the former session went silent, under a new epoch, and the old epoch is dead.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_restarted_compositor_reconnects_under_a_new_epoch() {
    if !test_env::require_profile("wayland_restart", &["kwin-wayland"])
        || !test_env::throwaway_shell("wayland_restart")
    {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    // Short test window derives from the shared `LIVENESS_MS` production value.
    let timeouts = Timeouts {
        liveness: TEST_LIVENESS,
        ..Timeouts::default()
    };
    let (client, _service) = serving(timeouts);
    let mut clients = vec![Client::spawn_kind(
        dir.path(),
        Kind::QtWayland,
        Start::Normal,
        "tessera-restart-a",
    )];
    await_hello(&client, dir.path(), &mut clients);
    let former = client.epoch();
    assert_ne!(former, 0);

    // The restart as a crash: SIGKILL (a SIGTERM shutdown of the virtual compositor hung past the
    // deadline), so nothing is cleaned up and the former session just goes silent.
    drop(clients);
    let victims = kwin_pids();
    assert!(!victims.is_empty(), "no kwin_wayland to restart");
    let status = Command::new("kill")
        .arg("-KILL")
        .args(&victims)
        .status()
        .expect("kill is part of the kwin-session image");
    assert!(status.success());
    wait_for("the former kwin_wayland to exit", || {
        kwin_pids().is_empty().then_some(())
    });
    start_replacement_kwin();
    wait_for("the new compositor on the bus", || {
        Command::new("gdbus")
            .args([
                "call",
                "--session",
                "--dest",
                "org.kde.KWin",
                "--object-path",
                "/KWin",
                "--method",
                "org.freedesktop.DBus.Peer.Ping",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .ok()
            .filter(|status| status.success())
    });

    // The new script's load-time `Hello` is refused while the former session is live; a window
    // event retries it after the backoff, so windows are opened until the session is replaced.
    let mut clients = Vec::new();
    wait_for("the restarted compositor's Hello", || {
        if client.is_connected() && client.epoch() > former {
            return Some(());
        }
        clients.push(Client::spawn_kind(
            dir.path(),
            Kind::QtWayland,
            Start::Normal,
            &format!("tessera-restart-{}", clients.len()),
        ));
        thread::sleep(Duration::from_secs(2));
        (client.is_connected() && client.epoch() > former).then_some(())
    });
    let epoch = client.epoch();
    assert!(epoch > former, "reconnect must open a new epoch");

    // The old epoch is dead: nothing stamped with it is applied, and the new one works.
    let stale = submit_focus(
        &mut transport(&client),
        former,
        OperationId::FIRST,
        WindowId::new(1),
    );
    assert!(
        !matches!(&stale, Ok(result) if result.is_applied()),
        "an operation of the former epoch must not apply: {stale:?}"
    );
    client
        .fetch_snapshot()
        .expect("a snapshot from the restarted compositor");
    assert_eq!(client.epoch(), epoch);
}
