// SPDX-License-Identifier: Elastic-2.0
//! Every MCP connection leaves audit records carrying the kernel-reported peer
//! pid (`SO_PEERCRED`): admission, end, eviction, and a refused newcomer. The
//! listener logs on its own thread, so the test reads the shared global capture.
// linux-only: macOS reports no SO_PEERCRED peer pid, so the audit wait times out
use crate::mcp_wire;

use std::time::Duration;

use mcp_wire::{Wire, start_with_options, wait_agents};
use tessera_app_test_support::harness::LogCapture;
use tessera_mcp::policy::Policy;
use tessera_pro::mcp::listener::{LoopOptions, MAX_CONNECTIONS};

#[test]
fn connections_are_audited_with_the_peer_pid() {
    let buffer = LogCapture::global();
    let log = || buffer.text();
    let pid = std::process::id();

    let dir = tempfile::tempdir().unwrap();
    let host = start_with_options(
        dir.path(),
        Policy::read_only(),
        LoopOptions {
            evict_floor: Duration::ZERO,
            ..LoopOptions::default()
        },
    );

    let first = Wire::established(dir.path());
    buffer.wait_until(Duration::from_secs(5), |log| {
        log.contains("tessera::mcp::audit")
            && log.contains("outcome=\"connected\"")
            && log.contains(&format!("pid={pid}"))
    });

    // Fill the remaining slots, then one more: the idlest is evicted.
    let others: Vec<_> = (1..MAX_CONNECTIONS)
        .map(|_| Wire::established(dir.path()))
        .collect();
    wait_agents(&host, MAX_CONNECTIONS);
    let _newcomer = Wire::established(dir.path());
    buffer.wait_until(Duration::from_secs(5), |log| {
        log.contains("outcome=\"evicted\"") && log.contains("idle_ms=")
    });
    drop((first, others));
    buffer.wait_until(Duration::from_secs(5), |log| {
        log.contains("outcome=\"disconnected\"")
    });
    assert!(
        log()
            .lines()
            .all(|line| !line.contains("connected") || line.contains("pid=")),
        "every connection record names the peer pid"
    );

    // Below the idle floor nobody is evictable: the full listener refuses the
    // newcomer, and the refusal is audited with its pid.
    let busy_dir = tempfile::tempdir().unwrap();
    let busy = start_with_options(
        busy_dir.path(),
        Policy::read_only(),
        LoopOptions {
            evict_floor: Duration::from_secs(3600),
            ..LoopOptions::default()
        },
    );
    let admitted: Vec<_> = (0..MAX_CONNECTIONS)
        .map(|_| Wire::established(busy_dir.path()))
        .collect();
    wait_agents(&busy, MAX_CONNECTIONS);
    let _refused = Wire::connect(busy_dir.path());
    buffer.wait_until(Duration::from_secs(5), |log| {
        log.lines().any(|line| {
            line.contains("outcome=\"refused_busy\"") && line.contains(&format!("pid={pid}"))
        })
    });
    assert_eq!(
        busy.agents(),
        MAX_CONNECTIONS,
        "every admitted agent kept its slot"
    );
    drop(admitted);
}
