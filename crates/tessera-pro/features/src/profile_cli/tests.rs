// SPDX-License-Identifier: Elastic-2.0
use serde_json::json;
use tessera_app::FeatureGate;
use tessera_i18n::ids;

use super::*;

fn pro() -> tessera_app::LicenseState {
    tessera_app::uniform_state(FeatureGate::Available)
}

fn free() -> tessera_app::LicenseState {
    tessera_app::uniform_state(FeatureGate::Locked)
}

/// The English localizer with the Pro catalogs registered. Registration is process-wide and the
/// catalogs load on first lookup, so a test that skips it renders message ids, or English text
/// when a test on another thread registered first.
fn english() -> Localizer {
    crate::i18n::register();
    Localizer::with_locale("en")
}

fn reply(body: Value) -> ControlReply {
    ControlReply {
        ok: body.get("ok").and_then(Value::as_bool).unwrap_or(false),
        error: body.get("error").and_then(Value::as_str).map(str::to_owned),
        exit_status: body
            .get("exit_status")
            .and_then(Value::as_u64)
            .and_then(|status| u8::try_from(status).ok()),
        body: Some(body),
        ..ControlReply::default()
    }
}

/// Runs `action` with Pro against a daemon answering `body`, returning the request it got and the output.
fn run_against(
    action: ProfileAction,
    json: bool,
    body: Value,
) -> (Option<Request>, Result<(), AppError>, String) {
    run_with_access(action, json, body, &pro())
}

fn run_with_access(
    action: ProfileAction,
    json: bool,
    body: Value,
    access: &tessera_app::LicenseState,
) -> (Option<Request>, Result<(), AppError>, String) {
    let localizer = english();
    let mut out = Vec::new();
    let mut sent = None;
    let result = run_with(
        &action,
        json,
        &mut out,
        &localizer,
        &tessera_app::NoLicense,
        access,
        |request| {
            sent = Some(request);
            let mut answer = reply(body.clone());
            answer.error_id = body
                .get("error_id")
                .and_then(Value::as_str)
                .map(str::to_owned);
            Ok(answer)
        },
    );
    (sent, result, String::from_utf8(out).expect("utf-8 output"))
}

#[test]
fn a_choice_without_pro_is_refused_before_connecting() {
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
            ProfileAction::Use {
                name: "work".to_owned(),
            },
            ProfileAction::Auto,
        ] {
            let (sent, result, out) =
                run_with_access(action, false, json!({ "ok": true }), &access);
            let error = result.expect_err("refused without Pro");
            assert!(sent.is_none(), "nothing is sent");
            assert_eq!(error.message_id(), id);
            assert_eq!(error.exit_code(), exit);
            assert_eq!(out, "");
        }
    }
}

#[test]
fn status_and_list_say_when_profiles_are_locked_or_unsupported() {
    let localizer = english();
    for (word, id) in [
        ("locked", ids::ERROR_PRO_REQUIRED),
        ("unsupported", ids::ERROR_ACCESS_PLATFORM_UNAVAILABLE),
    ] {
        let note = AppError::new(id).render(&localizer);
        let report = json!({ "profiles": [], "active": null, "manual": null, "access": word });
        let (_, result, out) = run_against(ProfileAction::Status, false, report.clone());
        result.expect("status succeeds");
        assert_eq!(
            out,
            format!(
                "{}\n{}\n{note}\n",
                localizer.text(STATUS_NONE),
                localizer.text(STATUS_AUTOMATIC)
            )
        );
        let (_, result, out) = run_against(ProfileAction::List, false, report);
        result.expect("list succeeds");
        assert_eq!(out, format!("{}\n{note}\n", localizer.text(LIST_EMPTY)));
    }
}

#[test]
fn a_daemon_refusal_for_pro_keeps_its_exit_status() {
    let (_, result, _) = run_against(
        ProfileAction::Auto,
        false,
        json!({
            "ok": false,
            "error": "error-pro-required",
            "error_id": "error-pro-required",
            "exit_status": 4,
        }),
    );
    let error = result.expect_err("the daemon refuses");
    assert_eq!(error.message_id(), ids::ERROR_PRO_REQUIRED);
    assert_eq!(error.exit_code(), 4);
}

#[test]
fn status_reads_the_profiles_and_says_which_one_is_active_and_why() {
    let report = json!({ "profiles": [{ "name": "work" }], "active": "work", "manual": "work" });
    let (sent, result, out) = run_against(ProfileAction::Status, false, report);
    assert!(matches!(
        sent,
        Some(Request::Local(tessera_control::LocalRequest::ReadProfiles))
    ));
    result.expect("status succeeds");
    let localizer = english();
    let expected = format!(
        "{}\n{}\n",
        localizer.text_with_pairs(STATUS_ACTIVE, &[("name", "work".to_owned())]),
        localizer.text(STATUS_MANUAL)
    );
    assert_eq!(out, expected);
}

/// The report of the session names the kind of a condition and no value of the context.
#[test]
fn status_says_which_kind_of_condition_keeps_a_profile_out() {
    let report = json!({
        "profiles": [
            { "name": "evening", "verdict": { "Failed": [["Time", null]] } },
            { "name": "travel", "verdict": { "Failed": [["FocusedApp", null], ["Network", "Unsupported"]] } },
        ],
        "active": null,
        "manual": null,
    });
    let (_, result, out) = run_against(ProfileAction::Status, false, report);
    result.expect("status succeeds");
    let rows: Vec<_> = out.lines().skip(2).collect();
    assert_eq!(
        rows,
        [
            "evening · Does not apply now: Time of day.",
            "travel · Does not apply now: Application in focus and Network (Unavailable on this system).",
        ]
    );
}

#[test]
fn status_without_an_active_profile_says_the_base_configuration_applies() {
    let report = json!({ "profiles": [], "active": null, "manual": null });
    let (_, result, out) = run_against(ProfileAction::Status, false, report);
    result.expect("status succeeds");
    let localizer = english();
    let expected = format!(
        "{}\n{}\n",
        localizer.text(STATUS_NONE),
        localizer.text(STATUS_AUTOMATIC)
    );
    assert_eq!(out, expected);
}

#[test]
fn list_prints_one_profile_name_per_line_or_says_there_is_none() {
    let report = json!({ "profiles": [{ "name": "work" }, { "name": "home" }] });
    let (_, result, out) = run_against(ProfileAction::List, false, report);
    result.expect("list succeeds");
    assert_eq!(out, "work\nhome\n");

    let (_, result, out) = run_against(ProfileAction::List, false, json!({ "profiles": [] }));
    result.expect("list succeeds");
    assert_eq!(out, format!("{}\n", english().text(LIST_EMPTY)));
}

#[test]
fn use_and_auto_send_the_choice_and_confirm_it() {
    let (sent, result, out) = run_against(
        ProfileAction::Use {
            name: "work".to_owned(),
        },
        false,
        json!({ "ok": true, "active": "work" }),
    );
    assert!(
        matches!(sent, Some(Request::Local(tessera_control::LocalRequest::UseProfile(Some(name)))) if name == "work")
    );
    result.expect("use succeeds");
    let localizer = english();
    assert_eq!(
        out,
        format!(
            "{}\n",
            localizer.text_with_pairs(USED, &[("name", "work".to_owned())])
        )
    );

    let (sent, result, out) = run_against(
        ProfileAction::Auto,
        false,
        json!({ "ok": true, "active": null }),
    );
    assert!(matches!(
        sent,
        Some(Request::Local(tessera_control::LocalRequest::UseProfile(
            None
        )))
    ));
    result.expect("auto succeeds");
    assert_eq!(out, format!("{}\n", localizer.text(AUTO)));
}

#[test]
fn an_unknown_profile_is_refused_with_its_own_message() {
    let (_, result, out) = run_against(
        ProfileAction::Use {
            name: "gone".to_owned(),
        },
        false,
        json!({ "ok": false, "error": "error-profile-not-found: gone" }),
    );
    let error = result.expect_err("an unknown profile is refused");
    assert_eq!(error.message_id(), message_ids::PROFILE_NOT_FOUND);
    assert!(error.render(&english()).contains("gone"));
    assert_eq!(out, "");
}

#[test]
fn json_prints_the_daemon_answer_even_when_it_refuses() {
    let answer = json!({ "ok": false, "error": "error-profile-invalid: bad name" });
    let (_, result, out) = run_against(
        ProfileAction::Use {
            name: "bad name".to_owned(),
        },
        true,
        answer.clone(),
    );
    let error = result.expect_err("an invalid name is refused");
    assert_eq!(error.message_id(), message_ids::PROFILE_INVALID);
    assert_eq!(
        serde_json::from_str::<Value>(out.trim()).expect("json"),
        answer
    );
}
