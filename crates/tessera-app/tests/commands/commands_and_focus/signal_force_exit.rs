// SPDX-License-Identifier: GPL-3.0-or-later
//! A wedged main loop must not make SIGINT/SIGTERM unkillable: the first
//! signal is queued for a clean shutdown, the second one ends the process.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use tessera_app::platform::SignalSource;

const READY: &str = "signal-source-installed";
const QUEUED: &str = "first-signal-queued";
const CHILD_MARKER: &str = "TESSERA_WEDGED_CHILD";

fn send(child: &Child, signal: &str) {
    let status = Command::new("kill")
        .args([signal, &child.id().to_string()])
        .status()
        .unwrap();
    assert!(status.success());
}

/// Child half: installs the source, never drains it, hangs like a stuck backend.
#[test]
#[ignore = "only runs as the isolated child of `second_signal_terminates_a_wedged_process`"]
fn wedged_main_loop_child() {
    // A bare `--ignored` run must not hang: only the parent sets the marker.
    if std::env::var_os(CHILD_MARKER).is_none() {
        return;
    }
    let _source = SignalSource::install_waking(|| println!("{QUEUED}")).unwrap();
    println!("{READY}");
    loop {
        std::thread::park();
    }
}

#[test]
fn second_signal_terminates_a_wedged_process() {
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args([
            "--ignored",
            "--exact",
            "--nocapture",
            "commands_and_focus::signal_force_exit::wedged_main_loop_child",
        ])
        .env(CHILD_MARKER, "1")
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    while lines.next().unwrap().unwrap() != READY {}

    send(&child, "-TERM");
    // Standard signals do not queue: wait until the first one is handled.
    while lines.next().unwrap().unwrap() != QUEUED {}
    assert!(
        child.try_wait().unwrap().is_none(),
        "first signal must stay graceful"
    );
    send(&child, "-TERM");

    let pid = child.id();
    let (exited, status) = std::sync::mpsc::channel();
    let waiter = std::thread::spawn(move || exited.send(child.wait().unwrap()));
    let status = status.recv_timeout(Duration::from_secs(2)).ok();
    if status.is_none() {
        let _ = Command::new("kill")
            .args(["-KILL", &pid.to_string()])
            .status();
    }
    waiter.join().unwrap().ok();
    let status = status.expect("second SIGTERM did not terminate the wedged process");
    assert_eq!(status.code(), Some(128 + 15));
}
