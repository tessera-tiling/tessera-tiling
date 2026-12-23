// SPDX-License-Identifier: Elastic-2.0
use crate::common;
// `resources/*`: listing, redaction and daemon-backed reads.

use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use common::{FakePort, only, start};
use serde_json::{Value, json};
use tessera_control::{Request, Response};
use tessera_core::mcp::Mode;
use tessera_mcp::PROTOCOL_VERSION;
use tessera_mcp::policy::{Policy, SharedPolicy};
use tessera_mcp::port::{ControlPort, SessionChangeTopic};
use tessera_mcp::server::TesseraServer;
use tessera_mcp::tools::ToolSpec;
use tokio::sync::broadcast;

#[tokio::test]
async fn resources_list_has_the_three_session_resources() {
    let mut wire = start(TesseraServer::new(
        Arc::new(FakePort::default()),
        Policy::read_only(),
    ));
    wire.handshake().await;
    let reply = wire.call(1, "resources/list", json!({})).await;
    let mut seen: Vec<(String, String)> = reply["result"]["resources"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"))
        .iter()
        .map(|r| {
            (
                r["uri"].as_str().unwrap().to_owned(),
                r["mimeType"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    seen.sort();
    let json_mime = "application/json".to_owned();
    assert_eq!(
        seen,
        [
            ("tessera://config/current".to_owned(), json_mime.clone()),
            ("tessera://session/rules".to_owned(), json_mime.clone()),
            ("tessera://session/state".to_owned(), json_mime),
        ]
    );
}

#[tokio::test]
async fn rules_resource_redacts_title_patterns() {
    let port = FakePort::replying(Response::Json(json!({
        "window_rules": [{"id": "term", "window_titles": ["private-window-title", "other"]}],
        "workspace_rules": [{"id": "ws", "workspace": 2, "window_titles": ["private-window-title"]}],
    })));
    let mut wire = start(TesseraServer::new(port, Policy::read_only()));
    wire.handshake().await;
    let reply = wire
        .call(
            1,
            "resources/read",
            json!({"uri": "tessera://session/rules"}),
        )
        .await;
    let content = &reply["result"]["contents"][0];
    assert_eq!(content["mimeType"], "application/json", "{reply}");
    let text = content["text"].as_str().unwrap();
    assert!(
        !text.contains("private-window-title") && !text.contains("other"),
        "{text}"
    );
    let body: Value = serde_json::from_str(text).unwrap();
    assert_eq!(
        body["window_rules"][0]["window_titles"],
        json!(["<redacted>", "<redacted>"])
    );
    assert_eq!(body["window_rules"][0]["id"], "term");
    assert_eq!(
        body["workspace_rules"][0]["window_titles"],
        json!(["<redacted>"])
    );
}

#[tokio::test]
async fn config_resource_is_served_from_the_daemon() {
    let port = FakePort::replying(Response::Json(json!({"window-resize-step": 5})));
    let mut wire = start(TesseraServer::new(port, Policy::read_only()));
    wire.handshake().await;
    let reply = wire
        .call(
            1,
            "resources/read",
            json!({"uri": "tessera://config/current"}),
        )
        .await;
    let text = reply["result"]["contents"][0]["text"].as_str().unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(text).unwrap(),
        json!({"window-resize-step": 5})
    );
}

#[tokio::test]
async fn unknown_resource_is_invalid_params() {
    let mut wire = start(TesseraServer::new(
        Arc::new(FakePort::default()),
        Policy::read_only(),
    ));
    wire.handshake().await;
    let reply = wire
        .call(1, "resources/read", json!({"uri": "tessera://nope"}))
        .await;
    assert_eq!(reply["error"]["code"], -32602, "{reply}");
}

struct EventPort {
    events: broadcast::Sender<SessionChangeTopic>,
}

impl EventPort {
    fn new() -> (Arc<Self>, broadcast::Sender<SessionChangeTopic>) {
        let (events, _) = broadcast::channel(16);
        let sender = events.clone();
        (Arc::new(Self { events }), sender)
    }
}

impl ControlPort for EventPort {
    fn call(
        &self,
        _tool: Option<&'static ToolSpec>,
        _request: Request,
        _deadline: Duration,
    ) -> Pin<Box<dyn Future<Output = Response> + Send>> {
        Box::pin(async { Response::Unavailable })
    }

    fn subscribe_events(&self) -> Option<broadcast::Receiver<SessionChangeTopic>> {
        Some(self.events.subscribe())
    }
}

#[tokio::test]
async fn resources_subscribe_capability_is_advertised() {
    let mut wire = start(TesseraServer::new(
        Arc::new(FakePort::default()),
        Policy::read_only(),
    ));
    let reply = wire
        .call(
            0,
            "initialize",
            json!({"protocolVersion": PROTOCOL_VERSION, "capabilities": {},
                   "clientInfo": {"name": "test", "version": "0"}}),
        )
        .await;
    assert_eq!(
        reply["result"]["capabilities"]["resources"]["subscribe"],
        true
    );
}

#[tokio::test]
async fn subscribe_delivers_notifications_for_subscribed_resources_only() {
    let (port, events) = EventPort::new();
    let mut wire = start(TesseraServer::new(port, Policy::read_only()));
    wire.handshake().await;

    let sub_state = wire
        .call(
            1,
            "resources/subscribe",
            json!({"uri": "tessera://session/state"}),
        )
        .await;
    assert!(sub_state.get("result").is_some(), "{sub_state}");

    let sub_config = wire
        .call(
            2,
            "resources/subscribe",
            json!({"uri": "tessera://config/current"}),
        )
        .await;
    assert!(sub_config.get("result").is_some(), "{sub_config}");

    // Rules is not subscribed, so its event must not produce a notification.
    events.send(SessionChangeTopic::Rules).unwrap();
    events.send(SessionChangeTopic::State).unwrap();
    events.send(SessionChangeTopic::Config).unwrap();

    let first = wire.recv().await;
    assert_eq!(
        first["method"], "notifications/resources/updated",
        "{first}"
    );
    assert_eq!(first["params"]["uri"], "tessera://session/state", "{first}");

    let second = wire.recv().await;
    assert_eq!(
        second["method"], "notifications/resources/updated",
        "{second}"
    );
    assert_eq!(
        second["params"]["uri"], "tessera://config/current",
        "{second}"
    );
}

#[tokio::test]
async fn unsubscribe_stops_notification_delivery() {
    let (port, events) = EventPort::new();
    let mut wire = start(TesseraServer::new(port, Policy::read_only()));
    wire.handshake().await;

    let sub_state = wire
        .call(
            1,
            "resources/subscribe",
            json!({"uri": "tessera://session/state"}),
        )
        .await;
    assert!(sub_state.get("result").is_some(), "{sub_state}");

    let sub_rules = wire
        .call(
            2,
            "resources/subscribe",
            json!({"uri": "tessera://session/rules"}),
        )
        .await;
    assert!(sub_rules.get("result").is_some(), "{sub_rules}");

    events.send(SessionChangeTopic::State).unwrap();
    let initial = wire.recv().await;
    assert_eq!(
        initial["params"]["uri"], "tessera://session/state",
        "{initial}"
    );

    let unsub = wire
        .call(
            3,
            "resources/unsubscribe",
            json!({"uri": "tessera://session/state"}),
        )
        .await;
    assert!(unsub.get("result").is_some(), "{unsub}");

    // State was unsubscribed; the next notification must be Rules.
    events.send(SessionChangeTopic::State).unwrap();
    events.send(SessionChangeTopic::Rules).unwrap();
    let next = wire.recv().await;
    assert_eq!(next["method"], "notifications/resources/updated", "{next}");
    assert_eq!(next["params"]["uri"], "tessera://session/rules", "{next}");
}

#[tokio::test]
async fn subscribe_unknown_or_denied_resource_is_refused() {
    let mut wire = start(TesseraServer::new(
        Arc::new(FakePort::default()),
        only(Mode::ReadOnly, &["get_tiling_state"]),
    ));
    wire.handshake().await;

    let unknown_sub = wire
        .call(1, "resources/subscribe", json!({"uri": "tessera://nope"}))
        .await;
    assert_eq!(unknown_sub["error"]["code"], -32602, "{unknown_sub}");

    let denied_sub = wire
        .call(
            2,
            "resources/subscribe",
            json!({"uri": "tessera://config/current"}),
        )
        .await;
    assert_eq!(denied_sub["error"]["code"], -32000, "{denied_sub}");
    assert_eq!(
        denied_sub["error"]["data"]["code"], "policy_denied",
        "{denied_sub}"
    );

    let unknown_unsub = wire
        .call(3, "resources/unsubscribe", json!({"uri": "tessera://nope"}))
        .await;
    assert_eq!(unknown_unsub["error"]["code"], -32602, "{unknown_unsub}");
}

/// Protocol 2026-07-28 has no `resources/subscribe`: the client names the resources in the
/// request that stays open.
#[tokio::test]
async fn a_listening_agent_is_told_when_a_resource_it_may_read_changes() {
    const STATE: &str = "tessera://session/state";
    let grant = tessera_mcp::resources::find(STATE).unwrap().grant;
    let policy = SharedPolicy::new(only(Mode::ReadOnly, &[grant, "list_windows"]));
    let (port, events) = EventPort::new();
    let server = TesseraServer::new(port, Policy::read_only()).with_shared_policy(policy.clone());
    let mut wire = start(server);
    let meta = json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": {},
        "io.modelcontextprotocol/clientInfo": {"name": "test", "version": "0"},
    });
    let asked = [STATE, "tessera://config/current", "tessera://nope"];
    let acknowledged = wire
        .call(
            7,
            "subscriptions/listen",
            json!({"_meta": meta, "notifications": {"resourceSubscriptions": asked}}),
        )
        .await;
    assert_eq!(
        acknowledged["params"]["notifications"]["resourceSubscriptions"],
        json!([STATE]),
        "{acknowledged}"
    );
    // The answer proves that the listener runs.
    wire.call(8, "tools/list", json!({"_meta": meta})).await;

    events.send(SessionChangeTopic::Config).unwrap();
    events.send(SessionChangeTopic::State).unwrap();
    let notice = wire.recv().await;
    assert_eq!(
        notice["method"], "notifications/resources/updated",
        "{notice}"
    );
    assert_eq!(notice["params"]["uri"], STATE, "{notice}");
    assert_eq!(
        notice["params"]["_meta"]["io.modelcontextprotocol/subscriptionId"], 7,
        "{notice}"
    );

    policy.set(only(Mode::ReadOnly, &["list_windows"]));
    events.send(SessionChangeTopic::State).unwrap();
    let answer = wire.call(9, "tools/list", json!({"_meta": meta})).await;
    assert_eq!(
        answer["id"], 9,
        "no notice after the permission is gone: {answer}"
    );
}
