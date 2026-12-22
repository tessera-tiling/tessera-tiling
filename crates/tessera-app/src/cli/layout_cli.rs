// SPDX-License-Identifier: GPL-3.0-or-later
//! `tessera layout`: the layout suggestion of each output, free. Scaffolding and
//! validating custom JavaScript layouts needs a build that contributes the command.

use std::io::Write;

use serde_json::{Value, json};
use tessera_control::Request;
use tessera_i18n::{Localizer, ids};

use super::LayoutAction;
use crate::{AppError, message_ids};

/// Runs `tessera layout <action>` headlessly: the core build has no custom-layout
/// engine, so it refuses `new`, `check` and `watch`.
pub fn run(action: &LayoutAction, json: bool, out: &mut dyn Write) -> Result<(), AppError> {
    match action {
        LayoutAction::Suggest { output, apply } => {
            run_suggest(output.as_deref(), *apply, json, out)
        }
        LayoutAction::New { .. } | LayoutAction::Check { .. } | LayoutAction::Watch { .. } => {
            Err(AppError::new(ids::ERROR_COMMAND_UNAVAILABLE))
        }
    }
}

/// Runs `tessera layout suggest [--output <key>] [--apply]` against the running daemon.
pub fn run_suggest(
    output: Option<&str>,
    apply: bool,
    json: bool,
    out: &mut dyn Write,
) -> Result<(), AppError> {
    let localizer = crate::resolve_locale_from_env().localizer();
    run_suggest_with(output, apply, json, &localizer, out, &mut |request| {
        crate::platform::send_control_request(request).map(|reply| reply.to_json_value())
    })
}

/// [`run_suggest`] with the daemon reached through `send`, which answers each
/// request with the daemon's JSON reply.
///
/// Prints, per output, its class, whether its width is measured or estimated,
/// and its pending suggestion or why it has none. With `apply`, applies each
/// shown output's pending suggestion; finding none to apply is an error.
pub fn run_suggest_with(
    output: Option<&str>,
    apply: bool,
    json: bool,
    localizer: &Localizer,
    out: &mut dyn Write,
    send: &mut dyn FnMut(Request) -> Result<Value, AppError>,
) -> Result<(), AppError> {
    let reply = checked(send(Request::Local(
        tessera_control::LocalRequest::ReadLayoutSuggestions,
    ))?)?;
    let outputs: Vec<Value> = reply
        .get("outputs")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|entry| output.is_none_or(|key| entry["output"] == key))
        .cloned()
        .collect();
    if let Some(key) = output
        && outputs.is_empty()
    {
        return Err(AppError::with_detail(message_ids::COMMAND, key));
    }
    let text = |value: &Value| value.as_str().unwrap_or_default().to_owned();
    let mut applied = Vec::new();
    if apply {
        for entry in outputs
            .iter()
            .filter(|entry| entry["suggestion"].is_string())
        {
            checked(send(Request::Local(
                tessera_control::LocalRequest::ApplyLayoutSuggestion(text(&entry["output"])),
            ))?)?;
            applied.push(entry);
        }
        if applied.is_empty() {
            return Err(AppError::with_detail(
                message_ids::COMMAND,
                "no pending layout suggestion",
            ));
        }
    }
    let write = |out: &mut dyn Write, line: String| {
        writeln!(out, "{line}")
            .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))
    };
    if json {
        let applied: Vec<&Value> = applied.iter().map(|entry| &entry["output"]).collect();
        return write(
            out,
            json!({ "ok": true, "outputs": outputs, "applied": applied }).to_string(),
        );
    }
    for entry in &outputs {
        let outcome = entry["reason"].as_str().unwrap_or("suggest").to_owned();
        let width = if entry["measured"] == true {
            "measured"
        } else {
            "estimated"
        };
        let line = localizer.text_with_pairs(
            SUGGEST_LINE,
            &[
                ("output", text(&entry["output"])),
                ("class", text(&entry["class"])),
                ("width", width.to_owned()),
                ("mm", entry["width_mm"].to_string()),
                ("outcome", outcome),
                ("layout", text(&entry["suggestion"])),
            ],
        );
        write(out, line)?;
    }
    for entry in applied {
        let line = localizer.text_with_pairs(
            SUGGEST_APPLIED,
            &[
                ("output", text(&entry["output"])),
                ("layout", text(&entry["suggestion"])),
            ],
        );
        write(out, line)?;
    }
    Ok(())
}

const SUGGEST_LINE: &str = "cli-layout-suggest-line";
const SUGGEST_APPLIED: &str = "cli-layout-suggest-applied";

/// The daemon's reply when it reports success, its error otherwise.
fn checked(reply: Value) -> Result<Value, AppError> {
    if reply["ok"] == true {
        return Ok(reply);
    }
    let error = reply["error"].as_str().unwrap_or("daemon request failed");
    Err(AppError::with_detail(message_ids::COMMAND, error))
}
