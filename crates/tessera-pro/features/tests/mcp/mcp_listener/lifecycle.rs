// SPDX-License-Identifier: Elastic-2.0
#[cfg(unix)]
use std::io::{BufRead, Write};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[cfg(unix)]
use serde_json::json;
use tessera_app::platform::wake_channel;
use tessera_mcp::ipc;
use tessera_mcp::policy::Policy;
use tessera_mcp::server::Timeouts;
use tessera_pro::access::Access;
use tessera_pro::mcp::listener::{LoopOptions, McpHost};

use super::common::LogCapture;
use super::mcp_wire::{Wire, start, start_with_options, wait_agents};
use super::{config, en};

/// What the daemon does on each tick: start only when `wanted_policy` says so.
fn follow(dir: &std::path::Path, config: &tessera_config::AppConfig) -> Option<McpHost> {
    tessera_pro::mcp::listener::wanted_policy(config, &en()).map(|policy| start(dir, policy))
}

#[test]
fn disabled_by_default_starts_no_thread_and_no_socket() {
    let dir = tempfile::tempdir().unwrap();
    let host = follow(dir.path(), &tessera_config::AppConfig::default());
    assert!(host.is_none(), "default config must not start a listener");
    assert!(!ipc::socket_path(Some(dir.path())).unwrap().exists());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
}

#[test]
#[cfg(unix)]
fn a_linux_listener_binds_without_asking_the_desktop() {
    let dir = tempfile::tempdir().unwrap();
    let enabled = config("mcp-enabled: true\n");
    assert!(enabled.mcp_enabled());
    let host = follow(dir.path(), &enabled).expect("an enabled Linux listener binds");
    assert!(ipc::socket_path(Some(dir.path())).unwrap().exists());
    drop(host);
}

fn start_checked(dir: &std::path::Path, check: tessera_pro::mcp::listener::PeerCheck) -> McpHost {
    let (waker, _wakes) = wake_channel().unwrap();
    McpHost::start_with(
        &crate::mcp_wire::endpoint(dir),
        Policy::read_only(),
        waker,
        check,
        LoopOptions {
            timeouts: Timeouts::default(),
            ..LoopOptions::default()
        },
    )
    .unwrap()
}

/// A peer that never completes the handshake must leave an audit record:
/// the daemon's journal is the only place its refusal can be seen.
#[test]
fn a_peer_that_never_handshakes_leaves_an_audit_record() {
    // The listener runs on its own thread, so a thread-scoped subscriber would miss it.
    let buffer = LogCapture::global();

    let dir = tempfile::tempdir().unwrap();
    let host = start_with_options(
        dir.path(),
        Policy::read_only(),
        LoopOptions {
            timeouts: Timeouts {
                handshake: Duration::from_millis(50),
                idle: Duration::from_secs(10),
            },
            ..LoopOptions::default()
        },
    );
    let _silent = Wire::connect(dir.path());
    buffer.wait_until(Duration::from_secs(5), |log| {
        log.contains("tessera::mcp::audit") && log.contains("connection_failed")
    });
    drop(host);
}

#[test]
fn peer_check_runs_on_every_accept() {
    let dir = tempfile::tempdir().unwrap();
    let (called, calls) = std::sync::mpsc::channel();
    let _host = start_checked(
        dir.path(),
        Arc::new(move |stream| {
            let _ = called.send(());
            ipc::verify_peer(stream)
        }),
    );
    let _wires: Vec<_> = (0..3).map(|_| Wire::connect(dir.path())).collect();
    for _ in 0..3 {
        calls
            .recv_timeout(Duration::from_secs(5))
            .expect("the peer check ran for every accept");
    }
}

#[test]
#[cfg(unix)]
fn foreign_uid_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let host = start_checked(
        dir.path(),
        Arc::new(|_| Err(tessera_control::peer::PeerError::Foreign { peer: 1, owner: 0 })),
    );
    let mut wire = Wire::connect(dir.path());
    // Refused: the daemon drops the stream, so the client sees EOF and no server speaks.
    let _ = writeln!(
        wire.writer,
        "{}",
        json!({"jsonrpc":"2.0","id":1,"method":"initialize"})
    );
    let mut line = String::new();
    assert_eq!(wire.reader.read_line(&mut line).unwrap_or(0), 0);
    assert!(host.requests().try_recv().is_err());
}

fn follower_start(
    dir: &std::path::Path,
) -> impl FnOnce(Policy) -> Result<McpHost, tessera_pro::mcp::listener::McpHostError> + '_ {
    move |policy| {
        let (waker, _wakes) = wake_channel().unwrap();
        McpHost::start(&crate::mcp_wire::endpoint(dir), policy, waker)
    }
}

#[test]
fn the_observed_state_follows_the_listener_not_the_configuration() {
    use tessera_pro::mcp::listener::{McpFollower, McpHostError};
    use tessera_ui::preferences::McpListenerState as State;
    let dir = tempfile::tempdir().unwrap();
    let mut follower = McpFollower::default();
    assert_eq!(follower.state(), State::Stopped);

    let on = config("mcp-enabled: true\n");
    assert!(
        follower
            .follow(&on, Access::Available, &en(), follower_start(dir.path()))
            .is_none()
    );
    assert_eq!(follower.state(), State::Running);

    assert!(
        follower
            .follow(&config(""), Access::Available, &en(), |_| unreachable!())
            .is_none()
    );
    assert_eq!(follower.state(), State::Stopped);
    assert!(follower.host().is_none());

    let failed = follower.follow(&on, Access::Available, &en(), |_| {
        Err(McpHostError::Ipc(ipc::IpcError::NoRuntimeDir))
    });
    assert_eq!(
        follower.state(),
        State::Failed,
        "enabled, yet not listening"
    );
    assert_eq!(
        failed.unwrap().message_id(),
        tessera_app::message_ids::MCP_LISTEN_FAILED
    );
}

#[test]
fn an_unsafe_socket_directory_is_reported_as_such() {
    use tessera_pro::mcp::listener::{McpFollower, McpHostError};
    let mut follower = McpFollower::default();
    let error = follower
        .follow(
            &config("mcp-enabled: true\n"),
            Access::Available,
            &en(),
            |_| Err(McpHostError::Ipc(ipc::IpcError::UnsafeDirectory(0o777))),
        )
        .unwrap();
    assert_eq!(
        error.message_id(),
        tessera_app::message_ids::MCP_SOCKET_UNSAFE
    );
}

#[test]
fn a_failed_start_is_reported_once_per_config_change_and_not_retried_per_tick() {
    use std::cell::Cell;
    use tessera_pro::mcp::listener::{McpFollower, McpHostError};
    let starts = Cell::new(0);
    let fail = |_: Policy| -> Result<McpHost, McpHostError> {
        starts.set(starts.get() + 1);
        Err(McpHostError::Ipc(ipc::IpcError::NoRuntimeDir))
    };
    let mut follower = McpFollower::default();
    let read_only = config("mcp-enabled: true\n");
    assert!(
        follower
            .follow(&read_only, Access::Available, &en(), fail)
            .is_some(),
        "first tick reports"
    );
    for _ in 0..5 {
        assert!(
            follower
                .follow(&read_only, Access::Available, &en(), fail)
                .is_none(),
            "later ticks stay quiet"
        );
    }
    assert_eq!(starts.get(), 1, "no retry per tick");

    let control = config("mcp-enabled: true\nmcp-mode: control\n");
    assert!(
        follower
            .follow(&control, Access::Available, &en(), fail)
            .is_some(),
        "a config change retries once"
    );
    assert_eq!(starts.get(), 2);
    assert!(
        follower
            .follow(&control, Access::Available, &en(), fail)
            .is_none()
    );
    assert_eq!(starts.get(), 2);
}

/// The switch turned on over a stored "on" changes no value: the follower tries again because
/// it was asked, and a start that works is seen as running.
#[test]
fn a_failed_start_is_tried_again_on_request() {
    use tessera_pro::mcp::listener::{McpFollower, McpHostError};
    use tessera_ui::preferences::McpListenerState as State;
    let dir = tempfile::tempdir().unwrap();
    let on = config("mcp-enabled: true\n");
    let fail = |_: Policy| Err(McpHostError::Ipc(ipc::IpcError::NoRuntimeDir));
    let mut follower = McpFollower::default();
    follower.follow(&on, Access::Available, &en(), fail);
    assert!(follower.failure().is_some());

    follower.retry();
    assert!(
        follower
            .follow(&on, Access::Available, &en(), fail)
            .is_some(),
        "a retry that fails is reported"
    );
    assert_eq!(follower.state(), State::Failed);

    follower.retry();
    assert!(
        follower
            .follow(&on, Access::Available, &en(), follower_start(dir.path()))
            .is_none()
    );
    assert_eq!(follower.state(), State::Running);
    assert_eq!(follower.failure(), None);

    follower.retry();
    follower.follow(&on, Access::Available, &en(), |_| {
        unreachable!("a running listener is not started again")
    });
}

#[test]
fn turning_mcp_off_after_a_failed_start_stops_the_retries() {
    use tessera_pro::mcp::listener::{McpFollower, McpHostError};
    use tessera_ui::preferences::McpListenerState as State;
    let mut follower = McpFollower::default();
    follower.follow(
        &config("mcp-enabled: true\n"),
        Access::Available,
        &en(),
        |_| Err(McpHostError::Ipc(ipc::IpcError::NoRuntimeDir)),
    );
    follower.retry();
    follower.follow(&config(""), Access::Available, &en(), |_| {
        unreachable!("MCP is off")
    });
    assert_eq!(follower.state(), State::Stopped);
    assert_eq!(follower.failure(), None);
}

/// What the log printed, warnings and up, while `emit` ran.
fn logged(emit: impl FnOnce()) -> String {
    let buffer = LogCapture::default();
    let writer = buffer.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::WARN)
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    tracing::subscriber::with_default(subscriber, emit);
    buffer.text()
}

#[test]
fn an_unknown_allowed_tool_is_warned_once_not_on_every_tick() {
    use tessera_pro::mcp::listener::{McpFollower, McpHostError};
    let fail = |_: Policy| -> Result<McpHost, McpHostError> {
        Err(McpHostError::Ipc(ipc::IpcError::NoRuntimeDir))
    };
    let mentions = |log: &str, name: &str| log.lines().filter(|line| line.contains(name)).count();

    let typo = config("mcp-enabled: true\nmcp-allowed-tools: [no_such_tool]\n");
    let mut follower = McpFollower::default();
    let log = logged(|| {
        for _ in 0..6 {
            follower.follow(&typo, Access::Available, &en(), fail);
        }
    });
    assert_eq!(
        mentions(&log, "no_such_tool"),
        1,
        "once, not per tick: {log}"
    );

    // Another list is another change: warned about once more.
    let other = config("mcp-enabled: true\nmcp-allowed-tools: [still_no_tool]\n");
    let log = logged(|| {
        for _ in 0..3 {
            follower.follow(&other, Access::Available, &en(), fail);
        }
    });
    assert_eq!(mentions(&log, "still_no_tool"), 1, "{log}");
    assert_eq!(mentions(&log, "no_such_tool"), 0, "{log}");

    // No listener is wanted while MCP is off, so there is nothing to warn about.
    let off = config("mcp-allowed-tools: [no_such_tool]\n");
    let mut idle = McpFollower::default();
    let log = logged(|| {
        for _ in 0..3 {
            idle.follow(&off, Access::Available, &en(), |_| {
                unreachable!("a disabled listener never starts")
            });
        }
    });
    assert_eq!(mentions(&log, "no_such_tool"), 0, "{log}");
}

#[test]
fn an_agent_connecting_or_leaving_is_announced_at_most_every_five_seconds() {
    use tessera_pro::mcp::listener::McpFollower;
    let dir = tempfile::tempdir().unwrap();
    let mut follower = McpFollower::default();
    follower.follow(
        &config("mcp-enabled: true\n"),
        Access::Available,
        &en(),
        follower_start(dir.path()),
    );
    let t0 = Instant::now();
    assert_eq!(follower.agent_notice(t0), None, "nobody is connected yet");

    let wire = Wire::connect(dir.path());
    wait_agents(follower.host().unwrap(), 1);
    assert_eq!(follower.agent_notice(t0), Some(1));
    assert_eq!(follower.agent_notice(t0), None, "said once");

    drop(wire);
    wait_agents(follower.host().unwrap(), 0);
    assert_eq!(
        follower.agent_notice(t0 + Duration::from_secs(1)),
        None,
        "rate limited"
    );
    assert_eq!(follower.agent_notice(t0 + Duration::from_secs(6)), Some(0));
}

#[test]
fn a_taken_endpoint_fails_before_the_listener_is_announced() {
    let dir = tempfile::tempdir().unwrap();
    let _first = start(dir.path(), Policy::read_only());
    let mut follower = tessera_pro::mcp::listener::McpFollower::default();
    let failure = follower.follow(
        &config("mcp-enabled: true\n"),
        Access::Available,
        &en(),
        follower_start(dir.path()),
    );
    assert!(failure.is_some());
    assert!(follower.host().is_none());
    assert_eq!(
        follower.state(),
        tessera_ui::preferences::McpListenerState::Failed
    );
}
