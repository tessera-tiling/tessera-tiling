// SPDX-License-Identifier: Elastic-2.0
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tessera_mcp::policy::Policy;
use tessera_pro::mcp::listener::{LoopOptions, QUEUE_CAPACITY};

use super::frozen_clock;
use super::mcp_wire::{Wire, start_with_options};

/// Each connection has a budget of its own, but the listener keeps a ceiling
/// across connections: an agent that closes and reconnects cannot keep
/// refilling its budget past it.
#[test]
fn reconnecting_agents_share_a_listener_wide_ceiling() {
    let dir = tempfile::tempdir().unwrap();
    // The clock is frozen: the buckets refill with wall time, so under a
    // starved host the ceiling would refill between the connections and this
    // would prove nothing about the ceiling itself.
    let _host = start_with_options(
        dir.path(),
        Policy::control(),
        LoopOptions {
            clock: frozen_clock,
            ..LoopOptions::default()
        },
    );
    // Invalid arguments spend a mutation token without reaching the daemon.
    let spend = |wire: &mut Wire, id: u64| {
        wire.send(json!({"jsonrpc":"2.0","id":id,"method":"tools/call",
            "params":{"name":tessera_mcp::tools::TOOL_SET_MAIN_RATIO,"arguments":{"ratio":0.99}}}));
        wire.recv()["result"]["structuredContent"]["code"].clone()
    };

    let burst = tessera_core::mcp::RateLimits::STANDARD.mutate_burst;
    let mut first = Wire::connect(dir.path());
    first.handshake();
    let codes: Vec<_> = (2..=2 + burst as u64)
        .map(|id| spend(&mut first, id))
        .collect();
    assert_eq!(
        codes[burst],
        serde_json::to_value(tessera_core::mcp::RejectCode::RateLimited).unwrap(),
        "the connection's burst of {burst} is spent: {codes:?}"
    );
    drop(first);

    // A fresh connection has a fresh budget of its own: it is not starved by the
    // first one, up to the ceiling of two connections' worth.
    let mut second = Wire::connect(dir.path());
    second.handshake();
    let rate_limited = serde_json::to_value(tessera_core::mcp::RejectCode::RateLimited).unwrap();
    let codes: Vec<_> = (2..2 + burst as u64)
        .map(|id| spend(&mut second, id))
        .collect();
    assert!(
        codes.iter().all(|code| code != &rate_limited),
        "the second connection was refused inside the ceiling: {codes:?}"
    );
    drop(second);

    // The ceiling is spent: a third connection is refused although its own
    // bucket is full.
    let mut third = Wire::connect(dir.path());
    third.handshake();
    let limited = (2..=4)
        .map(|id| spend(&mut third, id))
        .filter(|code| code == &rate_limited)
        .count();
    assert!(
        limited >= 2,
        "the listener-wide ceiling did not hold: {limited}/3 limited"
    );
}

/// Asserts one reply: a refused call answers `rate_limited`; an admitted call is
/// queued, so it is answered later and is never refused or `busy`.
fn assert_outcome(reply: &Value, refused: bool) {
    if refused {
        assert_eq!(
            reply["result"]["structuredContent"]["code"],
            serde_json::to_value(tessera_core::mcp::RejectCode::RateLimited).unwrap(),
            "{reply}"
        );
    } else {
        assert_ne!(
            reply["result"]["structuredContent"]["code"],
            serde_json::to_value(tessera_core::mcp::RejectCode::RateLimited).unwrap(),
            "{reply}"
        );
        assert_ne!(
            reply["result"]["structuredContent"]["code"],
            serde_json::to_value(tessera_core::mcp::RejectCode::Busy).unwrap(),
            "{reply}"
        );
    }
}

/// Two agents bursting at once, before the tick drains anything. With the clock
/// frozen, each connection's own budget admits exactly its burst and refuses the
/// rest with `rate_limited`, and the admitted calls fill the queue to exactly
/// its capacity. Replies are matched by request id, not arrival order.
///
/// Synchronized with a ready channel and a `tokio::sync::broadcast` release, so
/// both agents fire their bursts together, after both handshakes are done.
#[test]
fn two_simultaneous_bursts_are_rate_limited_not_busy() {
    use std::collections::HashMap;
    use tessera_core::mcp::RateLimits;

    const READ_BURST: usize = RateLimits::STANDARD.read_burst;
    const MUTATE_BURST: usize = RateLimits::STANDARD.mutate_burst;

    let dir = tempfile::tempdir().unwrap();
    let host = start_with_options(
        dir.path(),
        Policy::control(),
        LoopOptions {
            clock: frozen_clock,
            ..LoopOptions::default()
        },
    );
    let extra = 5;
    let num_agents = 2;
    // Each agent reports ready once its handshake is done. If one fails first,
    // its sender drops and `recv` below fails instead of waiting forever.
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<()>();
    let (release_tx, _) = tokio::sync::broadcast::channel::<()>(num_agents);

    let workers: Vec<_> = (0..num_agents)
        .map(|agent_idx| {
            let ready = ready_tx.clone();
            let mut release_rx = release_tx.subscribe();
            let socket_dir = dir.path().to_path_buf();
            std::thread::Builder::new()
                .name(format!("mcp-burst-agent-{agent_idx}"))
                .spawn(move || {
                    let mut wire = Wire::connect_with_timeout(&socket_dir, Duration::from_secs(30));
                    wire.handshake();
                    ready.send(()).ok();
                    drop(ready);

                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .unwrap();
                    rt.block_on(async {
                        release_rx.recv().await.unwrap();
                    });

                    for id in 0..READ_BURST + extra {
                        wire.send(json!({"jsonrpc":"2.0","id":100 + id,"method":"tools/call",
                            "params":{"name":tessera_mcp::tools::TOOL_LIST_WINDOWS,"arguments":{}}}));
                    }
                    for id in 0..MUTATE_BURST + extra {
                        wire.send(json!({"jsonrpc":"2.0","id":200 + id,"method":"tools/call",
                            "params":{"name":tessera_mcp::tools::TOOL_SET_TILING,"arguments":{"enabled":true}}}));
                    }

                    let mut replies = HashMap::new();
                    for _ in 0..(READ_BURST + extra) + (MUTATE_BURST + extra) {
                        let reply = wire.recv();
                        replies.insert(reply["id"].as_u64().unwrap(), reply);
                    }
                    replies
                })
                .unwrap()
        })
        .collect();

    drop(ready_tx);
    for _ in 0..num_agents {
        ready_rx
            .recv()
            .expect("a peer failed its handshake before the burst");
    }
    release_tx.send(()).unwrap();

    for worker in workers {
        let replies = worker.join().unwrap();
        for id in 0..READ_BURST + extra {
            assert_outcome(&replies[&(100 + id as u64)], id >= READ_BURST);
        }
        for id in 0..MUTATE_BURST + extra {
            assert_outcome(&replies[&(200 + id as u64)], id >= MUTATE_BURST);
        }
    }
    let mut queued = 0;
    let deadline = Instant::now() + Duration::from_secs(10);
    while queued < QUEUE_CAPACITY && Instant::now() < deadline {
        queued += host.requests().try_iter().count();
        std::thread::yield_now();
    }
    assert_eq!(
        queued, QUEUE_CAPACITY,
        "every call the ceiling let through reached the queue"
    );
}
