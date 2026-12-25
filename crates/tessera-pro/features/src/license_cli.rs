// SPDX-License-Identifier: Elastic-2.0
//! `tessera license activate|status|deactivate|remove`: the Tessera Pro licence key, and
//! the access the other commands resolve from it.
//!
//! The rules that write or delete the file are [`crate::license`]'s;
//! this module reads the user's input, asks a running daemon to read the file
//! again and prints the status it answers.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use crate::i18n::ids as pro_ids;
use tessera_app::CliContribution;
use tessera_app::{AppError, message_ids};
use tessera_control::Request;
use tessera_i18n::{FluentArgs, Localizer, ids};
use tessera_ui::Platform;

use crate::license::{
    LicenseSource, activate, activation, deactivate, license_report, offered, read_on, remove,
};

/// What `tessera license` does; `activate <file>` reads the key from `file`, or from
/// standard input when it is `-`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LicenseAction {
    Activate { file: PathBuf },
    Status,
    Deactivate,
    Remove,
}

impl LicenseAction {
    /// The action `arguments` (those after `license`) name; anything else is a usage error
    /// about the first argument.
    pub fn parse(arguments: &[String]) -> Result<Self, AppError> {
        let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
        match words.as_slice() {
            ["activate", file] => Ok(Self::Activate {
                file: PathBuf::from(file),
            }),
            ["status"] => Ok(Self::Status),
            ["deactivate"] => Ok(Self::Deactivate),
            ["remove"] => Ok(Self::Remove),
            _ => Err(AppError::with_detail(
                message_ids::USAGE,
                arguments.first().map_or("license", String::as_str),
            )),
        }
    }
}

/// `tessera license`, as the official build contributes it.
pub struct LicenseSubcommand;

impl CliContribution for LicenseSubcommand {
    fn subcommand(&self) -> &'static str {
        "license"
    }

    fn usage(&self, localizer: &tessera_i18n::Localizer) -> String {
        localizer.text(crate::i18n::ids::CLI_HELP_LICENSE)
    }

    fn run(&self, arguments: &[String], out: &mut dyn Write) -> Result<(), AppError> {
        let action = LicenseAction::parse(arguments)?;
        run(
            &action,
            tessera_app::platform::host_platform(),
            &tessera_app::resolve_locale_from_env().localizer(),
            &mut std::io::stdin().lock(),
            out,
        )
    }
}

/// The most bytes `activate` reads; a longer input is not a key.
const MAX_INPUT_BYTES: u64 = 4096;

/// Runs `tessera license <action>` for this user.
pub fn run(
    action: &LicenseAction,
    platform: Option<tessera_ui::Platform>,
    localizer: &Localizer,
    input: &mut dyn Read,
    out: &mut dyn Write,
) -> Result<(), AppError> {
    let dirs = tessera_app::platform::dirs()?;
    LicenseCli {
        platform,
        source: LicenseSource::of(dirs.license_file().ok()),
        runtime_dir: dirs.runtime_dir().ok().map(Path::to_path_buf),
        localizer,
    }
    .run(action, input, out)
}

/// `tessera license` with its inputs explicit.
pub struct LicenseCli<'a> {
    /// The platform the command runs on.
    pub platform: Option<Platform>,
    /// The licence file and the keys it may be signed with.
    pub source: LicenseSource,
    /// Where a running daemon listens, if the platform has a runtime folder.
    pub runtime_dir: Option<PathBuf>,
    /// The language of the printed lines.
    pub localizer: &'a Localizer,
}

impl LicenseCli<'_> {
    /// Activates, deactivates, removes or reports the licence, then prints the status.
    pub fn run(
        &self,
        action: &LicenseAction,
        input: &mut dyn Read,
        out: &mut dyn Write,
    ) -> Result<(), AppError> {
        let path = self
            .source
            .path
            .as_deref()
            .filter(|_| offered(self.platform))
            .ok_or_else(|| AppError::new(ids::ERROR_ACCESS_PLATFORM_UNAVAILABLE))?;
        match action {
            LicenseAction::Activate { file } => {
                let key = read_key(file, input)?;
                let seats = self.source.seats.as_ref();
                if let Err(error) = activate(path, &key, self.source.trusted, seats) {
                    if error.message_id() != pro_ids::ERROR_SEAT_CONFIRM {
                        return Err(error);
                    }
                    let yes = self.localizer.text(pro_ids::UI_PRO_INSTALL_YES);
                    let question = self.localizer.text(pro_ids::ERROR_SEAT_CONFIRM);
                    writeln!(out, "{question} [{yes}]")
                        .and_then(|()| out.flush())
                        .map_err(|e| AppError::with_detail(message_ids::COMMAND, e.to_string()))?;
                    let mut reply = String::new();
                    let mut line = std::io::BufReader::new(input.take(MAX_INPUT_BYTES));
                    if std::io::BufRead::read_line(&mut line, &mut reply).is_err()
                        || reply.trim().to_lowercase() != yes.to_lowercase()
                    {
                        return Err(error);
                    }
                    activation(path, &key, self.source.trusted, seats, true)?()?;
                }
            }
            LicenseAction::Deactivate => {
                deactivate(path, self.source.trusted, self.source.seats.as_ref())?;
            }
            LicenseAction::Remove => remove(path, self.source.trusted)?,
            LicenseAction::Status => {}
        }
        self.print_status(path, out)
            .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))
    }

    /// Prints the running daemon's status after it reads the file again, or
    /// this command's own when no daemon answers, and warns when they differ.
    fn print_status(&self, path: &Path, out: &mut dyn Write) -> std::io::Result<()> {
        let own = license_report(&read_on(self.platform, &self.source), Some(path));
        let daemon = self
            .runtime_dir
            .as_deref()
            .and_then(|dir| {
                tessera_app::platform::send_control_request_in(
                    dir,
                    Request::Local(tessera_control::LocalRequest::ReloadAccess),
                )
                .ok()
            })
            .and_then(|reply| reply.license);
        let shown = daemon.as_ref().unwrap_or(&own);
        writeln!(
            out,
            "{}",
            self.status_text(pro_ids::CLI_LICENSE_STATUS, shown)
        )?;
        let reason = match shown["reason"].as_str() {
            Some("unreadable") => Some(pro_ids::ERROR_LICENSE_FILE_UNREADABLE.as_str()),
            Some(id) if id.starts_with("error-") => Some(id),
            _ => None,
        };
        if let Some(reason) = reason {
            writeln!(out, "{}", self.localizer.text_with(reason, &args(shown)))?;
        }
        if let Some(end) = shown["lease_expires"].as_u64() {
            let mut time = FluentArgs::new();
            time.set("time", crate::access::utc_minute(end));
            writeln!(
                out,
                "{}",
                self.localizer
                    .text_with(pro_ids::CLI_LICENSE_LEASE.as_str(), &time)
            )?;
        }
        if daemon.is_some_and(|daemon| daemon != own) {
            writeln!(
                out,
                "{}",
                self.status_text(pro_ids::CLI_LICENSE_MISMATCH, &own)
            )?;
        }
        Ok(())
    }

    fn status_text(&self, id: tessera_i18n::Message, report: &serde_json::Value) -> String {
        self.localizer.text_with(id.as_str(), &args(report))
    }
}

fn args(report: &serde_json::Value) -> FluentArgs<'static> {
    let mut args = FluentArgs::new();
    args.set(
        "status",
        report["status"].as_str().unwrap_or("free").to_owned(),
    );
    args.set(
        "path",
        report["path"].as_str().unwrap_or_default().to_owned(),
    );
    args
}

/// The key text in `file`, or on `input` when `file` is `-`; at most
/// [`MAX_INPUT_BYTES`] are read.
fn read_key(file: &Path, input: &mut dyn Read) -> Result<String, AppError> {
    let mut bytes = Vec::new();
    let read = if file == Path::new("-") {
        input.take(MAX_INPUT_BYTES + 1).read_to_end(&mut bytes)
    } else {
        std::fs::File::open(file)
            .and_then(|handle| handle.take(MAX_INPUT_BYTES + 1).read_to_end(&mut bytes))
    };
    read.map_err(|error| {
        AppError::with_detail(message_ids::COMMAND, format!("{}: {error}", file.display()))
    })?;
    if bytes.len() as u64 > MAX_INPUT_BYTES {
        return Err(AppError::new(pro_ids::ERROR_LICENSE_TOO_LARGE));
    }
    String::from_utf8(bytes).map_err(|_| AppError::new(pro_ids::ERROR_LICENSE_MALFORMED))
}
