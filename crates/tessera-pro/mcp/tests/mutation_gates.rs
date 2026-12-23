// SPDX-License-Identifier: Elastic-2.0
use crate::common;
// Gate behaviours that a test written against the constants themselves, or
// against the happy path only, cannot tell apart from a weaker gate.

use std::sync::{Arc, Mutex, OnceLock};

use common::{DeferredPort, FakePort, Wire, only, start};
use serde_json::{Value, json};
use tessera_control::{Request, Response};
use tessera_core::Command;
use tessera_core::mcp::{Mode, RateLimits, TokenBucket};
use tessera_mcp::policy::{Policy, SharedLimiter, SharedPolicy, tick};
use tessera_mcp::server::TesseraServer;
use tessera_mcp::tools::tool;
use tokio::io::AsyncWriteExt;
use tokio::time::Instant;

/// A clock that never moves, so no token is ever refilled.
fn frozen() -> Instant {
    static START: OnceLock<Instant> = OnceLock::new();
    *START.get_or_init(Instant::now)
}

/// Pings until the connection is refused; returns how many were answered.
async fn pings_until_refused(wire: &mut Wire, first_id: u64) -> usize {
    for (answered, id) in (first_id..first_id + 100).enumerate() {
        let reply = wire.call(id, "ping", json!({})).await;
        if reply.get("error").is_some() {
            assert_eq!(reply["error"]["code"], -32000, "{reply}");
            return answered;
        }
    }
    panic!("a connection was never refused");
}

#[tokio::test]
async fn a_refused_connection_does_not_spend_the_listener_wide_ceiling() {
    // The ceiling holds two connections' read budget (2 x 30 pings).
    let ceiling = SharedLimiter::new(TokenBucket::global(
        RateLimits::STANDARD,
        tick(frozen(), frozen()),
    ));
    let connect = |ceiling: SharedLimiter| async move {
        let port = FakePort::replying(Response::Json(json!({})));
        let server = TesseraServer::new(port, Policy::read_only())
            .with_shared_limiter(ceiling)
            .with_clock(frozen);
        let mut wire = start(server);
        wire.handshake().await;
        wire
    };

    let mut greedy = connect(ceiling.clone()).await;
    assert_eq!(pings_until_refused(&mut greedy, 1).await, 30);
    // Thirty more attempts, every one refused by the connection's own budget.
    for id in 100..130 {
        let reply = greedy.call(id, "ping", json!({})).await;
        assert!(reply.get("error").is_some(), "{reply}");
    }

    // The ceiling still holds the second connection's whole budget.
    let mut other = connect(ceiling).await;
    assert_eq!(pings_until_refused(&mut other, 1).await, 30);
}

#[tokio::test]
async fn a_line_over_one_mebibyte_is_dropped_and_one_under_it_is_answered() {
    assert_eq!(tessera_mcp::server::MAX_FRAME_BYTES, 1_048_576);
    let mut wire = start(TesseraServer::new(
        Arc::new(FakePort::default()),
        Policy::read_only(),
    ));
    wire.handshake().await;

    let line = |id: u64, padding: usize| {
        let request = json!({"jsonrpc": "2.0", "id": id, "method": "tessera/does-not-exist",
                             "params": {"junk": "x".repeat(padding)}});
        format!("{request}\n")
    };
    // 1_500_000 bytes is over 1 MiB (1_048_576): never dispatched, answered only with an
    // invalid-request error.
    wire.tx
        .write_all(line(98, 1_500_000).as_bytes())
        .await
        .unwrap();
    // 1_000_000 bytes is under it: answered like any request.
    wire.tx
        .write_all(line(99, 1_000_000).as_bytes())
        .await
        .unwrap();
    let rejected = wire.recv().await;
    assert_eq!(rejected["id"], 98, "{rejected}");
    assert_eq!(rejected["error"]["code"], -32600, "{rejected}");
    let reply = wire.recv().await;
    assert_eq!(
        reply["id"], 99,
        "the line under the limit must be answered after the rejected one: {reply}"
    );
    assert_eq!(reply["error"]["code"], -32601, "{reply}");
}

#[tokio::test]
async fn a_read_tool_revoked_while_the_daemon_answers_is_still_answered() {
    let shared = SharedPolicy::new(only(Mode::ReadOnly, &["list_windows"]));
    let (reply, receiver) = tokio::sync::oneshot::channel();
    let (entered, was_entered) = tokio::sync::oneshot::channel();
    let port = Arc::new(DeferredPort {
        response: Mutex::new(Some(receiver)),
        entered: Mutex::new(Some(entered)),
    });
    let mut wire =
        start(TesseraServer::new(port, Policy::read_only()).with_shared_policy(shared.clone()));
    wire.handshake().await;
    wire.send(json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                     "params": {"name": "list_windows", "arguments": {}}}))
        .await;
    was_entered.await.unwrap();
    shared.set(only(Mode::ReadOnly, &["get_tiling_state"]));
    reply.send(Response::Windows(Vec::new())).unwrap();

    let reply: Value = wire.recv().await;
    // Admitted before the revoke: the answer is delivered; the revoke bars the next call.
    assert_ne!(reply["result"]["isError"], true, "{reply}");
}

#[test]
fn cycle_layout_goes_forward_unless_told_otherwise() {
    let build = |arguments: Value| tool("cycle_layout").expect("registered").build(&arguments);
    assert_eq!(
        build(json!({})),
        Ok(Request::Agent(tessera_control::AgentRequest::Mutate {
            command: Command::CycleLayout { forward: true },
            tool: "cycle_layout",
        }))
    );
    assert_eq!(
        build(json!({"forward": false})),
        Ok(Request::Agent(tessera_control::AgentRequest::Mutate {
            command: Command::CycleLayout { forward: false },
            tool: "cycle_layout",
        }))
    );
    assert_eq!(
        build(json!({"forward": true})),
        Ok(Request::Agent(tessera_control::AgentRequest::Mutate {
            command: Command::CycleLayout { forward: true },
            tool: "cycle_layout",
        }))
    );
}
