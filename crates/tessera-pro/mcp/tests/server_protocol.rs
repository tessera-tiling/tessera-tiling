// SPDX-License-Identifier: Elastic-2.0
use crate::common;
// Wire-level protocol tests: raw JSON-RPC lines over an in-memory duplex.

use std::sync::Arc;
use std::time::Duration;

use common::{FakePort, Wire, start};
use serde_json::{Value, json};
use tessera_mcp::PROTOCOL_VERSION;
use tessera_mcp::policy::{Policy, SharedPolicy};
use tessera_mcp::server::TesseraServer;

fn wire() -> Wire {
    start(TesseraServer::new(
        Arc::new(FakePort::default()),
        Policy::control(),
    ))
}

fn discover_params() -> Value {
    json!({"_meta": {
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": {},
        "io.modelcontextprotocol/clientInfo": {"name": "test", "version": "0"},
    }})
}

fn assert_advertises_skills(capabilities: &Value) {
    assert_eq!(
        capabilities["extensions"]["io.modelcontextprotocol/skills"],
        json!({"directoryRead": true}),
        "{capabilities}"
    );
    assert!(capabilities["tools"].is_object(), "{capabilities}");
    assert!(capabilities["resources"].is_object(), "{capabilities}");
}

#[tokio::test]
async fn discover_advertises_tools_resources_and_the_skills_extension() {
    let mut wire = wire();
    let reply = wire.call(1, "server/discover", discover_params()).await;
    let result = &reply["result"];
    assert_advertises_skills(&result["capabilities"]);
    assert_eq!(result["resultType"], "complete", "{reply}");
    assert_eq!(
        result["_meta"]["io.modelcontextprotocol/serverInfo"]["name"], "tessera",
        "{reply}"
    );
}

#[tokio::test]
async fn legacy_initialize_also_advertises_the_skills_extension() {
    let mut wire = wire();
    let reply = wire
        .call(
            1,
            "initialize",
            json!({"protocolVersion": PROTOCOL_VERSION, "capabilities": {},
                   "clientInfo": {"name": "test", "version": "0"}}),
        )
        .await;
    assert_advertises_skills(&reply["result"]["capabilities"]);
    assert_eq!(reply["result"]["serverInfo"]["name"], "tessera");
}

#[tokio::test]
async fn initialize_with_spec_version_2026_07_28_and_fallback() {
    let mut wire = wire();
    let reply = wire
        .call(
            1,
            "initialize",
            json!({"protocolVersion": "2026-07-28", "capabilities": {},
                   "clientInfo": {"name": "test", "version": "0"}}),
        )
        .await;
    assert_advertises_skills(&reply["result"]["capabilities"]);
    assert_eq!(reply["result"]["serverInfo"]["name"], "tessera");
    assert!(reply["result"]["protocolVersion"].is_string());
}

#[tokio::test]
async fn list_tools_after_initialize_returns_annotations_without_cache_hints() {
    let mut wire = wire();
    wire.call(
        0,
        "initialize",
        json!({"protocolVersion": "2026-07-28", "capabilities": {},
               "clientInfo": {"name": "test", "version": "0"}}),
    )
    .await;
    wire.send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))
        .await;
    let reply = wire.call(2, "tools/list", json!({})).await;
    let result = &reply["result"];
    if let Some(rt) = result.get("resultType").and_then(|v| v.as_str()) {
        assert_eq!(rt, "complete", "{reply}");
    }
    // The cache hints belong to protocol 2026-07-28, which has no `initialize`; a client that
    // initializes is served the older wire shape without them.
    assert!(result.get("ttlMs").is_none(), "{reply}");
    assert!(result.get("cacheScope").is_none(), "{reply}");
    let tools = result["tools"].as_array().expect("tools array");
    assert_eq!(tools.len(), 40);
    for tool in tools {
        let name = tool["name"].as_str().unwrap();
        let annotations = &tool["annotations"];
        assert!(annotations.is_object(), "tool {name} must have annotations");
        assert!(
            annotations["readOnlyHint"].is_boolean(),
            "tool {name} readOnlyHint"
        );
        assert!(
            annotations["destructiveHint"].is_boolean(),
            "tool {name} destructiveHint"
        );
        assert!(
            annotations["idempotentHint"].is_boolean(),
            "tool {name} idempotentHint"
        );
        assert_eq!(
            annotations["openWorldHint"], false,
            "tool {name} openWorldHint"
        );
    }
}

#[tokio::test]
async fn malformed_tool_calls_are_rejected_without_disrupting_the_connection() {
    let port = FakePort::replying(tessera_control::Response::Json(json!([])));
    let mut wire = start(TesseraServer::new(port.clone(), Policy::read_only()));
    wire.handshake().await;

    for (id, arguments) in [(1, Value::Null), (2, json!([]))] {
        let params = json!({"name": "list_outputs", "arguments": arguments});
        let reply = wire.call(id, "tools/call", params).await;
        assert_eq!(reply["id"], id, "{reply}");
        assert_eq!(reply["error"]["code"], -32602, "{reply}");
        assert!(port.requests.lock().unwrap().is_empty());
    }

    let reply = wire
        .call(3, "tools/call", json!({"name": "list_outputs"}))
        .await;
    assert_eq!(reply["id"], 3, "{reply}");
    assert_eq!(
        reply["result"]["structuredContent"],
        json!({"value": []}),
        "{reply}"
    );
    assert_eq!(
        port.tools.lock().unwrap().as_slice(),
        &[Some("list_outputs")]
    );
}

#[tokio::test]
async fn unknown_method_is_method_not_found() {
    let mut wire = wire();
    wire.handshake().await;
    let reply = wire.call(2, "tessera/does-not-exist", json!({})).await;
    assert_eq!(reply["error"]["code"], -32601, "{reply}");
}

#[tokio::test]
async fn closing_the_transport_ends_serve() {
    let Wire { tx, rx, task } = wire();
    drop(tx);
    drop(rx);
    tokio::time::timeout(Duration::from_secs(5), task)
        .await
        .expect("serve returns after EOF")
        .unwrap();
}

const TOOLS_CHANGED: &str = "notifications/tools/list_changed";

fn control_only(names: &[&str]) -> Policy {
    crate::common::only(tessera_core::mcp::Mode::Control, names)
}

/// An agent reads the tool list once, so it has to be told when the user allows another tool;
/// the same list saved again tells nothing.
#[tokio::test]
async fn an_initialized_agent_is_told_when_the_offered_tools_change() {
    let policy = SharedPolicy::new(control_only(&["list_windows"]));
    let server = TesseraServer::new(Arc::new(FakePort::default()), Policy::control())
        .with_shared_policy(policy.clone());
    let mut wire = start(server);
    let opened = wire
        .call(
            0,
            "initialize",
            json!({"protocolVersion": PROTOCOL_VERSION, "capabilities": {},
                   "clientInfo": {"name": "test", "version": "0"}}),
        )
        .await;
    assert_eq!(
        opened["result"]["capabilities"]["tools"]["listChanged"], true,
        "{opened}"
    );
    wire.send(json!({"jsonrpc": "2.0", "method": "notifications/initialized"}))
        .await;
    // The answer proves that the notification before it was handled.
    wire.call(1, "ping", json!({})).await;

    policy.set(control_only(&["list_windows"]));
    // Nothing came before this answer.
    assert_eq!(wire.call(2, "ping", json!({})).await["id"], 2);

    policy.set(control_only(&["list_windows", "select_layout"]));
    wire.expect_tools_changed().await;
    let listed = wire.call(3, "tools/list", json!({})).await;
    let names: Vec<_> = listed["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|tool| tool["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"select_layout"), "{names:?}");
}

/// Protocol 2026-07-28 has no `initialize`: the client asks for the notices with a request that
/// stays open.
#[tokio::test]
async fn a_listening_agent_is_told_when_the_offered_tools_change() {
    let policy = SharedPolicy::new(control_only(&["list_windows"]));
    let server = TesseraServer::new(Arc::new(FakePort::default()), Policy::control())
        .with_shared_policy(policy.clone());
    let mut wire = start(server);
    let mut params = discover_params();
    params["notifications"] = json!({"toolsListChanged": true});
    let acknowledged = wire.call(7, "subscriptions/listen", params).await;
    assert_eq!(
        acknowledged["method"], "notifications/subscriptions/acknowledged",
        "{acknowledged}"
    );
    assert_eq!(
        acknowledged["params"]["notifications"]["toolsListChanged"], true,
        "{acknowledged}"
    );
    // The answer proves that the listener runs.
    wire.call(8, "tools/list", discover_params()).await;

    policy.set(control_only(&["list_windows"]));
    let answer = wire.call(9, "tools/list", discover_params()).await;
    assert_eq!(answer["id"], 9, "{answer}");

    policy.set(Policy::control());
    let notice = wire.recv().await;
    assert_eq!(notice["method"], TOOLS_CHANGED, "{notice}");
    assert_eq!(
        notice["params"]["_meta"]["io.modelcontextprotocol/subscriptionId"], 7,
        "{notice}"
    );
}

/// An undo that left a change of the user says so, whatever its outcome; the schema knows the field.
#[tokio::test]
async fn an_undo_in_part_says_so_in_the_answer() {
    use tessera_control::{Response, StateView};
    use tessera_core::mcp::{Basis, Outcome, UnconfirmedReason};
    let schema = (tessera_mcp::tools::tool("restore_last_arrangement")
        .unwrap()
        .output_schema)()
    .to_string();
    let named = schema.matches("\"undone_in_part\":").count();
    assert_eq!(named, 3, "{schema}");
    let state = || StateView::new(&tessera_core::model::Session::default());
    let timeout = Outcome::Unconfirmed {
        reason: UnconfirmedReason::Timeout,
        windows: vec![],
        detail: None,
    };
    let confirmed = Outcome::Confirmed {
        basis: Basis::Backend,
    };
    for (answer, name, in_part) in [
        (
            Response::UndoneInPart(confirmed.clone(), state()),
            "confirmed",
            json!(true),
        ),
        (
            Response::UndoneInPart(Outcome::NoChange, state()),
            "no_change",
            json!(true),
        ),
        (
            Response::UndoneInPart(timeout, state()),
            "unconfirmed",
            json!(true),
        ),
        (
            Response::Mutation(confirmed, state()),
            "confirmed",
            Value::Null,
        ),
    ] {
        let mut wire = start(TesseraServer::new(
            FakePort::replying(answer),
            Policy::control(),
        ));
        wire.handshake().await;
        let reply = wire
            .call(1, "tools/call", json!({"name": "restore_last_arrangement"}))
            .await;
        let body = &reply["result"]["structuredContent"];
        assert_eq!(body["outcome"], name, "{reply}");
        assert_eq!(body["undone_in_part"], in_part, "{reply}");
        assert!(body["state"].is_object(), "{reply}");
    }
}

#[tokio::test]
async fn agent_log_identifies_each_protocol_before_recording() {
    for (legacy, listen) in [(true, false), (false, true), (false, false)] {
        let log = tessera_mcp::agent_log::AgentLog::default();
        let server = TesseraServer::new(
            FakePort::replying(tessera_control::Response::Unavailable),
            Policy::control(),
        )
        .with_log(&log);
        let mut wire = start(server);
        let mut params = discover_params();
        if legacy {
            wire.handshake().await;
            params = json!({});
        } else if listen {
            let mut subscription = params.clone();
            subscription["notifications"] = json!({"toolsListChanged":true});
            let ack = wire.call(7, "subscriptions/listen", subscription).await;
            assert_eq!(ack["method"], "notifications/subscriptions/acknowledged");
        }
        params["name"] = json!("restore_last_arrangement");
        params["arguments"] = json!({});
        let reply = wire.call(8, "tools/call", params).await;
        let view = log.snapshot();
        assert_eq!(view.joins, 1, "{reply}");
        assert!(view.agents[0].connected);
        assert_eq!(view.actions[0].agent, "test");
        assert_eq!(
            view.actions[0].result,
            tessera_core::mcp::activity::ActionResult::Unconfirmed
        );
    }
}
