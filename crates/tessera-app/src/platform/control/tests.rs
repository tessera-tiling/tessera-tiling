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
