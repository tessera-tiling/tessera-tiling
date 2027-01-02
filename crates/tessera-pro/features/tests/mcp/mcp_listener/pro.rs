// SPDX-License-Identifier: Elastic-2.0
//! The listener runs only with Pro access: without it no socket is made, and
//! losing it answers every waiting call before the listener stops.

use std::io::BufRead;
#[cfg(unix)]
use std::io::Read;
#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tessera_app::control::PendingOps;
use tessera_app::platform::wake_channel;
use tessera_mcp::ipc;
use tessera_mcp::policy::Policy;
use tessera_pro::access::{Access, FeatureAccess, FreeReason, ProFeature, ProStatus};
use tessera_pro::mcp::listener::{LoopOptions, McpFollower, McpHost, STOP_GRACE, stop_on_loss};
use tessera_ui::preferences::McpListenerState;

use super::common::{CONFIG, fixture_with, snapshot};
use super::mcp_wire::Wire;
use super::{config, en};

fn sticky(id: u64, sticky: bool) -> Value {
    json!({"jsonrpc":"2.0","id":id,"method":"tools/call",
        "params":{"name":"set_window_sticky","arguments":{"window":1,"sticky":sticky}}})
}

/// Waits until the bridge woke the loop, which it does once a job is queued.
#[cfg(windows)]
fn wait_for_wake(woken: &mut std::os::windows::io::OwnedHandle) {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::{
        Foundation::{HANDLE, WAIT_OBJECT_0},
        System::Threading::WaitForSingleObject,
    };
    // SAFETY: the test owns the wake event throughout the bounded wait.
    let result = unsafe { WaitForSingleObject(HANDLE(woken.as_raw_handle()), 5000) };
    assert_eq!(result, WAIT_OBJECT_0);
}

#[cfg(unix)]
fn wait_for_wake(woken: &mut UnixStream) {
    woken.set_nonblocking(false).unwrap();
    woken
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut bytes = [0_u8; 64];
    match woken.read(&mut bytes) {
        Ok(read) if read > 0 => {}
        other => panic!("no job was queued: {other:?}"),
    }
}

#[test]
fn an_enabled_listener_without_pro_is_stopped_and_binds_nothing() {
    #[cfg(unix)]
    let dir = tempfile::tempdir().unwrap();
    let on = config("mcp-enabled: true\n");
    for access in [Access::Locked, Access::Unsupported] {
        let mut follower = McpFollower::default();
        let error = follower.follow(&on, access, &en(), |_| unreachable!("no listener starts"));
        assert!(error.is_none(), "{access:?}");
        assert!(follower.host().is_none(), "{access:?}");
        let expected = match access {
            Access::Locked => McpListenerState::Stopped,
            _ => McpListenerState::Unsupported,
        };
        assert_eq!(follower.state(), expected);
    }
    #[cfg(unix)]
    assert!(!ipc::socket_path(Some(dir.path())).unwrap().exists());
}

#[test]
fn gaining_pro_starts_the_listener_and_switching_off_while_locked_stops_it() {
    let dir = tempfile::tempdir().unwrap();
    let on = config("mcp-enabled: true\n");
    let mut follower = McpFollower::default();
    follower.follow(&on, Access::Locked, &en(), |_| unreachable!());
    assert_eq!(follower.state(), McpListenerState::Stopped);

    let error = follower.follow(&on, Access::Available, &en(), |policy| {
        let (waker, _wakes) = wake_channel().unwrap();
        McpHost::start(&crate::mcp_wire::endpoint(dir.path()), policy, waker)
    });
    assert!(error.is_none());
    assert_eq!(follower.state(), McpListenerState::Running);
    #[cfg(unix)]
    assert!(ipc::socket_path(Some(dir.path())).unwrap().exists());

    let host = follower.take_host().expect("the running listener");
    drop(host);
    follower.follow(&on, Access::Locked, &en(), |_| unreachable!());
    assert_eq!(follower.state(), McpListenerState::Stopped);

    let off = config("mcp-enabled: false\n");
    follower.follow(&off, Access::Locked, &en(), |_| unreachable!());
    assert_eq!(
        follower.state(),
        McpListenerState::Stopped,
        "turning MCP off is never refused"
    );
}

#[test]
fn losing_pro_answers_pending_and_queued_calls_before_the_listener_stops() {
    let dir = tempfile::tempdir().unwrap();
    let (waker, wakes) = wake_channel().unwrap();
    let event = wakes.reader().unwrap().unwrap();
    #[cfg(unix)]
    let mut woken = UnixStream::from(event);
    #[cfg(windows)]
    let mut woken = event;
    let host = McpHost::start_with(
        &crate::mcp_wire::endpoint(dir.path()),
        Policy::control(),
        waker,
        Arc::new(ipc::verify_peer),
        LoopOptions::default(),
    )
    .unwrap();
    let mut fx = fixture_with(CONFIG, Some(snapshot()));
    let mut pending = PendingOps::default();

    let mut waiting = Wire::established(dir.path());
    waiting.send(sticky(2, true));
    let job = host
        .requests()
        .recv_timeout(Duration::from_secs(5))
        .unwrap();
    let policy = host.policy();
    pending.submit(
        &mut fx.session,
        &|name| policy.permits_name(name),
        job,
        Instant::now(),
    );
    assert!(
        pending.next_deadline().is_some(),
        "the mutation waits for its confirmation"
    );
    wait_for_wake(&mut woken);

    let mut queued = Wire::established(dir.path());
    queued.send(sticky(3, false));
    wait_for_wake(&mut woken);
    let mut reading = Wire::established(dir.path());
    reading.send(json!({"jsonrpc":"2.0","id":4,"method":"tools/call",
        "params":{"name":"get_tiling_state","arguments":{}}}));
    wait_for_wake(&mut woken);
    let mut resource = Wire::established(dir.path());
    resource.send(json!({"jsonrpc":"2.0","id":5,"method":"resources/read",
        "params":{"uri":"tessera://session/state"}}));
    wait_for_wake(&mut woken);

    let started = Instant::now();
    let locked = FeatureAccess::offered(ProStatus::Free(FreeReason::Absent));
    let error = tessera_pro::license::require(&locked, ProFeature::Mcp).unwrap_err();
    stop_on_loss(host, &mut pending, &fx.session, &error);
    assert!(
        started.elapsed() < STOP_GRACE + Duration::from_secs(1),
        "the stop waits at most the grace period: {:?}",
        started.elapsed()
    );

    let refusal = json!({
        "outcome": "rejected",
        "code": "unavailable",
        "detail": en().text(tessera_i18n::ids::ERROR_PRO_REQUIRED),
    });
    let tool = "/result/structuredContent";
    for (wire, answer) in [
        (&mut waiting, tool),
        (&mut queued, tool),
        (&mut reading, tool),
        (&mut resource, "/error/data"),
    ] {
        let reply = wire.recv();
        assert_eq!(reply.pointer(answer), Some(&refusal), "{reply}");
        let mut rest = String::new();
        assert_eq!(
            wire.reader.read_line(&mut rest).unwrap(),
            0,
            "end of stream after the answer: {rest}"
        );
    }
    assert_eq!(pending.next_deadline(), None, "nothing is left waiting");
    #[cfg(unix)]
    assert!(!ipc::socket_path(Some(dir.path())).unwrap().exists());
}
