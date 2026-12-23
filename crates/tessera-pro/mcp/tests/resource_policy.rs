// SPDX-License-Identifier: Elastic-2.0
use crate::common;
// `resources/*` obey the allow-list and the read rate limiter exactly like
// `tools/call`, and a refusal never carries the content it withholds.
//
// An allow-list entry grants a resource in one of two ways: the tool that
// returns the very same answer (`get_tiling_state` for the state) or, where no
// tool does, the resource's own URI (rules, config).

use common::{DeferredPort, FakePort, Wire, only, start};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tessera_control::{Request, Response};
use tessera_core::mcp::{Mode, RateLimits};
use tessera_mcp::policy::{Policy, SharedPolicy};
use tessera_mcp::server::TesseraServer;

const READ_BURST: usize = RateLimits::STANDARD.read_burst;

const STATE: &str = "tessera://session/state";
const RULES: &str = "tessera://session/rules";
const CONFIG: &str = "tessera://config/current";
/// What the daemon answers with; a refused read must never carry it.
const PAYLOAD: &str = "PAYLOAD-MARKER";

async fn wire_with(policy: Policy) -> (Wire, Arc<FakePort>) {
    let port = FakePort::replying(Response::Json(json!({"marker": PAYLOAD})));
    let mut wire = start(TesseraServer::new(port.clone(), policy));
    wire.handshake().await;
    (wire, port)
}

async fn read(wire: &mut Wire, id: u64, uri: &str) -> Value {
    wire.call(id, "resources/read", json!({"uri": uri})).await
}

fn served(reply: &Value) -> bool {
    reply["result"]["contents"][0]["text"]
        .as_str()
        .is_some_and(|text| text.contains(PAYLOAD))
}

/// A refusal is a typed JSON-RPC error: the tool vocabulary in `data`, no content.
fn assert_rejected(reply: &Value, code: &str) {
    assert_eq!(reply["error"]["code"], -32000, "{reply}");
    assert_eq!(
        reply["error"]["data"],
        json!({"outcome": "rejected", "code": code, "detail": null}),
        "{reply}"
    );
    assert!(
        !reply.to_string().contains(PAYLOAD),
        "the refusal leaked the content: {reply}"
    );
}

#[tokio::test]
async fn each_resource_is_granted_by_its_own_allow_list_entry() {
    // (allow-list, whether [state, rules, config] may be read)
    let cases: [(&[&str], [bool; 3]); 7] = [
        (&["get_tiling_state"], [true, false, false]),
        // Other read tools cover none of the three resources.
        (
            &["list_windows", "get_active_window"],
            [false, false, false],
        ),
        (&[RULES], [false, true, false]),
        (&[CONFIG], [false, false, true]),
        (&["get_tiling_state", RULES, CONFIG], [true, true, true]),
        // The state is covered by its tool alone: its URI is not a second switch.
        (&[STATE], [false, false, false]),
        // A closed list allows nothing.
        (&[], [false, false, false]),
    ];
    // Reads are allowed in every mode; the mode never changes the outcome.
    for mode in [Mode::ReadOnly, Mode::Control] {
        for (allow, expected) in cases {
            let (mut wire, port) = wire_with(only(mode, allow)).await;
            for (id, (uri, may)) in [STATE, RULES, CONFIG].into_iter().zip(expected).enumerate() {
                let reply = read(&mut wire, id as u64 + 1, uri).await;
                if may {
                    assert!(
                        served(&reply),
                        "{mode:?} {allow:?} must serve {uri}: {reply}"
                    );
                } else {
                    assert_rejected(&reply, "policy_denied");
                }
            }
            let reads = expected.iter().filter(|may| **may).count();
            assert_eq!(
                port.requests.lock().unwrap().len(),
                reads,
                "{mode:?} {allow:?}: only the permitted reads reach the daemon"
            );
        }
    }
}

#[tokio::test]
async fn an_empty_allow_list_still_means_every_resource_the_mode_allows() {
    for policy in [Policy::read_only(), Policy::control()] {
        let mode = policy.mode;
        let (mut wire, port) = wire_with(policy).await;
        for (id, uri) in [STATE, RULES, CONFIG].into_iter().enumerate() {
            let reply = read(&mut wire, id as u64 + 1, uri).await;
            assert!(served(&reply), "{mode:?} {uri}: {reply}");
        }
        assert_eq!(port.requests.lock().unwrap().len(), 3);
    }
}

fn listed(reply: &Value) -> Vec<String> {
    let mut uris: Vec<String> = reply["result"]["resources"]
        .as_array()
        .unwrap_or_else(|| panic!("{reply}"))
        .iter()
        .map(|resource| resource["uri"].as_str().unwrap().to_owned())
        .collect();
    uris.sort();
    uris
}

#[tokio::test]
async fn resources_list_advertises_only_what_the_policy_permits() {
    let cases: [(Policy, &[&str]); 5] = [
        (Policy::read_only(), &[CONFIG, RULES, STATE]),
        (only(Mode::ReadOnly, &["get_tiling_state"]), &[STATE]),
        (only(Mode::ReadOnly, &[RULES, "list_windows"]), &[RULES]),
        (only(Mode::Control, &[CONFIG, RULES]), &[CONFIG, RULES]),
        (only(Mode::ReadOnly, &[]), &[]),
    ];
    for (index, (policy, expected)) in cases.into_iter().enumerate() {
        let (mut wire, _port) = wire_with(policy).await;
        let reply = wire.call(1, "resources/list", json!({})).await;
        assert_eq!(listed(&reply), expected, "case {index}: {reply}");
    }
}

#[tokio::test]
async fn a_policy_reload_reaches_resources_on_the_open_connection() {
    let shared = SharedPolicy::new(only(Mode::ReadOnly, &["get_tiling_state"]));
    let port = FakePort::replying(Response::Json(json!({"marker": PAYLOAD})));
    let server =
        TesseraServer::new(port.clone(), Policy::read_only()).with_shared_policy(shared.clone());
    let mut wire = start(server);
    wire.handshake().await;

    assert_rejected(&read(&mut wire, 1, CONFIG).await, "policy_denied");
    shared.set(only(Mode::ReadOnly, &[CONFIG]));
    wire.expect_tools_changed().await;
    assert!(served(&read(&mut wire, 2, CONFIG).await));
    assert_rejected(&read(&mut wire, 3, STATE).await, "policy_denied");
    shared.set(Policy::read_only());
    wire.expect_tools_changed().await;
    assert!(served(&read(&mut wire, 4, STATE).await));

    assert_eq!(
        *port.requests.lock().unwrap(),
        [
            Request::Read(tessera_control::ReadRequest::ReadConfig),
            Request::Read(tessera_control::ReadRequest::ReadState)
        ],
        "only the reads the policy of the moment permitted reached the daemon"
    );
}
#[tokio::test]
async fn a_read_queued_before_revocation_does_not_return_its_payload() {
    let shared = SharedPolicy::new(only(Mode::ReadOnly, &[CONFIG]));
    let (reply, receiver) = tokio::sync::oneshot::channel();
    let (entered, was_entered) = tokio::sync::oneshot::channel();
    let port = Arc::new(DeferredPort {
        response: Mutex::new(Some(receiver)),
        entered: Mutex::new(Some(entered)),
    });
    let server = TesseraServer::new(port, Policy::read_only()).with_shared_policy(shared.clone());
    let mut wire = start(server);
    wire.handshake().await;
    wire.send(json!({"jsonrpc":"2.0","id":1,"method":"resources/read",
                     "params":{"uri":CONFIG}}))
        .await;
    was_entered.await.unwrap();
    shared.set(only(Mode::ReadOnly, &["get_tiling_state"]));
    wire.expect_tools_changed().await;
    reply
        .send(Response::Json(json!({"marker": PAYLOAD})))
        .unwrap();
    assert_rejected(&wire.recv().await, "policy_denied");
}

/// The skills catalog is bundled documentation: no session data, no daemon
/// call. It sits outside the allow-list, as it always has; this pins that the
/// resource gate does not swallow it.
#[tokio::test]
async fn the_static_skills_catalog_stays_readable_under_a_closed_list() {
    let (mut wire, port) = wire_with(only(Mode::ReadOnly, &[])).await;
    let reply = read(&mut wire, 1, "skill://tessera-window-management/SKILL.md").await;
    let text = reply["result"]["contents"][0]["text"].as_str();
    assert!(
        text.is_some_and(|text| text.starts_with("---\nname: tessera-window-management")),
        "{reply}"
    );
    assert!(port.requests.lock().unwrap().is_empty());
}

#[test]
fn resource_uris_are_allow_list_names_only_where_no_tool_covers_the_content() {
    let known = only(Mode::ReadOnly, &["get_tiling_state", RULES, CONFIG]);
    assert!(
        known.unknown_names().is_empty(),
        "{:?}",
        known.unknown_names()
    );

    // The state's URI grants nothing (its tool does), so it would be a silent typo.
    let wrong = only(Mode::ReadOnly, &[STATE, "tessera://config/typo"]);
    let mut unknown = wrong.unknown_names();
    unknown.sort_unstable();
    assert_eq!(unknown, ["tessera://config/typo", STATE]);
}

/// Requests written back to back, then every answer read: the server sees them
/// within microseconds, far inside one refill interval of the limiter.
async fn burst(wire: &mut Wire, requests: Vec<(&str, Value)>) -> Vec<Value> {
    for (index, (method, params)) in requests.iter().enumerate() {
        let id = index + 1;
        wire.send(json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}))
            .await;
    }
    let mut replies = Vec::new();
    for _ in &requests {
        replies.push(wire.recv().await);
    }
    replies
}

#[tokio::test]
async fn resource_reads_spend_the_read_budget_that_tool_reads_spend() {
    let (mut wire, port) = wire_with(Policy::read_only()).await;
    let started = Instant::now();
    let mut calls = Vec::new();
    for _ in 0..READ_BURST {
        calls.push((
            "tools/call",
            json!({"name": "get_tiling_state", "arguments": {}}),
        ));
    }
    for _ in 0..2 * READ_BURST {
        calls.push(("resources/read", json!({"uri": STATE})));
    }
    let replies = burst(&mut wire, calls).await;
    let elapsed = started.elapsed();

    // The read bucket holds READ_BURST and refills at READ_BURST/s while the
    // test runs: that is all the daemon may be asked, however the calls split
    // between the paths.
    let budget = READ_BURST + (elapsed.as_secs_f64() * READ_BURST as f64) as usize + 1;
    let asked = port.requests.lock().unwrap().len();
    assert!(
        asked >= READ_BURST,
        "the first {READ_BURST} reads are within the burst: {asked}"
    );
    assert!(
        asked <= budget,
        "{asked} reads reached the daemon, the budget was {budget}"
    );
    let limited = replies
        .iter()
        .find(|reply| reply["error"]["data"]["code"] == "rate_limited")
        .unwrap_or_else(|| panic!("no resource read was refused: {replies:#?}"));
    assert_rejected(limited, "rate_limited");
}

/// Every read the server answers spends the read budget: the bundled skills,
/// an unknown URI and a policy refusal included, or a client could loop on
/// them without limit.
#[tokio::test]
async fn skill_unknown_and_refused_reads_spend_the_read_budget_too() {
    let skill = "skill://tessera-window-management/SKILL.md";
    let requests: [(&str, &str, Value); 5] = [
        ("skill read", "resources/read", json!({"uri": skill})),
        (
            "unknown read",
            "resources/read",
            json!({"uri": "tessera://nope"}),
        ),
        ("refused read", "resources/read", json!({"uri": STATE})),
        ("skills/list", "skills/list", json!({})),
        ("skills/get", "skills/get", json!({"uri": skill})),
    ];
    for (label, method, params) in requests {
        let (mut wire, _port) = wire_with(only(Mode::ReadOnly, &[])).await;
        let replies = burst(&mut wire, vec![(method, params); 3 * READ_BURST]).await;
        assert!(
            replies
                .iter()
                .any(|reply| reply["error"]["data"]["code"] == "rate_limited"),
            "{label}: {} requests in a burst were never rate limited",
            3 * READ_BURST
        );
    }
}

#[tokio::test]
async fn an_unanswered_read_is_a_typed_unavailable_refusal() {
    let port = FakePort::replying(Response::Unavailable);
    let mut wire = start(TesseraServer::new(port, Policy::read_only()));
    wire.handshake().await;
    let reply = read(&mut wire, 1, STATE).await;
    assert_eq!(reply["error"]["code"], -32000, "{reply}");
    assert_eq!(
        reply["error"]["data"],
        json!({"outcome": "rejected", "code": "unavailable", "detail": null}),
        "{reply}"
    );
}
