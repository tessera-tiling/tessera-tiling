// SPDX-License-Identifier: GPL-3.0-or-later
//! `tessera layout suggest`: parsing, the per-output report and `--apply`.

use serde_json::{Value, json};
use tessera_app::cli::LayoutAction;
use tessera_app::cli::layout_cli::run_suggest_with;
use tessera_app::{AppError, CliMode, parse_args};
use tessera_control::Request;
use tessera_i18n::Localizer;

fn report() -> Value {
    json!({
        "ok": true,
        "outputs": [
            {
                "output": "dp-1",
                "class": "portrait",
                "measured": true,
                "width_mm": 340,
                "suggestion": "row",
                "reason": null,
            },
            {
                "output": "hdmi-1",
                "class": "standard",
                "measured": false,
                "width_mm": 508,
                "suggestion": null,
                "reason": "fits",
            },
        ],
    })
}

/// Runs the command against a fake daemon that answers with `report` and
/// records every request it receives.
fn run(output: Option<&str>, apply: bool, json: bool) -> (Result<String, AppError>, Vec<Request>) {
    let mut requests = Vec::new();
    let mut out = Vec::new();
    let result = run_suggest_with(
        output,
        apply,
        json,
        &Localizer::with_locale("en"),
        &mut out,
        &mut |request| {
            let reply = match &request {
                Request::Local(tessera_control::LocalRequest::ReadLayoutSuggestions) => report(),
                Request::Local(tessera_control::LocalRequest::ApplyLayoutSuggestion(_)) => {
                    json!({ "ok": true })
                }
                other => panic!("unexpected request {other:?}"),
            };
            requests.push(request);
            Ok(reply)
        },
    );
    (
        result.map(|()| String::from_utf8(out).expect("UTF-8 output")),
        requests,
    )
}

#[test]
fn layout_suggest_parses_the_output_and_apply_flags() {
    let parsed = |args: &[&str]| parse_args(args).map(|cli| cli.mode);
    assert_eq!(
        parsed(&["layout", "suggest"]).expect("parses"),
        CliMode::Layout(LayoutAction::Suggest {
            output: None,
            apply: false
        })
    );
    assert_eq!(
        parsed(&["layout", "suggest", "--output", "dp-1", "--apply"]).expect("parses"),
        CliMode::Layout(LayoutAction::Suggest {
            output: Some("dp-1".to_owned()),
            apply: true
        })
    );
}

#[test]
fn layout_suggest_prints_class_width_and_the_suggestion_or_why_none() {
    let (printed, requests) = run(None, false, false);
    let printed = printed.expect("report");
    assert_eq!(
        printed.lines().collect::<Vec<_>>(),
        [
            "dp-1 (portrait, measured width 340 mm): suggests row",
            "hdmi-1 (standard, estimated width 508 mm): no suggestion, the current layout suits this shape",
        ]
    );
    assert_eq!(
        requests,
        [Request::Local(
            tessera_control::LocalRequest::ReadLayoutSuggestions
        )]
    );
}

#[test]
fn layout_suggest_output_filter_shows_one_output_and_rejects_an_unknown_key() {
    let (printed, _) = run(Some("hdmi-1"), false, false);
    let printed = printed.expect("report");
    assert_eq!(printed.lines().count(), 1, "{printed}");
    assert!(printed.starts_with("hdmi-1 "), "{printed}");

    let (unknown, _) = run(Some("dp-9"), false, false);
    assert!(unknown.is_err());
}

#[test]
fn layout_suggest_apply_applies_only_the_pending_suggestions() {
    let (printed, requests) = run(None, true, false);
    assert!(
        printed.expect("applied").contains("Applied row to dp-1"),
        "the applied line names the layout and the output"
    );
    assert_eq!(
        requests,
        [
            Request::Local(tessera_control::LocalRequest::ReadLayoutSuggestions),
            Request::Local(tessera_control::LocalRequest::ApplyLayoutSuggestion(
                "dp-1".to_owned()
            )),
        ]
    );

    // An output without a pending suggestion has nothing to apply.
    let (nothing, requests) = run(Some("hdmi-1"), true, false);
    assert!(nothing.is_err());
    assert_eq!(
        requests,
        [Request::Local(
            tessera_control::LocalRequest::ReadLayoutSuggestions
        )]
    );
}

#[test]
fn layout_suggest_json_prints_the_daemon_facts() {
    let (printed, _) = run(Some("dp-1"), false, true);
    let value: Value = serde_json::from_str(&printed.expect("report")).expect("JSON");
    assert_eq!(value["outputs"][0]["suggestion"], "row");
    assert_eq!(value["outputs"].as_array().map(Vec::len), Some(1));
}
