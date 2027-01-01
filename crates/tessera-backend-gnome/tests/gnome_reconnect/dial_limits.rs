// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

/// A Shell that stopped answering holds a dial for the limit of one dial.
#[test]
fn a_silent_shell_holds_a_redial_no_longer_than_the_dial_limit() {
    use tessera_backend::link::Redial;
    use tessera_backend::timing::LINK_DIAL_LIMIT;
    use tessera_backend_gnome::client::GnomeIpcClient;
    use tessera_backend_gnome::doubles::fake_shell::Serving;
    use tessera_backend_gnome::error::GnomeIpcError;

    let dir = Dir::new("silent");
    let shell = Serving::start(&dir, |_| {}, |_| None);
    let redialer = Redialer::new(GnomeConnector::new(dir.socket(), UID), VERIFIER);
    let mut client = GnomeIpcClient::new();
    let clock = tessera_backend_test_support::FakeClock::new();
    let begun = Instant::now();
    let redial = redialer.redial(&mut client, &clock);
    let held = begun.elapsed();
    assert_eq!(
        redial,
        Redial::Down {
            detail: GnomeIpcError::Timeout.to_string(),
            retry_in: Duration::ZERO,
        }
    );
    // Room for a loaded machine.
    assert!(
        held < LINK_DIAL_LIMIT * 2,
        "a silent Shell held the tick for {held:?}"
    );
    assert!(!client.is_connected());
    shell.crash();
}

/// The limit of a dial covers the greeting only: a Shell that needs longer for its snapshot is
/// found all the same.
#[test]
fn a_shell_slow_with_its_snapshot_is_found_again() {
    use std::sync::mpsc::{RecvTimeoutError, channel};
    use tessera_backend::timing::{IPC_COMMAND_DEADLINE, LINK_DIAL_LIMIT};
    use tessera_backend_gnome::doubles::fake_shell::{Serving, one_window_page};
    use tessera_backend_gnome::doubles::peer::ack_for_epoch;
    use tessera_backend_gnome::protocol::GnomeCommand;

    let dir = Dir::new("slow");
    let (requested, waiting) = channel();
    let (release, released) = channel();
    let mut epoch = 0;
    let shell = Serving::start(
        &dir,
        |_| {},
        move |command| {
            Some(match command {
                GnomeCommand::Handshake(hello) => {
                    epoch = hello.session_epoch;
                    ack_for_epoch(hello, epoch)
                }
                _ => {
                    requested.send(()).unwrap();
                    released
                        .recv_timeout(IPC_COMMAND_DEADLINE)
                        .expect("the test releases the snapshot");
                    one_window_page(epoch, 10)
                }
            })
        },
    );
    let socket = dir.socket();
    let tick = std::thread::scope(|scope| {
        let (ended, tick) = channel();
        scope.spawn(move || {
            let adapter = GnomeWaylandAdapter::new()
                .with_redial(Redialer::new(GnomeConnector::new(socket, UID), VERIFIER));
            let driver = adapter
                .open_inspection()
                .expect("the unreachable path opens without a probe");
            let _ = ended.send(driver.tick());
        });
        waiting
            .recv_timeout(IPC_COMMAND_DEADLINE)
            .expect("the driver asks for its snapshot");
        let early = tick.recv_timeout(LINK_DIAL_LIMIT * 2);
        release.send(()).expect("the Shell awaits its snapshot");
        assert!(
            matches!(early, Err(RecvTimeoutError::Timeout)),
            "the snapshot read ended before its reply was released: {early:?}"
        );
        tick.recv_timeout(IPC_COMMAND_DEADLINE)
            .expect("the released snapshot completes the tick")
            .unwrap()
    });
    assert_eq!(
        tick.snapshot.as_ref().map(windows),
        Some(vec![10]),
        "the slow Shell was not found: {tick:?}"
    );
    shell.crash();
}

#[test]
fn a_shell_that_greets_but_never_answers_its_snapshot_times_out_and_disconnects() {
    use std::sync::mpsc::channel;
    use tessera_backend::link::Redial;
    use tessera_backend::timing::IPC_COMMAND_DEADLINE;
    use tessera_backend_gnome::client::GnomeIpcClient;
    use tessera_backend_gnome::doubles::fake_shell::Serving;
    use tessera_backend_gnome::doubles::peer::ack_for_epoch;
    use tessera_backend_gnome::error::GnomeIpcError;
    use tessera_backend_gnome::protocol::GnomeCommand;

    let dir = Dir::new("silent-snapshot");
    let (requested, waiting) = channel();
    let shell = Serving::start(
        &dir,
        |_| {},
        move |command| match command {
            GnomeCommand::Handshake(hello) => {
                let epoch = hello.session_epoch;
                Some(ack_for_epoch(hello, epoch))
            }
            GnomeCommand::RequestSnapshotPage { .. } => {
                requested.send(()).unwrap();
                None
            }
            other => panic!("unexpected command: {other:?}"),
        },
    );
    let socket = dir.socket();
    let (snapshot, held, connected) = std::thread::scope(|scope| {
        let (ended, read) = channel();
        scope.spawn(move || {
            let redialer = Redialer::new(GnomeConnector::new(socket, UID), VERIFIER);
            let mut client = GnomeIpcClient::new();
            let clock = tessera_backend_test_support::FakeClock::new();
            assert_eq!(
                redialer.redial(&mut client, &clock),
                Redial::Connected(client.epoch())
            );
            let begun = Instant::now();
            let snapshot = client.fetch_snapshot();
            let _ = ended.send((snapshot, begun.elapsed(), client.is_connected()));
        });
        waiting
            .recv_timeout(SETTLE)
            .expect("the greeted client requests its snapshot");
        let result = read.recv_timeout(SETTLE);
        shell.crash();
        result.expect("the silent snapshot read must finish within the test deadline")
    });
    assert!(
        matches!(snapshot, Err(GnomeIpcError::Timeout)),
        "the silent snapshot must report its timeout: {snapshot:?}"
    );
    assert!(
        held >= IPC_COMMAND_DEADLINE && held < SETTLE,
        "the snapshot must use the command deadline, not the greeting limit: {held:?}"
    );
    assert!(
        !connected,
        "a timed-out snapshot must disconnect the client"
    );
}

/// A Shell that hangs accepts nobody: a dial that finds its queue full fails at once.
#[test]
fn a_full_queue_of_the_shell_does_not_hold_a_redial() {
    use std::os::unix::net::UnixStream;
    use tessera_backend::link::Redial;
    use tessera_backend_gnome::client::GnomeIpcClient;

    let dir = Dir::new("queue");
    let listener = tessera_backend_gnome::doubles::fake_shell::bind(&dir, 0o600);
    rustix::net::listen(&listener, 0).unwrap();
    let _queued = UnixStream::connect(dir.socket()).unwrap();
    let redialer = Redialer::new(GnomeConnector::new(dir.socket(), UID), VERIFIER);
    let mut client = GnomeIpcClient::new();
    let clock = tessera_backend_test_support::FakeClock::new();
    let Redial::Down { detail, .. } = redialer.redial(&mut client, &clock) else {
        panic!("nobody accepts the connection");
    };
    assert!(
        detail.starts_with("cannot reach the extension socket"),
        "{detail}"
    );
}
