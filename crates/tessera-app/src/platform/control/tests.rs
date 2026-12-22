// SPDX-License-Identifier: GPL-3.0-or-later
use super::{ControlPort, ControlReply, WireCommand, send_control_request_in, send_wire_command};
use tessera_control::{Request, Response};

#[test]
fn every_sync_command_round_trips_the_wire_line() {
    let commands = [
        WireCommand::ReadSync,
        WireCommand::SetSyncFolder {
            folder: "/home/me/Dropbox".to_owned(),
        },
        WireCommand::DisableSync,
        WireCommand::SyncNow,
        WireCommand::ResolveSyncConflict {
            key: "layouts/a.js".to_owned(),
            take_remote: true,
        },
    ];
    for command in commands {
        let line = command.to_json_line(Some("t"));
        let (token, parsed) = WireCommand::parse_line(&line).expect("the line parses");
        assert_eq!(token.as_deref(), Some("t"));
        assert_eq!(parsed.to_json_line(Some("t")), line);
    }
}

/// The secret follows from nothing that another user can read: two starts share none.
#[test]
fn the_secret_of_the_port_is_random() {
    let (first, second) = (
        super::transport::secret().expect("randomness"),
        super::transport::secret().expect("randomness"),
    );

    assert!(first != second, "two starts share the secret");
    assert_eq!(first.len(), 32, "128 bits as hexadecimal digits");
}

/// Only the whole secret opens the port, for a command and for a session alike.
#[rstest::rstest]
#[case::the_secret(Some("0a1b"), true)]
#[case::another_of_its_length(Some("0a1c"), false)]
#[case::its_start(Some("0a1"), false)]
#[case::longer(Some("0a1b0"), false)]
#[case::empty(Some(""), false)]
#[case::none(None, false)]
fn only_the_secret_opens_the_port(#[case] token: Option<&str>, #[case] admitted: bool) {
    let (sender, _jobs) = std::sync::mpsc::sync_channel(1);
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let asked = std::sync::atomic::AtomicBool::new(false);
    let line = WireCommand::OpenPreferences.to_json_line(token);

    let reply = super::handle_client_line(&line, Some("0a1b"), &sender, &waker, &asked);

    assert_eq!(reply.ok, admitted);
    assert_eq!(
        asked.into_inner(),
        admitted,
        "a refused request runs nothing"
    );
    let session = WireCommand::PreferencesSession.to_json_line(token);
    assert_eq!(super::opens_session(&session, Some("0a1b")), admitted);
}

/// Nothing of a request is read before its secret is right: reading a large one costs memory.
#[rstest::rstest]
#[case::another_shape(r#"[{"":0},{"":0}]"#)]
#[case::an_unknown_command(r#"{"op":"nothing","token":"0a1c"}"#)]
#[case::no_json("nope")]
fn a_request_without_the_secret_is_refused_unread(#[case] line: &str) {
    let (sender, _jobs) = std::sync::mpsc::sync_channel(1);
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let asked = std::sync::atomic::AtomicBool::new(false);

    let reply = super::handle_client_line(line, Some("0a1b"), &sender, &waker, &asked);

    assert_eq!(reply.error.as_deref(), Some("unauthorized control request"));
}

/// The folder and the socket are closed to other users, also when the folder was open.
#[cfg(unix)]
#[test]
fn the_socket_and_its_folder_are_closed_to_other_users() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().expect("runtime directory");
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o777)).unwrap();
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let _port = ControlPort::start_in(dir.path(), waker);
    let mode = |path: &std::path::Path| std::fs::metadata(path).unwrap().permissions().mode();

    assert_eq!(mode(dir.path()) & 0o777, 0o700);
    assert_eq!(
        mode(&dir.path().join("tessera-control.sock")) & 0o777,
        0o600
    );
}

/// A connection to the port in `dir` that has sent `line`, and reads for ten seconds at most.
fn client(dir: &std::path::Path, line: &str) -> super::transport::ControlStream {
    use std::io::Write;
    let (mut stream, _) = super::transport::connect(dir).expect("the port listens");
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(10)))
        .expect("a bounded read");
    stream.write_all(line.as_bytes()).expect("writes");
    stream
}

/// Clients that say nothing, or stop in the middle of a request, take no turn from the others.
#[rstest::rstest]
#[case::one_that_says_nothing(1, "")]
#[case::one_that_sends_half_a_request(1, "{\"op\":\"open_pre")]
#[case::more_than_the_port_lets_wait(crate::platform::control::transport::WAITING + 1, "{")]
fn a_client_that_never_finishes_its_request_blocks_nobody(
    #[case] clients: usize,
    #[case] sent: &str,
) {
    let dir = tempfile::tempdir().expect("runtime directory");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let port = ControlPort::start_in(dir.path(), waker);
    let _held: Vec<_> = (0..clients).map(|_| client(dir.path(), sent)).collect();
    let asked = std::time::Instant::now();

    let reply = send_wire_command(dir.path(), WireCommand::OpenPreferences)
        .expect("the control port answers");

    assert!(reply.ok, "{reply:?}");
    assert!(port.take_open_preferences());
    assert!(
        asked.elapsed() < super::CONTROL_TIMEOUT / 2,
        "the command waited for a client that says nothing: {:?}",
        asked.elapsed()
    );
}

/// The port keeps few connections that never said what they want: the oldest one goes.
#[test]
fn the_oldest_silent_client_makes_room_for_a_new_one() {
    use std::io::Read;
    let dir = tempfile::tempdir().expect("runtime directory");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let _port = ControlPort::start_in(dir.path(), waker);
    let mut oldest = client(dir.path(), "");
    let asked = std::time::Instant::now();
    let _held: Vec<_> = (0..super::transport::WAITING)
        .map(|_| client(dir.path(), ""))
        .collect();

    let _ = oldest.read(&mut [0]);

    assert!(
        asked.elapsed() < super::CONTROL_TIMEOUT / 2,
        "the oldest connection stayed open"
    );
}

/// A client that never reads its answer holds its own connection, not the port.
#[test]
fn a_client_that_never_reads_its_answer_blocks_nobody() {
    let dir = tempfile::tempdir().expect("runtime directory");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let port = ControlPort::start_in(dir.path(), waker);
    let (_, token) = super::transport::connect(dir.path()).expect("the port listens");
    let line = WireCommand::ReadProfiles.to_json_line(token.as_deref());
    let _deaf = client(dir.path(), &format!("{line}\n"));
    let job = port
        .receiver
        .as_ref()
        .expect("the port listens")
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("the request reaches the session");
    let more_than_a_socket_holds = "x".repeat(16 * 1024 * 1024);
    job.reply
        .send(Response::Json(serde_json::json!({
            "ok": true,
            "profiles": more_than_a_socket_holds,
        })))
        .expect("the connection waits");
    let asked = std::time::Instant::now();

    let reply = send_wire_command(dir.path(), WireCommand::OpenPreferences)
        .expect("the control port answers");

    assert!(reply.ok, "{reply:?}");
    assert!(
        asked.elapsed() < super::CONTROL_TIMEOUT / 2,
        "the command waited for a client that never reads: {:?}",
        asked.elapsed()
    );
}

/// A client that never reads keeps its place until its time is over, so such clients cannot pile
/// up beyond the commands the port answers at once.
#[test]
fn clients_that_never_read_count_among_the_commands_in_progress() {
    let dir = tempfile::tempdir().expect("runtime directory");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let port = ControlPort::start_in(dir.path(), waker);
    let jobs = port.receiver.as_ref().expect("the port listens");
    let (_, token) = super::transport::connect(dir.path()).expect("the port listens");
    let line = WireCommand::ReadProfiles.to_json_line(token.as_deref());
    let more_than_a_socket_holds = "x".repeat(4 * 1024 * 1024);
    let _deaf: Vec<_> = (0..super::transport::COMMANDS)
        .map(|_| {
            let deaf = client(dir.path(), &format!("{line}\n"));
            let job = jobs
                .recv_timeout(std::time::Duration::from_secs(5))
                .expect("the request reaches the session");
            job.reply
                .send(Response::Json(serde_json::json!({
                    "ok": true,
                    "profiles": more_than_a_socket_holds,
                })))
                .expect("the connection waits");
            deaf
        })
        .collect();

    let reply = send_wire_command(dir.path(), WireCommand::OpenPreferences)
        .expect("the control port answers");

    assert_eq!(reply.error.as_deref(), Some("daemon busy"));
}

/// A byte now and then does not buy more time: the limit counts from the connection.
#[test]
fn a_client_that_sends_byte_by_byte_is_closed_at_the_time_limit() {
    use std::io::{ErrorKind, Read, Write};
    let dir = tempfile::tempdir().expect("runtime directory");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let _port = ControlPort::start_in(dir.path(), waker);
    let connected = std::time::Instant::now();
    let mut slow = client(dir.path(), "{");
    slow.set_read_timeout(Some(super::CONTROL_TIMEOUT / 20))
        .expect("a bounded read");

    // The read ends at its timeout while the port waits, and at once when the port closed.
    while slow.write_all(b" ").is_ok()
        && slow
            .read(&mut [0])
            .is_err_and(|error| matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut))
    {
        assert!(
            connected.elapsed() < super::CONTROL_TIMEOUT * 2,
            "every byte bought the client more time"
        );
    }
}

/// A request without an end is dropped at the size limit, not kept in memory.
#[test]
fn a_request_without_an_end_is_dropped_at_the_limit() {
    use std::io::{Read, Write};
    let dir = tempfile::tempdir().expect("runtime directory");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let _port = ControlPort::start_in(dir.path(), waker);
    let mut endless = client(dir.path(), "");
    endless
        .set_write_timeout(Some(std::time::Duration::from_secs(10)))
        .expect("a bounded write");
    let chunk = [b'x'; 64 * 1024];

    let sent = (0..64)
        .take_while(|_| endless.write_all(&chunk).is_ok())
        .count();

    let mut answer = Vec::new();
    let _ = endless.read_to_end(&mut answer);
    assert!(sent < 64, "the port took a request of four megabytes");
    assert!(answer.is_empty(), "a request without an end has no answer");
}

#[test]
fn a_reply_keeps_the_answer_beyond_its_known_fields() {
    let reply =
        ControlReply::from_json_str(r#"{"ok":true,"sync":{"enabled":true}}"#).expect("a reply");

    let echoed = ControlReply::from_json_str(&reply.to_json_value().to_string()).expect("a reply");

    assert!(echoed.ok);
    assert_eq!(
        echoed.body.and_then(|body| body.get("sync").cloned()),
        Some(serde_json::json!({ "enabled": true }))
    );
}

#[test]
fn a_second_start_asks_the_running_instance_to_open_preferences_once() {
    let dir = tempfile::tempdir().expect("runtime directory");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let port = ControlPort::start_in(dir.path(), waker);
    assert!(!port.take_open_preferences(), "nothing asked yet");

    let reply = send_wire_command(dir.path(), WireCommand::OpenPreferences)
        .expect("the control port answers");

    assert!(reply.ok, "the request is accepted: {reply:?}");
    assert_eq!(reply.action.as_deref(), Some("open_preferences"));
    assert!(
        port.take_open_preferences(),
        "the instance is asked to open Preferences"
    );
    assert!(!port.take_open_preferences(), "one request opens it once");
}

#[test]
fn layout_suggestions_cross_the_control_port_with_their_report() {
    let dir = tempfile::tempdir().expect("runtime directory");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let port = ControlPort::start_in(dir.path(), waker);
    let runtime_dir = dir.path().to_owned();
    let client = std::thread::spawn(move || {
        super::send_control_request_in(
            &runtime_dir,
            Request::Local(tessera_control::LocalRequest::ReadLayoutSuggestions),
        )
    });

    let job = port
        .receiver
        .as_ref()
        .expect("the port is listening")
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("the request reaches the session");
    assert_eq!(
        job.request,
        Request::Local(tessera_control::LocalRequest::ReadLayoutSuggestions)
    );
    let report = serde_json::json!([{ "output": "dp-1", "suggestion": "row" }]);
    let _ = job.reply.send(Response::Json(
        serde_json::json!({ "ok": true, "outputs": report }),
    ));

    let reply = client
        .join()
        .expect("the client thread ends")
        .expect("the control port answers");
    assert!(reply.ok, "{reply:?}");
    assert_eq!(reply.outputs, Some(report));
}

/// Sends `request` from a client thread and answers the job the daemon receives with `answer`.
fn round_trip(
    request: Request,
    answer: serde_json::Value,
) -> (Request, Result<super::ControlReply, crate::AppError>) {
    let dir = tempfile::tempdir().expect("runtime directory");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let port = ControlPort::start_in(dir.path(), waker);
    let path = dir.path().to_owned();
    let client = std::thread::spawn(move || send_control_request_in(&path, request));
    let job = port
        .receiver
        .as_ref()
        .expect("the port listens")
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("the daemon receives the request");
    job.reply
        .send(Response::Json(answer))
        .expect("the client waits");
    (job.request, client.join().expect("the client ends"))
}

#[test]
fn the_profile_requests_reach_the_daemon_and_carry_its_whole_answer() {
    let report = serde_json::json!({ "profiles": [{ "name": "work" }], "active": "work" });
    let (request, reply) = round_trip(
        Request::Local(tessera_control::LocalRequest::ReadProfiles),
        report.clone(),
    );
    assert!(matches!(
        request,
        Request::Local(tessera_control::LocalRequest::ReadProfiles)
    ));
    let reply = reply.expect("the control port answers");
    assert_eq!(
        reply.body.as_ref().and_then(|body| body.get("profiles")),
        report.get("profiles")
    );
    assert_eq!(
        reply.body.as_ref().and_then(|body| body.get("active")),
        report.get("active")
    );

    let (request, _) = round_trip(
        Request::Local(tessera_control::LocalRequest::UseProfile(Some(
            "work".to_owned(),
        ))),
        serde_json::json!({ "ok": true, "active": "work" }),
    );
    assert!(
        matches!(request, Request::Local(tessera_control::LocalRequest::UseProfile(Some(name))) if name == "work")
    );

    let (request, reply) = round_trip(
        Request::Local(tessera_control::LocalRequest::UseProfile(None)),
        serde_json::json!({ "ok": true, "active": null }),
    );
    assert!(matches!(
        request,
        Request::Local(tessera_control::LocalRequest::UseProfile(None))
    ));
    assert!(reply.expect("the control port answers").ok);
}

#[test]
fn the_session_requests_reach_the_daemon_and_carry_its_whole_answer() {
    let report = serde_json::json!({
        "ok": true,
        "sessions": [{ "name": "work", "saved_at_unix": 7, "entries": 2 }],
        "restoring": false,
    });
    let (request, reply) = round_trip(
        Request::Local(tessera_control::LocalRequest::ReadSessions),
        report.clone(),
    );
    assert!(matches!(
        request,
        Request::Local(tessera_control::LocalRequest::ReadSessions)
    ));
    let reply = reply.expect("the control port answers");
    assert!(reply.ok);
    assert_eq!(
        reply.body.as_ref().and_then(|body| body.get("sessions")),
        report.get("sessions")
    );

    let ok = serde_json::json!({ "ok": true });
    for request in [
        Request::Local(tessera_control::LocalRequest::SaveSession {
            name: "work".into(),
            replace: true,
        }),
        Request::Local(tessera_control::LocalRequest::RestoreSession {
            name: "work".into(),
            launch: true,
        }),
        Request::Local(tessera_control::LocalRequest::DeleteSession {
            name: "work".into(),
            force: true,
        }),
        Request::Local(tessera_control::LocalRequest::RenameSession {
            from: "work".into(),
            to: "home".into(),
        }),
    ] {
        let (received, reply) = round_trip(request.clone(), ok.clone());
        assert_eq!(received, request);
        assert!(reply.expect("the control port answers").ok);
    }
}

#[test]
fn a_licence_reload_crosses_the_wire() {
    let line = WireCommand::ReloadAccess.to_json_line(Some("t"));
    let (token, command) = WireCommand::parse_line(&line).expect("a known command");
    assert_eq!(token.as_deref(), Some("t"));
    assert!(matches!(command, WireCommand::ReloadAccess));
}

#[test]
fn a_reply_keeps_the_error_id_and_the_licence_report() {
    let reply = ControlReply::from_json_str(
        r#"{"ok":false,"error":"error-pro-required","error_id":"error-pro-required","license":{"status":"free"},"exit_status":4}"#,
    )
    .expect("a reply");
    assert_eq!(reply.error_id.as_deref(), Some("error-pro-required"));
    assert_eq!(reply.license, Some(serde_json::json!({"status": "free"})));
    let error = reply.into_error("fallback");
    assert_eq!(error.message_id(), tessera_i18n::ids::ERROR_PRO_REQUIRED);
    assert_eq!(error.exit_code(), 4);
    let round = ControlReply::from_json_str(&reply_json(
        &ControlReply::from_json_str(
            r#"{"ok":false,"error_id":"error-pro-required","license":{"status":"free"},"exit_status":4}"#,
        )
        .expect("a reply"),
    ))
    .expect("a reply");
    assert_eq!(round.error_id.as_deref(), Some("error-pro-required"));
    assert_eq!(round.license, Some(serde_json::json!({"status": "free"})));
    assert_eq!(round.exit_status, Some(4));
}

#[test]
fn a_reply_without_an_error_id_is_a_command_failure() {
    let reply = ControlReply::from_json_str(r#"{"ok":false,"error":"boom"}"#).expect("a reply");
    let error = reply.into_error("fallback");
    assert_eq!(error.message_id(), crate::message_ids::COMMAND);
    assert_eq!(error.exit_code(), 1);
}

fn reply_json(reply: &ControlReply) -> String {
    reply.to_json_value().to_string()
}

#[test]
fn stopping_the_port_ends_the_blocked_listener_without_polling() {
    let dir = tempfile::tempdir().expect("runtime directory");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let mut port = ControlPort::start_in(dir.path(), waker);

    let listener = port.shutdown().expect("the listener thread is running");

    listener
        .join()
        .expect("stopping wakes the blocked accept and the listener ends");
}

#[test]
fn the_reconciliation_read_reaches_the_daemon_and_carries_its_view() {
    let view = serde_json::json!({ "pending": [2], "orders": [], "resync_required": false });
    let (request, reply) = round_trip(
        Request::Read(tessera_control::ReadRequest::ReadReconciliation),
        view.clone(),
    );
    assert!(matches!(
        request,
        Request::Read(tessera_control::ReadRequest::ReadReconciliation)
    ));
    let body = reply.expect("the control port answers").body;
    assert_eq!(
        body.as_ref().and_then(|body| body.get("pending")),
        view.get("pending")
    );
}
