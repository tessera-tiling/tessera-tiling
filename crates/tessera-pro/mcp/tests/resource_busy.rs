// SPDX-License-Identifier: Elastic-2.0
use crate::common;
// The typed `busy` refusal: a full daemon queue answers at once, in the same
// vocabulary as every other rejection.

use common::{FakePort, only, start};
use serde_json::json;
use tessera_control::Response;
use tessera_core::mcp::Mode;
use tessera_mcp::policy::Policy;
use tessera_mcp::server::TesseraServer;

#[tokio::test]
async fn a_busy_daemon_is_a_typed_refusal_on_both_paths() {
    let mut wire = start(TesseraServer::new(
        FakePort::replying(Response::Busy),
        Policy::read_only(),
    ));
    wire.handshake().await;

    let tool = wire
        .call(
            1,
            "tools/call",
            json!({"name": "get_tiling_state", "arguments": {}}),
        )
        .await;
    assert_eq!(tool["result"]["isError"], true, "{tool}");
    assert_eq!(
        tool["result"]["structuredContent"],
        json!({"outcome": "rejected", "code": "busy", "detail": null}),
        "{tool}"
    );

    let resource = wire
        .call(
            2,
            "resources/read",
            json!({"uri": "tessera://session/state"}),
        )
        .await;
    assert_eq!(resource["error"]["code"], -32000, "{resource}");
    assert_eq!(
        resource["error"]["data"],
        json!({"outcome": "rejected", "code": "busy", "detail": null}),
        "{resource}"
    );
}

#[tokio::test]
async fn a_refused_read_is_not_answered_by_the_daemon_at_all() {
    let port = FakePort::replying(Response::Json(json!({"workspaces": []})));
    let policy = only(Mode::ReadOnly, &["get_tiling_state"]);
    let mut wire = start(TesseraServer::new(port.clone(), policy));
    wire.handshake().await;
    let reply = wire
        .call(
            1,
            "resources/read",
            json!({"uri": "tessera://config/current"}),
        )
        .await;
    assert_eq!(reply["error"]["data"]["code"], "policy_denied", "{reply}");
    assert!(port.requests.lock().unwrap().is_empty());

    // The same list serves what it does grant: the refusal is about the
    // allow-list, not about a daemon that cannot answer.
    let served = wire
        .call(
            2,
            "resources/read",
            json!({"uri": "tessera://session/state"}),
        )
        .await;
    assert!(
        served["result"]["contents"].is_array(),
        "the permitted read is answered: {served}"
    );
    assert_eq!(
        port.requests.lock().unwrap().len(),
        1,
        "one permitted read reached it"
    );
}
