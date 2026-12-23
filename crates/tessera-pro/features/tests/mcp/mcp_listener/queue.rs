// SPDX-License-Identifier: Elastic-2.0
use std::time::Duration;

use serde_json::json;
use tessera_app::control::ControlJob;
use tessera_control::{CONFIRM_DEADLINE, Request};
#[cfg(unix)]
use tessera_mcp::ipc;
use tessera_mcp::policy::Policy;
use tessera_pro::mcp::listener::{QUEUE_CAPACITY, tick_jobs};

use super::mcp_wire::{Wire, start};
use super::{config, en};

#[test]
#[cfg(unix)]
fn start_binds_the_socket_and_drop_removes_it() {
    let dir = tempfile::tempdir().unwrap();
    let socket = ipc::socket_path(Some(dir.path())).unwrap();
    assert!(!socket.exists(), "nothing binds before the host starts");
    let host = start(dir.path(), Policy::read_only());
    assert!(socket.exists());
    drop(host);
    assert!(!socket.exists(), "the socket goes with the listener");
}

/// The first agent keeps its end open: on Windows the new listener must still claim the name.
#[test]
fn a_listener_starts_again_while_an_agent_of_the_last_one_holds_its_end() {
    let dir = tempfile::tempdir().unwrap();
    let host = start(dir.path(), Policy::read_only());
    let _first = Wire::established(dir.path());
    drop(host);
    let _host = start(dir.path(), Policy::read_only());
    Wire::established(dir.path());
}

#[test]
fn read_only_policy_hides_mutating_tools_and_a_reload_widens_it_live() {
    let dir = tempfile::tempdir().unwrap();
    let host = start(dir.path(), Policy::read_only());
    let mut wire = Wire::connect(dir.path());
    wire.handshake();
    assert!(
        !wire
            .tool_names(2)
            .contains(&tessera_mcp::tools::TOOL_SET_WINDOW_STICKY.to_owned())
    );

    host.update_policy(Policy::control());
    wire.expect_tools_changed();
    assert!(
        wire.tool_names(3)
            .contains(&tessera_mcp::tools::TOOL_SET_WINDOW_STICKY.to_owned()),
        "the same connection sees the new policy"
    );
}

#[test]
fn resource_reads_follow_the_allow_list_config_and_reloads_live() {
    let dir = tempfile::tempdir().unwrap();
    let closed = tessera_pro::mcp::listener::policy_from_config(
        &config("mcp-enabled: true\nmcp-allowed-tools: [list_windows]\n"),
        &en(),
    );
    let host = start(dir.path(), closed);
    let mut wire = Wire::connect(dir.path());
    wire.handshake();

    let denied = wire.read_resource(2, "tessera://config/current");
    assert_eq!(
        denied["error"]["data"]["code"],
        serde_json::to_value(tessera_core::mcp::RejectCode::PolicyDenied).unwrap(),
        "{denied}"
    );
    assert!(
        host.requests().try_recv().is_err(),
        "no job for a refused read"
    );

    // The config asks for the resource by its own URI: one entry, same reload path.
    let allow_config = tessera_pro::mcp::listener::policy_from_config(
        &config("mcp-enabled: true\nmcp-allowed-tools: [tessera://config/current]\n"),
        &en(),
    );
    assert!(
        allow_config.unknown_names().is_empty(),
        "a resource URI is an allow-list name, not a typo: {:?}",
        allow_config.unknown_names()
    );
    host.update_policy(allow_config);
    wire.expect_tools_changed();
    wire.send(json!({"jsonrpc":"2.0","id":3,"method":"resources/read","params":{"uri":"tessera://config/current"}}));
    let job = host
        .requests()
        .recv_timeout(Duration::from_secs(5))
        .expect("no job reached the tick queue for permitted resource");
    assert_eq!(
        job.request,
        Request::Read(tessera_control::ReadRequest::ReadConfig)
    );
    let _ = job
        .reply
        .send(tessera_control::Response::Json(json!({"preferences": {}})));
    assert!(wire.recv()["result"].is_object());
    let closed_again = tessera_pro::mcp::listener::policy_from_config(
        &config("mcp-enabled: true\nmcp-allowed-tools: [list_windows]\n"),
        &en(),
    );
    host.update_policy(closed_again);
    wire.expect_tools_changed();
    let refused = wire.read_resource(4, "tessera://session/state");
    assert_eq!(
        refused["error"]["data"]["code"],
        serde_json::to_value(tessera_core::mcp::RejectCode::PolicyDenied).unwrap(),
        "{refused}"
    );
    assert!(
        host.requests().try_recv().is_err(),
        "no job after the reload either"
    );
}

#[test]
fn one_tick_takes_at_most_a_queue_of_jobs_and_leaves_the_rest_for_the_next() {
    let (queue, requests) = std::sync::mpsc::sync_channel(QUEUE_CAPACITY + 3);
    for _ in 0..QUEUE_CAPACITY + 3 {
        let job = ControlJob {
            number: None,
            request: Request::Read(tessera_control::ReadRequest::ReadState),
            deadline: CONFIRM_DEADLINE,
            reply: tokio::sync::oneshot::channel().0,
        };
        queue.send(job).unwrap();
    }
    let ticked = tick_jobs(&requests);
    assert_eq!(
        ticked.len(),
        QUEUE_CAPACITY,
        "one tick holds at most one queue"
    );
    assert_eq!(
        requests.try_iter().count(),
        3,
        "remaining jobs wait for the next tick"
    );
}

#[test]
fn a_tool_call_queues_a_job_for_the_tick_queue() {
    let dir = tempfile::tempdir().unwrap();
    let host = start(dir.path(), Policy::read_only());
    let mut wire = Wire::connect(dir.path());
    wire.handshake();
    wire.send(json!({"jsonrpc":"2.0","id":2,"method":"tools/call",
        "params":{"name":tessera_mcp::tools::TOOL_LIST_WINDOWS,"arguments":{}}}));
    let job = host
        .requests()
        .recv_timeout(Duration::from_secs(5))
        .expect("no job reached the tick queue");
    assert_eq!(
        job.request,
        tessera_control::Request::Read(tessera_control::ReadRequest::ReadWindows)
    );
}
