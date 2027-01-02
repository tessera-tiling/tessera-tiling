// SPDX-License-Identifier: Elastic-2.0
use std::cell::Cell;
#[cfg(unix)]
use std::io::{BufRead, BufReader};
use std::io::{Cursor, Write};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tessera_app::{AppError, CliContribution};
use tessera_app_test_support::assert_eq;
use tessera_i18n::{Localizer, ids};
use tessera_pro::access::{FeatureAccess, FreeReason, ProStatus};
use tessera_pro::mcp_cli::McpSubcommand;
use tessera_pro::{LicenseSource, PRO_REQUIRED_EXIT, ProLicense};

/// The Pro licence with no key file: the access each test passes decides alone.
fn license() -> ProLicense {
    ProLicense::new(LicenseSource::of(None))
}

fn licensed() -> FeatureAccess {
    FeatureAccess::offered(ProStatus::Licensed { holder: None })
}

fn enabled_config(dir: &Path) -> std::path::PathBuf {
    let config = dir.join("tessera.yml");
    std::fs::write(&config, "mcp-enabled: true\n").unwrap();
    config
}

/// Output the bridge writes, readable after the bridge returns.
#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl Write for Captured {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn bridge(
    config: &Path,
    runtime: &Path,
    access: &FeatureAccess,
    reload: impl FnMut() -> bool,
    output: Captured,
) -> Result<(), AppError> {
    tessera_pro::mcp_cli::bridge::run_with(
        || config.to_owned(),
        &crate::mcp_wire::endpoint(runtime),
        &license(),
        || Ok(access.state()),
        reload,
        &Localizer::with_locale("en"),
        Cursor::new(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}\n".to_vec()),
        output,
    )
}

#[test]
fn disabled_mcp_fails_before_runtime_socket_access() {
    let directory = tempfile::tempdir().unwrap();
    let config = directory.path().join("tessera.yml");
    std::fs::write(&config, "mcp-enabled: false\n").unwrap();

    let error = tessera_pro::mcp_cli::bridge::run_with(
        || config.clone(),
        &crate::mcp_wire::endpoint(directory.path()),
        &license(),
        || Ok(licensed().state()),
        || true,
        &Localizer::with_locale("en"),
        Cursor::new(Vec::<u8>::new()),
        Vec::<u8>::new(),
    )
    .unwrap_err();

    assert_eq!(error.message_id(), tessera_i18n::ids::CLI_MCP_DISABLED);
}

#[test]
#[cfg(unix)]
fn a_running_bridge_reads_the_configuration_after_it_moves() {
    let directory = tempfile::tempdir().unwrap();
    let former = enabled_config(directory.path());
    let current = directory.path().join("current/tessera.yml");
    let socket = crate::mcp_wire::endpoint(directory.path());
    let listener = tessera_mcp::ipc::bind(&socket).unwrap();
    let (closed, connection_closed) = std::sync::mpsc::channel();
    let daemon = std::thread::spawn(move || {
        for id in [1, 2] {
            let (stream, _) = listener.accept().unwrap();
            BufReader::new(&stream)
                .read_line(&mut String::new())
                .unwrap();
            writeln!(
                &stream,
                "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{{}}}}"
            )
            .unwrap();
            drop(stream);
            closed.send(()).unwrap();
        }
    });
    let (mut agent, stdin) = std::os::unix::net::UnixStream::pair().unwrap();
    let (stdout, answers) = std::os::unix::net::UnixStream::pair().unwrap();
    let served_former = former.clone();
    let served_current = current.clone();
    let runtime = directory.path().to_owned();
    let bridge = std::thread::spawn(move || {
        tessera_pro::mcp_cli::bridge::run_with(
            || {
                if served_current.exists() {
                    served_current.clone()
                } else {
                    served_former.clone()
                }
            },
            &crate::mcp_wire::endpoint(&runtime),
            &license(),
            || Ok(licensed().state()),
            || true,
            &Localizer::with_locale("en"),
            stdin,
            stdout,
        )
    });
    let mut answers = BufReader::new(answers).lines();
    let mut ask = |id: u32| {
        writeln!(
            agent,
            "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"method\":\"ping\"}}"
        )
        .unwrap();
        let line = answers.next().expect("an answer").unwrap();
        serde_json::from_str::<serde_json::Value>(&line).unwrap()
    };

    assert_eq!(ask(1)["id"], 1);
    connection_closed.recv().unwrap();
    std::fs::create_dir_all(current.parent().unwrap()).unwrap();
    std::fs::rename(&former, &current).unwrap();
    assert_eq!(ask(2)["result"], serde_json::json!({}));
    drop(agent);
    assert_eq!(bridge.join().unwrap(), Ok(()));
    daemon.join().unwrap();
}

#[test]
fn without_a_licence_the_bridge_is_unavailable_and_asks_nothing() {
    let directory = tempfile::tempdir().unwrap();
    let config = enabled_config(directory.path());
    let reloaded = Cell::new(false);
    let error = bridge(
        &config,
        directory.path(),
        &FeatureAccess::offered(ProStatus::Free(tessera_pro::access::FreeReason::Absent)),
        || {
            reloaded.set(true);
            true
        },
        Captured::default(),
    )
    .unwrap_err();
    assert_eq!(error.message_id(), ids::ERROR_PRO_REQUIRED);
    assert_eq!(error.exit_code(), PRO_REQUIRED_EXIT);
    assert!(!reloaded.get(), "no licence reload without Pro");
}

#[test]
fn where_mcp_is_unsupported_the_bridge_is_unavailable() {
    let directory = tempfile::tempdir().unwrap();
    let config = enabled_config(directory.path());
    let error = bridge(
        &config,
        directory.path(),
        &FeatureAccess::unknown_platform(),
        || true,
        Captured::default(),
    )
    .unwrap_err();
    assert_eq!(error.message_id(), ids::ERROR_ACCESS_PLATFORM_UNAVAILABLE);
}

#[test]
#[cfg(unix)]
fn the_bridge_reloads_the_licence_and_waits_for_the_socket_that_follows() {
    let directory = tempfile::tempdir().unwrap();
    let config = enabled_config(directory.path());
    let socket = crate::mcp_wire::endpoint(directory.path());
    let output = Captured::default();
    let mut daemon = None;
    let result = bridge(
        &config,
        directory.path(),
        &licensed(),
        || {
            // The daemon binds its listener a few ticks after it answers.
            let socket = socket.clone();
            let (hold, late) = std::sync::mpsc::channel::<()>();
            daemon = Some(std::thread::spawn(move || {
                let _hold = hold;
                let _ = late.recv_timeout(Duration::from_millis(300));
                let listener = tessera_mcp::ipc::bind(&socket).unwrap();
                let (stream, _) = listener.accept().unwrap();
                let mut line = String::new();
                BufReader::new(&stream).read_line(&mut line).unwrap();
                writeln!(&stream, "{{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{{}}}}").unwrap();
            }));
            true
        },
        output.clone(),
    );
    daemon.expect("reload ran").join().unwrap();
    assert_eq!(result, Ok(()));
    assert_eq!(
        String::from_utf8(output.0.lock().unwrap().clone()).unwrap(),
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{}}\n"
    );
}

/// An agent application keeps only the command `tessera mcp`. The command finds the socket itself,
/// whatever the application gives it as `TMPDIR` and whatever an older Tessera left there.
#[test]
#[cfg(target_os = "macos")]
fn an_agent_connected_before_the_socket_moved_needs_no_new_setting() {
    use tessera_app_test_support::test_env::{is_rerun, rerun_with_env};
    if !is_rerun() {
        // Not the temporary folder of the user: its path can be too long for a socket.
        let home = tempfile::tempdir_in("/tmp").unwrap();
        let old = home.path().join("old");
        drop(tessera_mcp::ipc::bind(&crate::mcp_wire::endpoint(&old)).unwrap());
        let status = rerun_with_env(
            &[
                "--exact",
                "mcp_cli::an_agent_connected_before_the_socket_moved_needs_no_new_setting",
                "--nocapture",
            ],
            &[
                ("HOME", home.path().as_os_str()),
                ("TMPDIR", old.as_os_str()),
            ],
            &[],
        );
        return assert!(status.success(), "{status}");
    }
    let home = std::path::PathBuf::from(std::env::var_os("HOME").unwrap());
    tessera_pro::mcp::install_runtime_dir();
    let socket = tessera_mcp::ipc::endpoint().unwrap();
    let run = home.join("Library/Application Support/Tessera/Run");
    assert_eq!(socket, run.join("tessera/mcp.sock"));
    println!("socket: {}", socket.display());

    let listener = tessera_mcp::ipc::bind(&socket).unwrap();
    let daemon = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line).unwrap();
        writeln!(&stream, "{{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{{}}}}").unwrap();
    });
    let output = Captured::default();
    let result = bridge(
        &enabled_config(&home),
        &run,
        &licensed(),
        || true,
        output.clone(),
    );

    assert_eq!(result, Ok(()));
    assert!(!output.0.lock().unwrap().is_empty(), "no answer");
    daemon.join().unwrap();
}

/// The user turned MCP off while the agent idled: the call says so, and the same bridge works
/// again once MCP is on.
#[test]
#[cfg(unix)]
fn a_bridge_the_daemon_closed_says_why_it_cannot_come_back_and_returns_later() {
    let directory = tempfile::tempdir().unwrap();
    let config = enabled_config(directory.path());
    let socket = crate::mcp_wire::endpoint(directory.path());
    let listener = tessera_mcp::ipc::bind(&socket).unwrap();
    let (closed, connection_closed) = std::sync::mpsc::channel();
    // Answers one line of each connection, then closes it.
    let daemon = std::thread::spawn(move || {
        for id in [1, 3] {
            let (stream, _) = listener.accept().unwrap();
            BufReader::new(&stream)
                .read_line(&mut String::new())
                .unwrap();
            writeln!(
                &stream,
                "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"result\":{{}}}}"
            )
            .unwrap();
            drop(stream);
            closed.send(()).unwrap();
        }
    });
    let (mut agent, stdin) = std::os::unix::net::UnixStream::pair().unwrap();
    let (stdout, answers) = std::os::unix::net::UnixStream::pair().unwrap();
    let served = config.clone();
    let runtime = directory.path().to_owned();
    let bridge = std::thread::spawn(move || {
        tessera_pro::mcp_cli::bridge::run_with(
            || served.clone(),
            &crate::mcp_wire::endpoint(&runtime),
            &license(),
            || Ok(licensed().state()),
            || true,
            &Localizer::with_locale("en"),
            stdin,
            stdout,
        )
    });
    let mut answers = BufReader::new(answers).lines();
    let mut ask = |id: u32| {
        writeln!(
            agent,
            "{{\"jsonrpc\":\"2.0\",\"id\":{id},\"method\":\"ping\"}}"
        )
        .unwrap();
        let line = answers.next().expect("an answer").unwrap();
        serde_json::from_str::<serde_json::Value>(&line).unwrap()
    };

    assert_eq!(ask(1)["id"], 1);
    connection_closed.recv().unwrap();
    std::fs::write(&config, "mcp-enabled: false\n").unwrap();
    let refused = ask(2);
    assert_eq!(refused["id"], 2);
    assert_eq!(
        refused["error"]["message"],
        AppError::new(ids::CLI_MCP_DISABLED).render(&Localizer::with_locale("en"))
    );
    std::fs::write(&config, "mcp-enabled: true\n").unwrap();
    assert_eq!(ask(3)["result"], serde_json::json!({}));
    drop(agent);
    assert_eq!(bridge.join().unwrap(), Ok(()));
    daemon.join().unwrap();
}

#[test]
fn the_bridge_gives_up_on_a_socket_that_never_appears_after_two_seconds() {
    let directory = tempfile::tempdir().unwrap();
    assert_connect_timeout(directory.path());
}

#[cfg(windows)]
#[test]
fn the_bridge_retries_a_busy_pipe_for_two_seconds() {
    use tessera_mcp::bridge::{Trust, connect, runtime};
    use tessera_mcp::ipc::Listener;

    let directory = tempfile::tempdir().unwrap();
    let endpoint = crate::mcp_wire::endpoint(directory.path());
    let runtime = runtime().unwrap();
    // Without accept there is no second instance for the bridge to open.
    let (_listener, _client) = {
        let _entered = runtime.enter();
        let listener = Listener::bind(&endpoint).unwrap();
        let client = connect(&endpoint, Trust::own()).unwrap();
        (listener, client)
    };
    assert_connect_timeout(directory.path());
}

fn assert_connect_timeout(directory: &Path) {
    let config = enabled_config(directory);
    let started = Instant::now();
    let error = bridge(
        &config,
        directory,
        &licensed(),
        || true,
        Captured::default(),
    )
    .unwrap_err();
    let waited = started.elapsed();
    assert_eq!(error.message_id(), ids::CLI_MCP_DAEMON_NOT_RUNNING);
    let socket = crate::mcp_wire::endpoint(directory);
    assert_eq!(error.detail(), socket.to_str(), "the tried path is named");
    assert!(
        (Duration::from_secs(2)..Duration::from_secs(4)).contains(&waited),
        "waited {waited:?}"
    );
}

/// The directory of the user, which the listener's session names in its environment and the
/// environment of an agent application may leave out.
#[cfg(unix)]
fn runtime_dirs(directory: &Path) -> [std::path::PathBuf; 2] {
    use tessera_app::platform::runtime_dir_from;
    let of_the_user = || directory.to_owned();
    [
        runtime_dir_from(Some(directory.into()), || {
            unreachable!("the session names it")
        }),
        runtime_dir_from(None, of_the_user),
    ]
}

#[test]
#[cfg(unix)]
fn a_bridge_without_the_session_environment_finds_the_socket() {
    let directory = tempfile::tempdir().unwrap();
    let config = enabled_config(directory.path());
    let [listeners, bridges] = runtime_dirs(directory.path());
    let socket = tessera_mcp::ipc::socket_path(Some(&listeners)).unwrap();
    let listener = tessera_mcp::ipc::bind(&socket).unwrap();
    let daemon = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        BufReader::new(&stream)
            .read_line(&mut String::new())
            .unwrap();
        writeln!(&stream, "{{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{{}}}}").unwrap();
    });
    let result = bridge(&config, &bridges, &licensed(), || true, Captured::default());
    assert_eq!(result, Ok(()));
    daemon.join().unwrap();
}

/// An agent starts the bridge, so it may not ask to unlock the credential store. The daemon, which
/// listens only while Pro is active, then decides. A daemon that answers and does not listen has no
/// Pro; that no daemon runs, or that the socket is not safe, is said as it is.
#[test]
#[cfg(unix)]
fn a_bridge_that_may_not_look_at_the_seat_leaves_the_answer_to_the_daemon() {
    let directory = tempfile::tempdir().unwrap();
    let config = enabled_config(directory.path());
    let unread = FeatureAccess::offered(ProStatus::Free(FreeReason::Refused(
        "error-seat-store-locked".to_owned(),
    )));
    let listener = tessera_mcp::ipc::bind(&crate::mcp_wire::endpoint(directory.path())).unwrap();
    let daemon = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        BufReader::new(&stream)
            .read_line(&mut String::new())
            .unwrap();
        writeln!(&stream, "{{\"jsonrpc\":\"2.0\",\"id\":1,\"result\":{{}}}}").unwrap();
    });
    let run = |running| {
        bridge(
            &config,
            directory.path(),
            &unread,
            || running,
            Captured::default(),
        )
    };
    assert_eq!(run(true), Ok(()));
    daemon.join().unwrap();

    assert_eq!(run(true).unwrap_err().exit_code(), PRO_REQUIRED_EXIT);
    let error = run(false).unwrap_err();
    assert_eq!(error.message_id(), ids::CLI_MCP_DAEMON_NOT_RUNNING);

    use std::os::unix::fs::PermissionsExt;
    let socket = crate::mcp_wire::endpoint(directory.path());
    let _listener = tessera_mcp::ipc::bind(&socket).unwrap();
    let open = std::fs::Permissions::from_mode(0o755);
    std::fs::set_permissions(socket.parent().unwrap(), open).unwrap();
    let error = run(true).unwrap_err();
    assert_eq!(error.message_id(), ids::CLI_MCP_DAEMON_UNTRUSTED);
}

/// The fallback opens no way around the check of the directory.
#[test]
#[cfg(unix)]
fn a_bridge_without_the_session_environment_refuses_an_open_directory() {
    use std::os::unix::fs::PermissionsExt;
    let directory = tempfile::tempdir().unwrap();
    let config = enabled_config(directory.path());
    let [listeners, bridges] = runtime_dirs(directory.path());
    let socket = tessera_mcp::ipc::socket_path(Some(&listeners)).unwrap();
    let _listener = tessera_mcp::ipc::bind(&socket).unwrap();
    let open = std::fs::Permissions::from_mode(0o755);
    std::fs::set_permissions(socket.parent().unwrap(), open).unwrap();

    let error = bridge(&config, &bridges, &licensed(), || true, Captured::default()).unwrap_err();
    assert_eq!(error.message_id(), ids::CLI_MCP_DAEMON_UNTRUSTED);

    // The owner is asked of the same path, whoever named it.
    let owner = tessera_mcp::bridge::Trust::own().endpoint;
    let private = std::fs::Permissions::from_mode(0o700);
    std::fs::set_permissions(socket.parent().unwrap(), private).unwrap();
    let found = tessera_mcp::ipc::socket_path(Some(&bridges)).unwrap();
    tessera_mcp::ipc::verify_endpoint_as(&found, owner).unwrap();
    tessera_mcp::ipc::verify_endpoint_as(&found, owner + 1).unwrap_err();
}

/// `tessera mcp` takes no argument: a flag it would ignore is a usage error naming it.
#[rstest::rstest]
#[case::json(&["--json"])]
#[case::override_flag(&["--gap", "4"])]
#[case::operand(&["serve"])]
fn the_subcommand_rejects_any_argument(#[case] arguments: &[&str]) {
    let arguments: Vec<String> = arguments
        .iter()
        .map(|&argument| argument.to_owned())
        .collect();
    let error = McpSubcommand
        .run(&arguments, &mut Vec::new())
        .expect_err("mcp takes no argument");
    assert_eq!(error.message_id(), ids::ERROR_APP_USAGE);
    assert_eq!(error.detail(), Some(arguments[0].as_str()));
}

#[test]
fn the_subcommand_is_named_mcp() {
    assert_eq!(McpSubcommand.subcommand(), "mcp");
}

#[test]
fn three_requests_followed_by_eof_deliver_three_answers_and_success() {
    use serde_json::{Value, json};
    let dir = tempfile::tempdir().unwrap();
    let _host = crate::mcp_wire::start(dir.path(), tessera_mcp::policy::Policy::read_only());
    let lines = [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":tessera_mcp::PROTOCOL_VERSION,"capabilities":{},"clientInfo":{"name":"probe","version":"1"}}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}),
        json!({"jsonrpc":"2.0","id":3,"method":"ping","params":{}}),
    ];
    let input = lines
        .iter()
        .map(|line| format!("{line}\n"))
        .collect::<String>();
    let mut output = Vec::new();
    tessera_pro::mcp_cli::bridge::run_with(
        || enabled_config(dir.path()),
        &crate::mcp_wire::endpoint(dir.path()),
        &license(),
        || Ok(licensed().state()),
        || true,
        &Localizer::with_locale("en"),
        Cursor::new(input),
        &mut output,
    )
    .unwrap();
    let mut ids: Vec<_> = String::from_utf8(output)
        .unwrap()
        .lines()
        .map(|line| {
            let answer: Value = serde_json::from_str(line).unwrap();
            assert!(answer.get("result").is_some(), "{answer}");
            answer["id"].as_u64().unwrap()
        })
        .collect();
    ids.sort_unstable();
    assert_eq!(ids, vec![1, 2, 3]);
}
