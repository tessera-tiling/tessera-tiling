// SPDX-License-Identifier: Elastic-2.0
#[cfg(unix)]
use std::io::Read;
use std::io::{BufRead, Write};
use std::time::{Duration, Instant};

use serde_json::json;
use tessera_mcp::policy::Policy;
use tessera_mcp::server::Timeouts;
use tessera_pro::mcp::listener::{LoopOptions, MAX_CONNECTIONS};

use super::mcp_wire::{Wire, start_with_options, wait_agents};
use super::ticking_clock;
use tessera_mcp::PROTOCOL_VERSION;

/// At `MAX_CONNECTIONS` a newcomer is served and the most idle admitted agent
/// is the one that leaves; the agents that asked for something more recently
/// keep their slot. Refusing the newcomer let a single `ping` loop starve
/// every legitimate agent.
#[test]
fn the_newcomer_beyond_the_cap_evicts_the_most_idle_connection() {
    let dir = tempfile::tempdir().unwrap();
    let host = start_with_options(
        dir.path(),
        Policy::read_only(),
        LoopOptions {
            evict_floor: Duration::ZERO,
            clock: ticking_clock,
            ..LoopOptions::default()
        },
    );
    let mut wires: Vec<_> = (0..MAX_CONNECTIONS)
        .map(|_| Wire::connect(dir.path()))
        .collect();
    for wire in &mut wires {
        wire.handshake();
    }
    wait_agents(&host, MAX_CONNECTIONS);
    // The first connection asked last of all but the others asked after it.
    for (id, wire) in wires.iter_mut().enumerate().skip(1) {
        assert!(!wire.tool_names(10 + id as u64).is_empty());
    }

    let mut newcomer = Wire::connect(dir.path());
    newcomer.handshake();
    assert!(!newcomer.tool_names(2).is_empty());

    let mut line = String::new();
    let evicted = wires[0].reader.read_line(&mut line);
    assert!(
        matches!(evicted, Ok(0) | Err(_)) && line.is_empty(),
        "the most idle connection was closed: {evicted:?} {line:?}"
    );
    for (id, wire) in wires.iter_mut().enumerate().skip(1) {
        assert!(
            !wire.tool_names(20 + id as u64).is_empty(),
            "connection {id} kept its slot"
        );
    }
    assert_eq!(host.agents(), MAX_CONNECTIONS);
}

/// Idleness is read from the injected clock: advancing it past the floor makes
/// the first connection evictable with no real wait, while a real-time read
/// would see every peer as just active and refuse the newcomer.
#[test]
fn eviction_idleness_follows_the_injected_clock() {
    use std::sync::atomic::{AtomicU64, Ordering};
    static BASE: std::sync::LazyLock<tokio::time::Instant> =
        std::sync::LazyLock::new(tokio::time::Instant::now);
    static SKEW_SECS: AtomicU64 = AtomicU64::new(0);
    fn manual_clock() -> tokio::time::Instant {
        *BASE + Duration::from_secs(SKEW_SECS.load(Ordering::SeqCst))
    }
    let dir = tempfile::tempdir().unwrap();
    let host = start_with_options(
        dir.path(),
        Policy::read_only(),
        LoopOptions {
            evict_floor: Duration::from_secs(60),
            clock: manual_clock,
            ..LoopOptions::default()
        },
    );
    let mut wires: Vec<_> = (0..MAX_CONNECTIONS)
        .map(|_| Wire::connect(dir.path()))
        .collect();
    for wire in &mut wires {
        wire.handshake();
    }
    wait_agents(&host, MAX_CONNECTIONS);
    SKEW_SECS.store(100, Ordering::SeqCst);
    for (id, wire) in wires.iter_mut().enumerate().skip(1) {
        assert!(!wire.tool_names(10 + id as u64).is_empty());
    }

    let mut newcomer = Wire::connect(dir.path());
    newcomer.handshake();
    assert!(!newcomer.tool_names(2).is_empty());

    let mut line = String::new();
    let evicted = wires[0].reader.read_line(&mut line);
    assert!(
        matches!(evicted, Ok(0) | Err(_)) && line.is_empty(),
        "the connection idle on the injected clock was closed: {evicted:?} {line:?}"
    );
    for (id, wire) in wires.iter_mut().enumerate().skip(1) {
        assert!(
            !wire.tool_names(20 + id as u64).is_empty(),
            "connection {id} kept its slot"
        );
    }
}

/// A peer that just talked is not evictable: below the idle floor the full
/// listener refuses the newcomer and every admitted agent keeps its slot.
#[test]
fn a_newcomer_is_refused_when_no_connection_exceeds_the_idle_floor() {
    assert_eq!(MAX_CONNECTIONS, 4);
    let dir = tempfile::tempdir().unwrap();
    let host = start_with_options(
        dir.path(),
        Policy::read_only(),
        LoopOptions {
            evict_floor: Duration::from_secs(3600),
            ..LoopOptions::default()
        },
    );
    let mut wires: Vec<_> = (0..MAX_CONNECTIONS)
        .map(|_| Wire::connect(dir.path()))
        .collect();
    for (id, wire) in wires.iter_mut().enumerate() {
        wire.handshake();
        assert!(!wire.tool_names(10 + id as u64).is_empty());
    }
    wait_agents(&host, MAX_CONNECTIONS);

    let mut newcomer = Wire::connect(dir.path());
    // The refusal may close the socket before this write: both outcomes count.
    let _ = writeln!(
        newcomer.writer,
        "{}",
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{
            "protocolVersion":PROTOCOL_VERSION,"capabilities":{},
            "clientInfo":{"name":"test","version":"0"}}})
    );
    let mut line = String::new();
    let refused = newcomer.reader.read_line(&mut line);
    assert!(
        matches!(refused, Ok(0) | Err(_)) && line.is_empty(),
        "the newcomer was refused: {refused:?} {line:?}"
    );
    for (id, wire) in wires.iter_mut().enumerate() {
        assert!(
            !wire.tool_names(20 + id as u64).is_empty(),
            "connection {id} kept its slot"
        );
    }
    assert_eq!(host.agents(), MAX_CONNECTIONS);
}

/// Four peers that handshake and then only trickle bytes (never a request)
/// used to hold every slot for as long as they kept sending. The idle limit is
/// absolute for a session that asks for nothing, so the slots come back and a
/// fifth agent is served.
#[test]
fn trickling_peers_do_not_hold_every_slot() {
    let dir = tempfile::tempdir().unwrap();
    let host = start_with_options(
        dir.path(),
        Policy::read_only(),
        LoopOptions {
            timeouts: Timeouts {
                handshake: Duration::from_secs(5),
                idle: Duration::from_millis(150),
            },
            ..LoopOptions::default()
        },
    );
    // The peers are established side by side: one after another, the first
    // one's idle deadline could pass before the last one is even accepted, and
    // the fleet would never hold every slot at once.
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<()>();
    let (peers, stops): (Vec<_>, Vec<_>) = (0..MAX_CONNECTIONS)
        .map(|_| {
            let ready = ready_tx.clone();
            let (stop_tx, stop_rx) = std::sync::mpsc::channel::<()>();
            let socket_dir = dir.path().to_path_buf();
            let peer = std::thread::spawn(move || {
                let mut wire = Wire::connect(&socket_dir);
                wire.handshake();
                ready.send(()).ok();
                // The bytes never stop: the idle limit must not follow them.
                // Dropping the sender is the stop signal.
                while let Err(std::sync::mpsc::RecvTimeoutError::Timeout) =
                    stop_rx.recv_timeout(Duration::from_millis(25))
                {
                    let _ = wire.writer.write_all(b" ");
                }
            });
            (peer, stop_tx)
        })
        .unzip();
    drop(ready_tx);
    // The fleet holds every slot only until the first peer's idle deadline, so
    // the count is sampled while the peers come up rather than waited for at
    // a single instant.
    let mut ready = 0;
    let mut peak = 0;
    let setup = Instant::now() + Duration::from_secs(10);
    while ready < MAX_CONNECTIONS {
        assert!(
            Instant::now() < setup,
            "a peer failed its handshake before the burst"
        );
        match ready_rx.recv_timeout(Duration::from_millis(1)) {
            Ok(()) => ready += 1,
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                panic!("a peer failed its handshake before the burst")
            }
        }
        peak = peak.max(host.agents());
    }
    assert_eq!(peak, MAX_CONNECTIONS, "the fleet held every slot at once");

    // Well past the idle limit, every squatter keeps sending a byte.
    wait_agents(&host, 0);
    drop(stops);
    for peer in peers {
        peer.join().unwrap();
    }

    let mut agent = Wire::connect(dir.path());
    agent.handshake();
    assert!(!agent.tool_names(2).is_empty());
}

/// A refused newcomer is a socket whose peer already closed it; macOS answers
/// EINVAL to the timeout `setsockopt` there, which must not abort the client
/// before it reads the closure.
#[test]
#[cfg(unix)]
fn a_client_over_a_socket_the_peer_already_closed_reads_the_closure() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("closed.sock");
    let listener = std::os::unix::net::UnixListener::bind(&path).unwrap();
    let stream = std::os::unix::net::UnixStream::connect(&path).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    drop(listener.accept().unwrap());
    // A blocking read answers `Ok(0)` the moment the peer closes: no polling.
    assert!(matches!((&stream).read(&mut [0; 1]), Ok(0)));

    let mut wire = Wire::over(stream, Duration::from_secs(10));
    let mut line = String::new();
    assert!(
        matches!(wire.reader.read_line(&mut line), Ok(0)),
        "{line:?}"
    );
}

#[test]
fn agent_log_idle_return_and_policy_denial() {
    use tessera_core::mcp::activity::ActionResult;
    let dir = tempfile::tempdir().unwrap();
    let mut opts = LoopOptions::default();
    assert_eq!(opts.timeouts.idle, Duration::from_secs(600));
    opts.timeouts.idle = Duration::from_millis(500);
    let host = start_with_options(
        dir.path(),
        Policy {
            allow: Some(Default::default()),
            ..Policy::read_only()
        },
        opts,
    );
    let mut peer = Wire::established(dir.path());
    peer.call(2, "tools/call", json!({"name":"unknown","arguments":{}}));
    peer.call(
        3,
        "tools/call",
        json!({"name":"focus_window","arguments":{}}),
    );
    peer.call(4, "resources/read", json!({"uri":"tessera://unknown"}));
    let view = host.activity();
    assert_eq!(view.actions.len(), 1);
    assert_eq!(view.actions[0].result, ActionResult::Refused);
    assert_eq!(view.actions[0].agent, "test");

    peer.call(
        5,
        "resources/read",
        json!({"uri":"tessera://session/state"}),
    );
    let reads = host.activity();
    assert_eq!(reads.actions.len(), 2);
    assert_eq!(reads.actions[0].permission, "get_tiling_state");
    wait_agents(&host, 0);
    assert!(!host.activity().agents[0].connected);
    let mut back = Wire::established(dir.path());
    back.call(2, "ping", json!({}));
    let view = host.activity();
    assert_eq!(view.agents.len(), 1);
    assert!(view.agents[0].connected);
}
