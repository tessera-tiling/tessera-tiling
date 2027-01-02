// SPDX-License-Identifier: Elastic-2.0
use serde_json::json;
use tessera_app::FeatureGate;

use super::*;

fn pro() -> tessera_app::LicenseState {
    tessera_app::uniform_state(FeatureGate::Available)
}

fn free() -> tessera_app::LicenseState {
    tessera_app::uniform_state(FeatureGate::Locked)
}

fn reply(body: &Value) -> ControlReply {
    let text = |key: &str| body.get(key).and_then(Value::as_str).map(str::to_owned);
    ControlReply {
        ok: body.get("ok").and_then(Value::as_bool).unwrap_or(false),
        error: text("error"),
        error_id: text("error_id"),
        exit_status: body
            .get("exit_status")
            .and_then(Value::as_u64)
            .and_then(|status| u8::try_from(status).ok()),
        body: Some(body.clone()),
        ..ControlReply::default()
    }
}

struct Run {
    sent: Vec<Request>,
    pauses: usize,
    result: Result<(), AppError>,
    out: String,
}

/// Runs `action` against a daemon that answers each request with the next of `answers`,
/// repeating the last one.
fn run(
    action: SessionAction,
    json: bool,
    access: &tessera_app::LicenseState,
    answers: &[Value],
) -> Run {
    let localizer = Localizer::with_locale("en");
    let mut out = Vec::new();
    let mut sent = Vec::new();
    let mut pauses = 0;
    let result = run_with(
        &action,
        json,
        &mut out,
        &localizer,
        &tessera_app::NoLicense,
        access,
        |request| {
            let answer = &answers[sent.len().min(answers.len() - 1)];
            sent.push(request);
            Ok(reply(answer))
        },
        || pauses += 1,
    );
    Run {
        sent,
        pauses,
        result,
        out: String::from_utf8(out).expect("utf-8 output"),
    }
}

fn work() -> String {
    "work".to_owned()
}

#[test]
fn save_restore_and_rename_without_pro_are_refused_before_connecting() {
    let cases = [
        (free(), ids::ERROR_COMMAND_UNAVAILABLE, 1),
        (
            tessera_app::uniform_state(FeatureGate::Unsupported),
            ids::ERROR_COMMAND_UNAVAILABLE,
            1,
        ),
    ];
    for (access, id, exit) in cases {
        for action in [
            SessionAction::Save {
                name: work(),
                replace: false,
            },
            SessionAction::Restore {
                name: work(),
                no_launch: false,
            },
            SessionAction::Rename {
                from: work(),
                to: "home".to_owned(),
            },
        ] {
            let run = run(action, false, &access, &[json!({ "ok": true })]);
            let error = run.result.expect_err("refused without Pro");
            assert!(run.sent.is_empty(), "nothing is sent");
            assert_eq!(error.message_id(), id);
            assert_eq!(error.exit_code(), exit);
        }
    }
}

#[test]
fn list_show_and_delete_work_without_pro() {
    let listed = json!({ "ok": true, "restoring": false, "sessions": [
        { "name": "work", "saved_at_unix": 1, "entries": 2, "apps": ["firefox", "foot"] },
    ] });
    for action in [
        SessionAction::List,
        SessionAction::Show { name: work() },
        SessionAction::Delete {
            name: work(),
            force: true,
        },
    ] {
        let run = run(action, false, &free(), std::slice::from_ref(&listed));
        run.result.expect("free action");
        assert_eq!(run.sent.len(), 1);
    }
    let delete = run(
        SessionAction::Delete {
            name: work(),
            force: true,
        },
        false,
        &free(),
        &[json!({ "ok": true })],
    );
    assert_eq!(
        delete.sent,
        vec![Request::Local(
            tessera_control::LocalRequest::DeleteSession {
                name: work(),
                force: true
            }
        )]
    );
}

#[test]
fn the_list_names_each_session_with_its_windows_or_its_error() {
    crate::i18n::register();
    let listed = json!({ "ok": true, "restoring": false, "sessions": [
        { "name": "home", "saved_at_unix": 1, "entries": 1, "apps": ["foot"] },
        { "name": "work", "error": "unreadable", "error_id": "error-session-corrupt" },
    ] });
    let run = run(SessionAction::List, false, &pro(), &[listed]);
    run.result.expect("listed");
    assert_eq!(run.out, "home  1 window\nwork  unreadable\n");

    let empty = self::run(
        SessionAction::List,
        false,
        &pro(),
        &[json!({ "ok": true, "restoring": false, "sessions": [] })],
    );
    assert_eq!(empty.out, "No window sessions are saved.\n");
}

#[test]
fn show_lists_the_applications_of_one_session() {
    crate::i18n::register();
    let listed = json!({ "ok": true, "restoring": false, "sessions": [
        { "name": "work", "saved_at_unix": 1, "entries": 2, "apps": ["firefox", "foot"] },
    ] });
    let shown = run(
        SessionAction::Show { name: work() },
        false,
        &pro(),
        std::slice::from_ref(&listed),
    );
    shown.result.expect("shown");
    assert_eq!(shown.out, "work  2 windows\n  firefox\n  foot\n");

    let missing = run(
        SessionAction::Show {
            name: "home".to_owned(),
        },
        false,
        &pro(),
        &[listed],
    );
    assert_eq!(
        missing.result.expect_err("no such session").message_id(),
        ids::ERROR_SESSION_NOT_FOUND
    );
}

fn restoring(report: Value) -> [Value; 4] {
    [
        json!({ "ok": true }),
        json!({ "ok": true, "restoring": true, "sessions": [], "report": null }),
        json!({ "ok": true, "restoring": true, "sessions": [], "report": null }),
        json!({ "ok": true, "restoring": false, "sessions": [], "report": report }),
    ]
}

#[test]
fn a_restore_rejects_a_superseded_or_missing_report_before_printing() {
    crate::i18n::register();
    for report in [
        json!({"name":"home","complete":true,"entries":[{"app":"other","outcome":"already_placed"}]}),
        Value::Null,
    ] {
        for json in [false, true] {
            let run = run(
                SessionAction::Restore {
                    name: work(),
                    no_launch: true,
                },
                json,
                &pro(),
                &restoring(report.clone()),
            );
            assert_eq!(
                run.result.unwrap_err().message_id(),
                ids::ERROR_APP_OPERATION_SUPERSEDED
            );
            assert_eq!(run.out, "");
        }
    }
}

#[test]
fn a_restore_waits_for_the_daemon_and_prints_its_report() {
    crate::i18n::register();
    let report = json!({ "name": "work", "complete": true, "entries": [
        { "app": "firefox", "outcome": "already_placed" },
        { "app": "foot", "outcome": "launched_and_placed" },
    ] });
    let run = run(
        SessionAction::Restore {
            name: work(),
            no_launch: true,
        },
        false,
        &pro(),
        &restoring(report),
    );
    run.result.expect("every window in place");
    assert_eq!(
        run.sent[0],
        Request::Local(tessera_control::LocalRequest::RestoreSession {
            name: work(),
            launch: false
        })
    );
    assert_eq!(run.sent.len(), 4, "asked until the restore ended");
    assert_eq!(run.pauses, 2);
    assert_eq!(
        run.out,
        "firefox  Already in place\nfoot  Launched and placed\nSession restored: work\n"
    );
}

#[test]
fn a_partial_restore_prints_the_report_and_ends_with_its_own_status() {
    crate::i18n::register();
    let report = json!({ "name": "work", "complete": false, "entries": [
        { "app": "firefox", "outcome": "placed" },
        { "app": "foot", "outcome": "timed_out" },
        { "app": "notes", "outcome": "moved_by_user" },
    ] });
    let run = run(
        SessionAction::Restore {
            name: work(),
            no_launch: false,
        },
        false,
        &pro(),
        &restoring(report),
    );
    let error = run.result.expect_err("one window is missing");
    assert_eq!(error.message_id(), ids::ERROR_SESSION_PARTIAL);
    assert_eq!(error.exit_code(), 5);
    assert_eq!(
        run.out,
        "firefox  Placed\nfoot  Did not appear in time\nnotes  You moved this window, so it stays where you put it.\n"
    );
}

#[test]
fn a_restore_the_daemon_never_finishes_gives_up() {
    let answers = [
        json!({ "ok": true }),
        json!({ "ok": true, "restoring": true, "sessions": [] }),
    ];
    let run = run(
        SessionAction::Restore {
            name: work(),
            no_launch: false,
        },
        false,
        &pro(),
        &answers,
    );
    assert_eq!(
        run.result.expect_err("still restoring").message_id(),
        ids::ERROR_SESSION_BUSY
    );
    assert_eq!(run.pauses, POLLS as usize);
}

#[test]
fn a_daemon_refusal_ends_the_command_with_its_error() {
    let run = run(
        SessionAction::Save {
            name: work(),
            replace: false,
        },
        false,
        &pro(),
        &[
            json!({ "ok": false, "error": "error-session-exists", "error_id": "error-session-exists" }),
        ],
    );
    assert_eq!(
        run.result.expect_err("refused").message_id(),
        ids::ERROR_SESSION_EXISTS
    );
}

#[test]
fn json_prints_the_daemon_answer() {
    let listed = json!({ "ok": true, "restoring": false, "sessions": [] });
    let run = run(
        SessionAction::List,
        true,
        &pro(),
        std::slice::from_ref(&listed),
    );
    run.result.expect("listed");
    assert_eq!(run.out, format!("{listed}\n"));
}

#[test]
fn a_restore_names_what_became_of_each_application() {
    use tessera_core::saved_session::RestoreOutcome;
    let outcomes = [
        (RestoreOutcome::NotRunning, "Not running"),
        (RestoreOutcome::NotLaunchable, "Not found to launch"),
        (
            RestoreOutcome::Unmanaged,
            "Not an application window; skipped",
        ),
        (
            RestoreOutcome::Failed {
                error: "error-session-launch-failed".into(),
            },
            "Could not be placed",
        ),
    ];
    crate::i18n::register();
    for (outcome, text) in outcomes {
        let mut entry = serde_json::to_value(outcome).unwrap();
        entry["app"] = "gimp".into();
        let report = json!({ "name": "work", "complete": false, "entries": [entry] });
        let answers = [
            json!({ "ok": true }),
            json!({ "ok": true, "restoring": false, "sessions": [], "report": report }),
        ];
        let restore = SessionAction::Restore {
            name: work(),
            no_launch: true,
        };

        let run = run(restore, false, &pro(), &answers);

        assert_eq!(run.out, format!("gimp  {text}\n"));
        assert_eq!(run.result.unwrap_err().exit_code(), 5);
    }
}
