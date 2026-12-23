// SPDX-License-Identifier: Elastic-2.0
use crate::common;
// Policy, rate limiting and the `tools/*` handlers' ordering.

use common::{FakePort, Wire, start};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::sync::Arc;
use tessera_control::Request;
use tessera_core::mcp::{Mode, ToolClass};
use tessera_mcp::policy::{Policy, SharedPolicy};
use tessera_mcp::server::TesseraServer;
use tessera_mcp::tools::{registry, tool};

fn names(list: &Value) -> Vec<String> {
    list["result"]["tools"]
        .as_array()
        .unwrap_or_else(|| panic!("{list}"))
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_owned())
        .collect()
}

async fn wire_with(policy: Policy) -> (Wire, Arc<FakePort>) {
    let port = Arc::new(FakePort::default());
    let mut wire = start(TesseraServer::new(port.clone(), policy));
    wire.handshake().await;
    (wire, port)
}

#[tokio::test]
async fn read_only_hides_and_denies_mutating_tools() {
    let (mut wire, port) = wire_with(Policy::read_only()).await;
    let listed = names(&wire.call(1, "tools/list", json!({})).await);
    assert!(!listed.is_empty());
    for name in &listed {
        assert_eq!(tool(name).unwrap().class, ToolClass::Read, "{name}");
    }
    let reply = wire
        .call(
            2,
            "tools/call",
            json!({"name": "focus_main", "arguments": {}}),
        )
        .await;
    assert_eq!(reply["result"]["isError"], true, "{reply}");
    assert_eq!(
        reply["result"]["structuredContent"],
        json!({"outcome": "rejected", "code": "policy_denied", "detail": null}),
        "{reply}"
    );
    assert!(
        port.requests.lock().unwrap().is_empty(),
        "nothing reached the daemon"
    );
}

/// A permission revoked while the session lives is refused at the next call:
/// the policy is read per call, not captured when the connection opened.
#[tokio::test]
async fn a_mutation_after_a_mid_session_revoke_is_refused() {
    let shared = SharedPolicy::new(Policy::control());
    let port = Arc::new(FakePort::default());
    let mut wire = start(
        TesseraServer::new(port.clone(), Policy::control()).with_shared_policy(shared.clone()),
    );
    wire.handshake().await;
    let call = json!({"name": "focus_main", "arguments": {}});
    let allowed = wire.call(1, "tools/call", call.clone()).await;
    assert_ne!(
        allowed["result"]["structuredContent"]["code"], "policy_denied",
        "{allowed}"
    );
    assert_eq!(port.requests.lock().unwrap().len(), 1);
    // The admitted tool reaches the port; a port cannot fail open by dropping it.
    assert_eq!(*port.tools.lock().unwrap(), [Some("focus_main")]);

    shared.set(Policy::read_only());
    wire.expect_tools_changed().await;
    let refused = wire.call(2, "tools/call", call).await;
    assert_eq!(
        refused["result"]["structuredContent"],
        json!({"outcome": "rejected", "code": "policy_denied", "detail": null}),
        "{refused}"
    );
    assert_eq!(
        port.requests.lock().unwrap().len(),
        1,
        "the revoked call must not reach the daemon"
    );
    assert_eq!(
        port.tools.lock().unwrap().len(),
        1,
        "the revoked tool was never offered to the port"
    );
}

/// `apply_batch` grants itself, never the tools it runs.
#[tokio::test]
async fn a_batch_with_a_tool_outside_the_allow_list_is_refused() {
    let (mut wire, port) = wire_with(Policy {
        mode: Mode::Control,
        allow: Some(BTreeSet::from(["apply_batch".to_owned()])),
    })
    .await;
    let reply = wire
        .call(
            1,
            "tools/call",
            json!({"name": "apply_batch", "arguments": {"commands": [{"tool": "focus_main"}]}}),
        )
        .await;
    assert_eq!(
        reply["result"]["structuredContent"]["code"], "policy_denied",
        "{reply}"
    );
    assert!(port.requests.lock().unwrap().is_empty());
}

#[test]
fn allow_list_narrows_within_the_mode() {
    let policy = Policy {
        mode: Mode::Control,
        allow: Some(BTreeSet::from([
            "focus_main".to_owned(),
            "list_windows".to_owned(),
        ])),
    };
    let permitted: Vec<_> = registry()
        .iter()
        .filter(|t| policy.permits(t))
        .map(|t| t.name)
        .collect();
    assert_eq!(permitted, ["list_windows", "focus_main"]);
}

#[test]
fn allow_list_cannot_enable_a_mutating_tool_in_read_only_mode() {
    let policy = Policy {
        mode: Mode::ReadOnly,
        allow: Some(BTreeSet::from([
            "focus_main".to_owned(),
            "list_windows".to_owned(),
        ])),
    };
    let permitted: Vec<_> = registry()
        .iter()
        .filter(|t| policy.permits(t))
        .map(|t| t.name)
        .collect();
    assert_eq!(permitted, ["list_windows"]);
}

#[test]
fn tool_names_match_exactly() {
    let policy = Policy {
        mode: Mode::Control,
        allow: Some(BTreeSet::from([
            "Focus_Main".to_owned(),
            " focus_main".to_owned(),
        ])),
    };
    assert!(registry().iter().all(|t| !policy.permits(t)));
}

#[test]
fn unknown_allowed_tool_names_are_reported() {
    let policy = Policy {
        mode: Mode::Control,
        allow: Some(BTreeSet::from([
            "list_windows".to_owned(),
            "lis_windows".to_owned(),
            "unknown_action".to_owned(),
        ])),
    };
    let mut unknown = policy.unknown_names();
    unknown.sort();
    assert_eq!(unknown, ["lis_windows", "unknown_action"]);

    let empty = Policy::control();
    assert!(empty.unknown_names().is_empty());

    let valid = Policy {
        mode: Mode::ReadOnly,
        allow: Some(BTreeSet::from(["list_windows".to_owned()])),
    };
    assert!(valid.unknown_names().is_empty());
}

#[tokio::test]
async fn unknown_tool_is_invalid_params() {
    let (mut wire, _port) = wire_with(Policy::control()).await;
    let reply = wire
        .call(1, "tools/call", json!({"name": "rm_rf", "arguments": {}}))
        .await;
    assert_eq!(reply["error"]["code"], -32602, "{reply}");
}

#[tokio::test]
async fn bad_arguments_are_a_rejected_result_not_a_protocol_error() {
    let (mut wire, port) = wire_with(Policy::control()).await;
    let reply = wire
        .call(
            1,
            "tools/call",
            json!({"name": "set_main_ratio", "arguments": {"ratio": 0.99}}),
        )
        .await;
    assert_eq!(reply["result"]["isError"], true, "{reply}");
    let body = &reply["result"]["structuredContent"];
    assert_eq!(body["outcome"], "rejected");
    assert_eq!(body["code"], "invalid_argument");
    assert!(port.requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn the_eleventh_rapid_mutation_is_rate_limited() {
    let (mut wire, port) = wire_with(Policy::control()).await;
    let mut codes = Vec::new();
    for id in 1..=11 {
        let reply = wire
            .call(
                id,
                "tools/call",
                json!({"name": "focus_main", "arguments": {}}),
            )
            .await;
        codes.push(reply["result"]["structuredContent"]["code"].clone());
    }
    assert_eq!(codes[10], "rate_limited", "{codes:?}");
    assert_ne!(codes[9], "rate_limited");
    assert_eq!(port.requests.lock().unwrap().len(), 10);
    assert!(matches!(
        port.requests.lock().unwrap()[0],
        Request::Agent(tessera_control::AgentRequest::Mutate {
            command: tessera_core::Command::FocusMain,
            ..
        })
    ));
}

#[tokio::test]
async fn an_unavailable_daemon_is_a_rejected_result() {
    let (mut wire, _port) = wire_with(Policy::control()).await;
    let reply = wire
        .call(
            1,
            "tools/call",
            json!({"name": "list_windows", "arguments": {}}),
        )
        .await;
    assert_eq!(reply["result"]["isError"], true, "{reply}");
    assert_eq!(reply["result"]["structuredContent"]["code"], "unavailable");
}

#[tokio::test]
async fn a_mutation_stopped_for_lack_of_pro_is_rejected_with_the_reason() {
    use tessera_control::Response;
    use tessera_core::mcp::{Outcome, RejectCode};
    let port = FakePort::replying(Response::Refused(Outcome::Rejected {
        code: RejectCode::Unavailable,
        detail: Some("Pro ended".to_owned()),
    }));
    let mut wire = start(TesseraServer::new(port, Policy::control()));
    wire.handshake().await;
    let reply = wire
        .call(
            1,
            "tools/call",
            json!({"name": "set_window_sticky", "arguments": {"window": 1, "sticky": true}}),
        )
        .await;
    assert_eq!(reply["result"]["isError"], true, "{reply}");
    assert_eq!(
        reply["result"]["structuredContent"],
        json!({"outcome": "rejected", "code": "unavailable", "detail": "Pro ended"}),
    );
}

#[tokio::test]
async fn unsupported_answer_matches_the_published_schema() {
    use tessera_control::{Response, StateView};
    use tessera_core::mcp::Outcome;
    let port = FakePort::replying(Response::Mutation(
        Outcome::Unsupported {
            facet: "window_sticky".into(),
        },
        StateView::new(&tessera_core::Session::default()),
    ));
    let mut wire = start(TesseraServer::new(port, Policy::control()));
    wire.handshake().await;
    let reply = wire
        .call(
            1,
            "tools/call",
            json!({"name":"set_window_sticky","arguments":{"window":1,"sticky":true}}),
        )
        .await;
    let body = &reply["result"]["structuredContent"];
    assert_eq!(body["facet"], "window_sticky");
    assert_eq!(
        body["detail"],
        "This system does not let Tessera show a window on every workspace."
    );
    let schema = (tool("set_window_sticky").unwrap().output_schema)();
    let variant = schema["oneOf"]
        .as_array()
        .unwrap()
        .iter()
        .find(|v| v["properties"]["outcome"]["const"] == "unsupported")
        .unwrap();
    let keys = |value: &Value| {
        value
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<BTreeSet<_>>()
    };
    assert_eq!(keys(body), keys(&variant["properties"]));
    assert_eq!(variant["properties"]["detail"]["type"], "string");
}
