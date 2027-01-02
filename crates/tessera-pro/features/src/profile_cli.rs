// SPDX-License-Identifier: Elastic-2.0
//! Headless `tessera profile list|status|use <name>|auto`: reads or chooses the running
//! daemon's context profile over the local control port. A choice needs Pro
//! and is refused before connecting without it.

use std::io::Write;

use crate::access::ProFeature;
use serde_json::Value;
use tessera_control::Request;
use tessera_i18n::{Localizer, ids};

use tessera_app::cli::ProfileAction;
use tessera_app::platform::ControlReply;
use tessera_app::{AppError, CliContribution, CliMode, LicensePort, message_ids};

use crate::ProLicense;

const LIST_EMPTY: &str = "cli-profile-list-empty";
const STATUS_ACTIVE: &str = "cli-profile-status-active";
const STATUS_NONE: &str = "cli-profile-status-none";
const STATUS_MANUAL: &str = "cli-profile-status-manual";
const STATUS_AUTOMATIC: &str = "cli-profile-status-automatic";
const USED: &str = "cli-profile-used";
const AUTO: &str = "cli-profile-auto";

/// `tessera profile`, as the official build contributes it.
pub struct ProfileSubcommand;

impl CliContribution for ProfileSubcommand {
    fn subcommand(&self) -> &'static str {
        "profile"
    }

    fn usage(&self, localizer: &tessera_i18n::Localizer) -> String {
        localizer.text(crate::i18n::ids::CLI_HELP_PROFILE)
    }

    fn run(&self, arguments: &[String], out: &mut dyn Write) -> Result<(), AppError> {
        let cli = tessera_app::parse_args(
            std::iter::once("profile").chain(arguments.iter().map(String::as_str)),
        )?;
        let CliMode::Profile(action) = &cli.mode else {
            return Err(AppError::with_detail(message_ids::USAGE, "profile"));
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

/// Runs `tessera profile <action> [--json]` against the running daemon.
pub fn run(
    action: &ProfileAction,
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
    )
}

fn run_with(
    action: &ProfileAction,
    json: bool,
    out: &mut dyn Write,
    localizer: &Localizer,
    license: &dyn LicensePort,
    access: &tessera_app::LicenseState,
    send: impl FnOnce(Request) -> Result<ControlReply, AppError>,
) -> Result<(), AppError> {
    let request = match action {
        ProfileAction::List | ProfileAction::Status => {
            Request::Local(tessera_control::LocalRequest::ReadProfiles)
        }
        ProfileAction::Use { name } => Request::Local(tessera_control::LocalRequest::UseProfile(
            Some(name.clone()),
        )),
        ProfileAction::Auto => Request::Local(tessera_control::LocalRequest::UseProfile(None)),
    };
    if matches!(
        request,
        Request::Local(tessera_control::LocalRequest::UseProfile(_))
    ) {
        license.require(access, ProFeature::ContextProfiles.feature())?;
    }
    let mut reply = send(request)?;
    let body = reply.body.take().unwrap_or(Value::Null);
    if json {
        line(out, &body.to_string())?;
    }
    if reply.error.is_some() {
        return Err(refusal(action, reply));
    }
    if json {
        return Ok(());
    }
    let text = |key: &str, pairs: &[(&'static str, String)]| localizer.text_with_pairs(key, pairs);
    match action {
        ProfileAction::List => {
            let names: Vec<&str> = body
                .get("profiles")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|profile| profile.get("name").and_then(Value::as_str))
                .collect();
            if names.is_empty() {
                line(out, &text(LIST_EMPTY, &[]))?;
            }
            names.into_iter().try_for_each(|name| line(out, name))?;
            access_note(&body, out, localizer)
        }
        ProfileAction::Status => {
            let active = match body.get("active").and_then(Value::as_str) {
                Some(name) => text(STATUS_ACTIVE, &[("name", name.to_owned())]),
                None => text(STATUS_NONE, &[]),
            };
            line(out, &active)?;
            let manual = body.get("manual").is_some_and(|manual| !manual.is_null());
            line(
                out,
                &text(
                    if manual {
                        STATUS_MANUAL
                    } else {
                        STATUS_AUTOMATIC
                    },
                    &[],
                ),
            )?;
            for row in body["profiles"].as_array().into_iter().flatten() {
                if let (Some(name), Ok(v)) = (
                    row["name"].as_str(),
                    serde_json::from_value(row["verdict"].clone()),
                ) {
                    let state = crate::preferences::profile_verdict::verdict(
                        &v,
                        manual && body["active"] == name,
                        &[],
                        false,
                    );
                    line(out, &format!("{name} · {}", state.resolve(localizer)))?;
                }
            }
            if let Some(facts) = body["facts"].as_object() {
                for (key, value) in facts {
                    let message = if value == true {
                        crate::i18n::ids::UI_PE_KNOWN
                    } else {
                        crate::i18n::ids::UI_PE_PENDING
                    };
                    line(
                        out,
                        &format!("{key} · {}", localizer.text(message.as_str())),
                    )?;
                }
            }
            access_note(&body, out, localizer)
        }
        ProfileAction::Use { name } => line(out, &text(USED, &[("name", name.clone())])),
        ProfileAction::Auto => line(out, &text(AUTO, &[])),
    }
}

fn line(out: &mut dyn Write, text: &str) -> Result<(), AppError> {
    writeln!(out, "{text}")
        .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))
}

/// Why the daemon follows no profile when its access is not `available`.
fn access_note(body: &Value, out: &mut dyn Write, localizer: &Localizer) -> Result<(), AppError> {
    let id = match body.get("access").and_then(Value::as_str) {
        Some("locked") => ids::ERROR_PRO_REQUIRED,
        Some("unsupported") => ids::ERROR_ACCESS_PLATFORM_UNAVAILABLE,
        _ => return Ok(()),
    };
    line(out, &AppError::new(id).render(localizer))
}

/// The daemon's refusal, worded from the catalog when it names a profile error.
fn refusal(action: &ProfileAction, reply: ControlReply) -> AppError {
    let error = reply.error.clone().unwrap_or_default();
    match action {
        ProfileAction::Use { name }
            if error.starts_with(message_ids::PROFILE_NOT_FOUND.as_str()) =>
        {
            AppError::with_text_args(message_ids::PROFILE_NOT_FOUND, vec![("name", name.clone())])
        }
        ProfileAction::Use { .. } if error.starts_with(message_ids::PROFILE_INVALID.as_str()) => {
            AppError::with_detail(message_ids::PROFILE_INVALID, error)
        }
        _ => reply.into_error(&error),
    }
}

#[cfg(test)]
mod tests;
