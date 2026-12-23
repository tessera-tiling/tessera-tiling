// SPDX-License-Identifier: Elastic-2.0
use crate::common;
// Every `tools/call` that reaches dispatch spends a token before the verdict,
// so a client cannot probe tool names or the policy without limit. The
// verdicts themselves (codes, messages) are unchanged while the bucket lasts.

use std::sync::Arc;

use common::{FakePort, Wire, sample_arguments, start};
use serde_json::{Value, json};
use tessera_control::Response;
use tessera_core::mcp::RateLimits;
use tessera_mcp::policy::Policy;
use tessera_mcp::server::TesseraServer;

const READ_BURST: usize = RateLimits::STANDARD.read_burst;
const MUTATE_BURST: usize = RateLimits::STANDARD.mutate_burst;

async fn wire_with(policy: Policy) -> Wire {
    let port: Arc<FakePort> = FakePort::replying(Response::Json(json!({})));
    let mut wire = start(TesseraServer::new(port, policy));
    wire.handshake().await;
    wire
}

/// Written back to back, far inside one refill interval of the limiter; the
/// burst is a multiple of the constant, never a time budget.
async fn tools_call(wire: &mut Wire, name: &str, arguments: Value, times: usize) -> Vec<Value> {
    for id in 1..=times {
        wire.send(json!({
            "jsonrpc": "2.0", "id": id, "method": "tools/call",
            "params": {"name": name, "arguments": arguments},
        }))
        .await;
    }
    let mut replies = Vec::new();
    for _ in 0..times {
        replies.push(wire.recv().await);
    }
    replies
}

/// The tool vocabulary code of a refusal, whether it came as a tool result or as
/// a JSON-RPC error.
fn code(reply: &Value) -> Option<&str> {
    reply["result"]["structuredContent"]["code"]
        .as_str()
        .or_else(|| reply["error"]["data"]["code"].as_str())
}

fn count(replies: &[Value], wanted: &str) -> usize {
    replies
        .iter()
        .filter(|reply| code(reply) == Some(wanted))
        .count()
}

#[tokio::test]
async fn unknown_tool_probes_spend_the_read_budget() {
    let mut wire = wire_with(Policy::read_only()).await;
    let replies = tools_call(&mut wire, "no_such_tool", json!({}), 3 * READ_BURST).await;

    let unknown = replies
        .iter()
        .filter(|reply| reply["error"]["message"] == "unknown tool `no_such_tool`")
        .count();
    assert!(
        unknown >= READ_BURST,
        "inside the burst the verdict is unchanged: {unknown} of {}",
        replies.len()
    );
    assert!(
        count(&replies, "rate_limited") > 0,
        "{} unknown-tool probes in a burst were never rate limited",
        replies.len()
    );
}

#[tokio::test]
async fn policy_denied_mutations_spend_the_mutate_budget() {
    let mut wire = wire_with(Policy::read_only()).await;
    let replies = tools_call(
        &mut wire,
        "select_layout",
        sample_arguments("select_layout"),
        3 * MUTATE_BURST,
    )
    .await;

    assert!(
        count(&replies, "policy_denied") >= MUTATE_BURST,
        "inside the burst the verdict is unchanged: {replies:#?}"
    );
    assert!(
        count(&replies, "rate_limited") > 0,
        "{} denied mutations in a burst were never rate limited",
        replies.len()
    );
}

/// A tool the allow-list closes is a denial like any other: it spends too.
#[tokio::test]
async fn allow_list_denied_reads_spend_the_read_budget() {
    let policy = Policy {
        allow: Some(std::collections::BTreeSet::new()),
        ..Policy::read_only()
    };
    let mut wire = wire_with(policy).await;
    let replies = tools_call(&mut wire, "get_tiling_state", json!({}), 3 * READ_BURST).await;

    assert!(
        count(&replies, "policy_denied") >= READ_BURST,
        "{replies:#?}"
    );
    assert!(
        count(&replies, "rate_limited") > 0,
        "{} denied reads in a burst were never rate limited",
        replies.len()
    );
}

/// `tools/list` and `resources/list` are requests like any other: a peer that
/// spams them is rate limited, never answered without limit.
async fn listings(wire: &mut Wire, method: &str, times: usize) -> Vec<Value> {
    for id in 1..=times {
        wire.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": {}}))
            .await;
    }
    let mut replies = Vec::new();
    for _ in 0..times {
        replies.push(wire.recv().await);
    }
    replies
}

#[tokio::test]
async fn tools_list_spends_the_read_budget() {
    let mut wire = wire_with(Policy::read_only()).await;
    let replies = listings(&mut wire, "tools/list", 3 * READ_BURST).await;
    assert!(
        replies
            .iter()
            .filter(|reply| reply["result"]["tools"].is_array())
            .count()
            >= READ_BURST,
        "inside the burst the listing is unchanged"
    );
    assert!(
        count(&replies, "rate_limited") > 0,
        "{} tools/list requests in a burst were never rate limited",
        replies.len()
    );
}

#[tokio::test]
async fn resources_list_spends_the_read_budget() {
    let mut wire = wire_with(Policy::read_only()).await;
    let replies = listings(&mut wire, "resources/list", 3 * READ_BURST).await;
    assert!(
        replies
            .iter()
            .filter(|reply| reply["result"]["resources"].is_array())
            .count()
            >= READ_BURST,
        "inside the burst the listing is unchanged"
    );
    assert!(
        count(&replies, "rate_limited") > 0,
        "{} resources/list requests in a burst were never rate limited",
        replies.len()
    );
}
