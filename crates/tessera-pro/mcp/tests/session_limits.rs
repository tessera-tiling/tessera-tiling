// SPDX-License-Identifier: Elastic-2.0
use crate::common;
// A same-user peer must not hold a connection slot without asking for
// anything, and must not drain the budget other connections need.
//
// The deadlines run on tokio's paused clock, so nothing here waits.

use std::time::Duration;

use common::{FakePort, Wire, start_with};
use serde_json::{Value, json};
use tessera_control::Response;
use tessera_core::mcp::{RateLimits, TokenBucket};
use tessera_mcp::policy::{Policy, SharedLimiter, tick};
use tessera_mcp::server::{TesseraServer, Timeouts};
use tokio::io::AsyncWriteExt;

const READ_BURST: usize = RateLimits::STANDARD.read_burst;
const IDLE: Duration = Duration::from_secs(60);

fn timeouts() -> Timeouts {
    Timeouts {
        handshake: Duration::from_secs(10),
        idle: IDLE,
    }
}

fn ceiling() -> SharedLimiter {
    SharedLimiter::new(TokenBucket::global(
        RateLimits::STANDARD,
        tick(tokio::time::Instant::now(), tokio::time::Instant::now()),
    ))
}

async fn wire(limiter: SharedLimiter) -> Wire {
    let port = FakePort::replying(Response::Json(json!({})));
    let server = TesseraServer::new(port, Policy::read_only()).with_shared_limiter(limiter);
    let mut wire = start_with(server, timeouts());
    wire.handshake().await;
    wire
}

/// Lets the server task and its timers run to a standstill.
async fn settle() {
    for _ in 0..16 {
        tokio::task::yield_now().await;
    }
}

#[tokio::test(start_paused = true)]
async fn a_trickle_of_bytes_does_not_keep_a_silent_session_alive() {
    let mut wire = wire(ceiling()).await;
    // One byte a quarter of the idle limit, never a complete request.
    for _ in 0..3 {
        tokio::time::advance(IDLE / 4).await;
        wire.tx.write_all(b" ").await.unwrap();
        settle().await;
        assert!(!wire.task.is_finished(), "still inside the idle limit");
    }
    for _ in 0..3 {
        tokio::time::advance(IDLE / 4).await;
        let _ = wire.tx.write_all(b" ").await;
        settle().await;
    }
    assert!(
        wire.task.is_finished(),
        "the idle limit held although the peer kept sending bytes"
    );
}

#[tokio::test(start_paused = true)]
async fn a_session_that_keeps_asking_stays_alive_and_then_idles_out() {
    let mut wire = wire(ceiling()).await;
    for id in 1..=6_u64 {
        tokio::time::advance(IDLE / 2).await;
        let reply = wire.call(id, "tools/list", json!({})).await;
        assert!(reply["result"]["tools"].is_array(), "{reply}");
        assert!(!wire.task.is_finished(), "a live session was closed");
    }
    tokio::time::advance(IDLE + Duration::from_secs(1)).await;
    settle().await;
    assert!(wire.task.is_finished(), "a silent session was kept");
}

#[tokio::test(start_paused = true)]
async fn ping_is_the_keep_alive_and_counts_as_a_request() {
    let mut wire = wire(ceiling()).await;
    for id in 1..=6_u64 {
        tokio::time::advance(IDLE / 2).await;
        let reply = wire.call(id, "ping", json!({})).await;
        assert!(reply["result"].is_object(), "{reply}");
        assert!(!wire.task.is_finished(), "a pinging session was closed");
    }
    tokio::time::advance(IDLE + Duration::from_secs(1)).await;
    settle().await;
    assert!(wire.task.is_finished(), "a silent session was kept");
}

#[tokio::test(start_paused = true)]
async fn ping_spends_a_read_token_so_it_cannot_flood() {
    let mut wire = wire(ceiling()).await;
    let times = READ_BURST + 5;
    for id in 1..=times {
        wire.send(json!({"jsonrpc": "2.0", "id": id, "method": "ping"}))
            .await;
    }
    let mut refused = 0;
    for _ in 0..times {
        if wire.recv().await["error"]["code"] == -32000 {
            refused += 1;
        }
    }
    assert!(refused >= 5, "pings were free: {refused} refused");
}

#[tokio::test(start_paused = true)]
async fn an_unknown_method_does_not_keep_a_session_alive() {
    let mut wire = wire(ceiling()).await;
    tokio::time::advance(IDLE / 2).await;
    let reply = wire.call(1, "tessera/no-such-method", json!({})).await;
    assert_eq!(reply["error"]["code"], -32601, "{reply}");
    tokio::time::advance(IDLE / 2 + Duration::from_secs(1)).await;
    settle().await;
    assert!(
        wire.task.is_finished(),
        "junk requests held the slot past the idle limit"
    );
}

async fn read_calls(wire: &mut Wire, times: usize) -> Vec<Value> {
    for id in 1..=times {
        wire.send(json!({
            "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": {"name": "get_tiling_state", "arguments": {}},
        }))
        .await;
    }
    let mut replies = Vec::new();
    for _ in 0..times {
        replies.push(wire.recv().await);
    }
    replies
}

fn limited(replies: &[Value]) -> usize {
    replies
        .iter()
        .filter(|reply| {
            reply["result"]["structuredContent"]["code"].as_str() == Some("rate_limited")
        })
        .count()
}

#[tokio::test(start_paused = true)]
async fn one_connection_cannot_drain_what_another_needs() {
    let limiter = ceiling();
    let mut greedy = wire(limiter.clone()).await;
    let spent = read_calls(&mut greedy, READ_BURST + 5).await;
    assert!(limited(&spent) >= 5, "the connection's own bucket held");

    let mut other = wire(limiter).await;
    let replies = read_calls(&mut other, 1).await;
    assert_eq!(
        limited(&replies),
        0,
        "another connection was refused: {replies:?}"
    );
}

#[tokio::test(start_paused = true)]
async fn reconnecting_never_lifts_the_listener_wide_ceiling() {
    let limiter = ceiling();
    let mut served = 0;
    // Each fresh connection has a full bucket of its own; the ceiling is what
    // eventually refuses them all.
    for _ in 0..4 {
        let mut fresh = wire(limiter.clone()).await;
        let replies = read_calls(&mut fresh, READ_BURST).await;
        served += READ_BURST - limited(&replies);
    }
    assert!(
        served < 4 * READ_BURST,
        "four reconnects each got a full budget: {served}"
    );
    let mut late = wire(limiter).await;
    assert_eq!(limited(&read_calls(&mut late, 1).await), 1);
}

fn frozen_clock() -> tokio::time::Instant {
    static AT: std::sync::OnceLock<tokio::time::Instant> = std::sync::OnceLock::new();
    *AT.get_or_init(tokio::time::Instant::now)
}

#[tokio::test(start_paused = true)]
async fn rate_limited_requests_do_not_keep_a_session_alive() {
    // The budget never refills, so everything after the burst is refused.
    let port = FakePort::replying(Response::Json(json!({})));
    let server = TesseraServer::new(port, Policy::read_only()).with_clock(frozen_clock);
    let mut wire = start_with(server, timeouts());
    wire.handshake().await;
    for id in 1..=READ_BURST as u64 + 5 {
        let _ = wire.call(id, "ping", json!({})).await;
    }
    tokio::time::advance(IDLE / 2).await;
    let reply = wire.call(1000, "ping", json!({})).await;
    assert_eq!(reply["error"]["code"], -32000, "{reply}");
    tokio::time::advance(IDLE / 2 + Duration::from_secs(1)).await;
    settle().await;
    assert!(
        wire.task.is_finished(),
        "refused pings held the slot past the idle limit"
    );
}
