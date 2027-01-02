// SPDX-License-Identifier: Elastic-2.0
//! Headless `tessera session save|restore|list|show|delete|rename`: the running daemon's
//! saved window sessions over the local control port. Saving, restoring and renaming
//! need Pro and are refused before connecting without it; restore waits for the
//! daemon's report and ends with the partial status unless every window is in place.

use std::io::Write;
use std::time::Duration;

use crate::access::ProFeature;
use crate::i18n::ids as pro_ids;
use serde_json::Value;
use tessera_control::Request;
use tessera_i18n::{Localizer, ids};

use tessera_app::cli::SessionAction;
use tessera_app::platform::ControlReply;
use tessera_app::{AppError, CliContribution, CliMode, LicensePort, message_ids};

use crate::ProLicense;

/// How often, and how many times, a restore asks whether the daemon finished it: past the
/// daemon's own 60 s limit for the whole restore.
const POLL: Duration = Duration::from_millis(250);
const POLLS: u32 = 280;

/// `tessera session`, as the official build contributes it.
pub struct SessionSubcommand;

impl CliContribution for SessionSubcommand {
    fn subcommand(&self) -> &'static str {
        "session"
    }

    fn usage(&self, localizer: &tessera_i18n::Localizer) -> String {
        localizer.text(crate::i18n::ids::CLI_HELP_SESSION)
    }

    fn run(&self, arguments: &[String], out: &mut dyn Write) -> Result<(), AppError> {
        let cli = tessera_app::parse_args(
            std::iter::once("session").chain(arguments.iter().map(String::as_str)),
        )?;
        let CliMode::Session(action) = &cli.mode else {
            return Err(AppError::with_detail(message_ids::USAGE, "session"));
        };
        run(
            action,
            tessera_app::platform::host_platform(),
            &ProLicense::installed(),
            cli.is_json(),
            out,
        )
    }
}

/// Runs `tessera session <action> [--json]` against the running daemon.
pub fn run(
    action: &SessionAction,
    platform: Option<tessera_ui::Platform>,
    license: &dyn LicensePort,
    json: bool,
    out: &mut dyn Write,
) -> Result<(), AppError> {
    let localizer = tessera_app::resolve_locale_from_env().localizer();
    run_with(
        action,
        json,
        out,
        &localizer,
        license,
        &license.access(platform)?,
        tessera_app::platform::send_control_request,
        || std::thread::sleep(POLL),
    )
}

#[allow(clippy::too_many_arguments)] // the test seam: each input is a distinct port
fn run_with(
    action: &SessionAction,
    json: bool,
    out: &mut dyn Write,
    localizer: &Localizer,
    license: &dyn LicensePort,
    access: &tessera_app::LicenseState,
    mut send: impl FnMut(Request) -> Result<ControlReply, AppError>,
    mut pause: impl FnMut(),
) -> Result<(), AppError> {
    let request = match action {
        SessionAction::Save { name, replace } => {
            Request::Local(tessera_control::LocalRequest::SaveSession {
                name: name.clone(),
                replace: *replace,
            })
        }
        SessionAction::Restore { name, no_launch } => {
            Request::Local(tessera_control::LocalRequest::RestoreSession {
                name: name.clone(),
                launch: !no_launch,
            })
        }
        SessionAction::List | SessionAction::Show { .. } => {
            Request::Local(tessera_control::LocalRequest::ReadSessions)
        }
        SessionAction::Delete { name, force } => {
            Request::Local(tessera_control::LocalRequest::DeleteSession {
                name: name.clone(),
                force: *force,
            })
        }
        SessionAction::Rename { from, to } => {
            Request::Local(tessera_control::LocalRequest::RenameSession {
                from: from.clone(),
                to: to.clone(),
            })
        }
    };
    if !matches!(
        request,
        Request::Local(tessera_control::LocalRequest::ReadSessions)
            | Request::Local(tessera_control::LocalRequest::DeleteSession { .. })
    ) {
        license.require(access, ProFeature::WindowSessions.feature())?;
    }
    let mut body = answer(send(request)?)?;
    if let SessionAction::Restore { name, .. } = action {
        body = answer(send(Request::Local(
            tessera_control::LocalRequest::ReadSessions,
        ))?)?;
        let mut polls = 0;
        while body.get("restoring").and_then(Value::as_bool) == Some(true) {
            polls += 1;
            if polls > POLLS {
                return Err(AppError::new(ids::ERROR_SESSION_BUSY));
            }
            pause();
            body = answer(send(Request::Local(
                tessera_control::LocalRequest::ReadSessions,
            ))?)?;
        }
        if body.pointer("/report/name").and_then(Value::as_str) != Some(name.as_str()) {
            return Err(AppError::new(ids::ERROR_APP_OPERATION_SUPERSEDED));
        }
    }
    if json {
        line(out, &body.to_string())?;
    }
    let text = |key: &str, pairs: &[(&'static str, String)]| localizer.text_with_pairs(key, pairs);
    let sessions = body
        .get("sessions")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    match action {
        SessionAction::List if !json => {
            if sessions.is_empty() {
                line(out, &text(pro_ids::CLI_SESSION_LIST_EMPTY.as_str(), &[]))?;
            }
            for session in &sessions {
                let name = field(session, "name");
                let about = match session.get("error").and_then(Value::as_str) {
                    Some(error) => error.to_owned(),
                    None => entries(session, localizer),
                };
                line(out, &format!("{name}  {about}"))?;
            }
            Ok(())
        }
        SessionAction::Show { name } => {
            let session = sessions
                .iter()
                .find(|session| field(session, "name") == name)
                .ok_or_else(|| {
                    AppError::with_text_args(
                        ids::ERROR_SESSION_NOT_FOUND,
                        vec![("name", name.clone())],
                    )
                })?;
            if let Some(error) = session.get("error").and_then(Value::as_str) {
                return Err(refusal(session, error));
            }
            if json {
                return Ok(());
            }
            line(out, &format!("{name}  {}", entries(session, localizer)))?;
            let apps = session.get("apps").and_then(Value::as_array);
            apps.into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .try_for_each(|app| line(out, &format!("  {app}")))
        }
        SessionAction::Restore { name, .. } => {
            let report = body.get("report").unwrap_or(&Value::Null);
            if !json {
                for entry in report
                    .get("entries")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    let outcome = text(outcome_id(field(entry, "outcome")).as_str(), &[]);
                    line(out, &format!("{}  {outcome}", field(entry, "app")))?;
                }
            }
            if report.get("complete").and_then(Value::as_bool) == Some(true) {
                if !json {
                    line(
                        out,
                        &text(
                            ids::UI_WINDOW_SESSIONS_RESTORED.as_str(),
                            &[("name", name.clone())],
                        ),
                    )?;
                }
                Ok(())
            } else {
                Err(AppError::with_text_args(
                    ids::ERROR_SESSION_PARTIAL,
                    vec![("name", name.clone())],
                ))
            }
        }
        _ => Ok(()),
    }
}

/// The daemon's answer, or the failure it refused the request with.
fn answer(mut reply: ControlReply) -> Result<Value, AppError> {
    match reply.error.clone() {
        Some(error) => Err(reply.into_error(&error)),
        None => Ok(reply.body.take().unwrap_or(Value::Null)),
    }
}

/// The failure that kept one listed session unread.
fn refusal(session: &Value, error: &str) -> AppError {
    let reply = ControlReply {
        error: Some(error.to_owned()),
        error_id: session
            .get("error_id")
            .and_then(Value::as_str)
            .map(str::to_owned),
        ..ControlReply::default()
    };
    reply.into_error(error)
}

fn field<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn entries(session: &Value, localizer: &Localizer) -> String {
    let count = session.get("entries").and_then(Value::as_u64).unwrap_or(0);
    localizer.text_with(
        pro_ids::UI_WINDOW_SESSIONS_ENTRIES.as_str(),
        &tessera_i18n::fluent_args!["count" => count],
    )
}

fn outcome_id(outcome: &str) -> tessera_i18n::Message {
    match outcome {
        "placed" => pro_ids::UI_WINDOW_SESSIONS_OUTCOME_PLACED,
        "already_placed" => pro_ids::UI_WINDOW_SESSIONS_OUTCOME_ALREADY_PLACED,
        "launched_and_placed" => pro_ids::UI_WINDOW_SESSIONS_OUTCOME_LAUNCHED,
        "not_running" => pro_ids::UI_WINDOW_SESSIONS_OUTCOME_NOT_RUNNING,
        "not_launchable" => pro_ids::UI_WINDOW_SESSIONS_OUTCOME_NOT_LAUNCHABLE,
        "canceled" => tessera_i18n::ids::UI_WORKING_CANCELED,
        "moved_by_user" => tessera_i18n::ids::UI_WORKING_MOVED_BY_USER,
        "unmanaged" => pro_ids::UI_WINDOW_SESSIONS_OUTCOME_UNMANAGED,
        "timed_out" => pro_ids::UI_WINDOW_SESSIONS_OUTCOME_TIMED_OUT,
        "output_missing" => pro_ids::UI_WINDOW_SESSIONS_OUTCOME_OUTPUT_MISSING,
        "workspace_unsupported" => pro_ids::UI_WINDOW_SESSIONS_OUTCOME_WORKSPACE_UNSUPPORTED,
        _ => pro_ids::UI_WINDOW_SESSIONS_OUTCOME_FAILED,
    }
}

fn line(out: &mut dyn Write, text: &str) -> Result<(), AppError> {
    writeln!(out, "{text}")
        .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))
}

#[cfg(test)]
mod tests;
