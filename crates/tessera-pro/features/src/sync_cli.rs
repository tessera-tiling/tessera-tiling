// SPDX-License-Identifier: Elastic-2.0
//! `tessera sync status|set-folder|disable|now|resolve`: configuration sync
//! through a folder, asked of the running daemon over the control port.
//!
//! The rules are the daemon's (`wiring::sync`); this module refuses what the
//! licence does not allow before it connects, sends one request and prints the
//! sync state the daemon answers.

use std::io::Write;
use std::path::{Path, PathBuf};

use crate::access::ProFeature;
use crate::i18n::ids;
use crate::preferences::sync::{shown_name, shown_value};
use serde_json::Value;
use tessera_control::Request;
use tessera_i18n::{FluentArgs, Localizer, Message};

use tessera_app::cli::{SyncAction, SyncSide};
use tessera_app::{AppError, CliContribution, CliMode, LicensePort, message_ids};

use crate::ProLicense;

/// `tessera sync`, as the official build contributes it.
pub struct SyncSubcommand;

impl CliContribution for SyncSubcommand {
    fn subcommand(&self) -> &'static str {
        "sync"
    }

    fn usage(&self, localizer: &tessera_i18n::Localizer) -> String {
        localizer.text(crate::i18n::ids::CLI_HELP_SYNC)
    }

    fn run(&self, arguments: &[String], out: &mut dyn Write) -> Result<(), AppError> {
        let cli = tessera_app::parse_args(
            std::iter::once("sync").chain(arguments.iter().map(String::as_str)),
        )?;
        let CliMode::Sync(action) = &cli.mode else {
            return Err(AppError::with_detail(message_ids::USAGE, "sync"));
        };
        run(
            action,
            tessera_app::platform::host_platform(),
            &ProLicense::installed(),
            &tessera_app::resolve_locale_from_env().localizer(),
            out,
        )
    }
}

/// The Pro feature a sync command needs; reading the state and turning sync
/// off stay free.
pub fn required_feature_cli(action: &SyncAction) -> Option<ProFeature> {
    match action {
        SyncAction::Status | SyncAction::Disable => None,
        SyncAction::SetFolder { .. } | SyncAction::Now | SyncAction::Resolve { .. } => {
            Some(ProFeature::ConfigSync)
        }
    }
}

/// Runs `tessera sync <action>` for this user.
pub fn run(
    action: &SyncAction,
    platform: Option<tessera_ui::Platform>,
    license: &dyn LicensePort,
    localizer: &Localizer,
    out: &mut dyn Write,
) -> Result<(), AppError> {
    let dirs = tessera_app::platform::dirs()?;
    SyncCli {
        access: license.access(platform)?,
        license,
        runtime_dir: dirs.runtime_dir().ok().map(Path::to_path_buf),
        now: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs()),
        localizer,
    }
    .run(action, out)
}

/// `tessera sync` with its inputs explicit.
pub struct SyncCli<'a> {
    /// The access the licence gives on this platform.
    pub access: tessera_app::LicenseState,
    /// The licence that refuses a feature the access does not allow.
    pub license: &'a dyn LicensePort,
    /// Where a running daemon listens, if the platform has a runtime folder.
    pub runtime_dir: Option<PathBuf>,
    /// Unix seconds, for the age of the last export and import.
    pub now: u64,
    /// The language of the printed lines.
    pub localizer: &'a Localizer,
}

impl SyncCli<'_> {
    /// Sends the request once the licence allows it, then prints the sync state.
    pub fn run(&self, action: &SyncAction, out: &mut dyn Write) -> Result<(), AppError> {
        if required_feature_cli(action).is_some()
            || self
                .license
                .gate(&self.access, ProFeature::ConfigSync.feature())
                == tessera_app::FeatureGate::Unsupported
        {
            self.license
                .require(&self.access, ProFeature::ConfigSync.feature())?;
        }
        let dir = self
            .runtime_dir
            .as_deref()
            .ok_or_else(|| AppError::with_detail(message_ids::COMMAND, "no runtime folder"))?;
        let reply = tessera_app::platform::send_control_request_in(dir, request(action))?;
        if let Some(report) = reply.body.as_ref().and_then(|body| body.get("sync")) {
            self.print(report, out)
                .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))?;
        }
        if reply.ok {
            Ok(())
        } else {
            Err(reply.into_error("sync"))
        }
    }

    fn print(&self, report: &Value, out: &mut dyn Write) -> std::io::Result<()> {
        let text = |key: &str| report[key].as_str().unwrap_or_default().to_owned();
        let enabled = report["enabled"].as_bool().unwrap_or(false);
        if enabled {
            writeln!(
                out,
                "{}",
                self.line(ids::CLI_SYNC_FOLDER, [("folder", text("folder"))])
            )?;
        } else {
            writeln!(out, "{}", self.line(ids::CLI_SYNC_OFF, []))?;
        }
        if report["machine"].is_string() {
            let mut label = text("label");
            if let Some(system) = report["system"].as_str() {
                label.push_str(&format!(" · {system}"));
            }
            let pairs = [("label", label), ("machine", text("machine"))];
            writeln!(out, "{}", self.line(ids::CLI_SYNC_MACHINE, pairs))?;
        }
        if enabled {
            for (id, key) in [
                (ids::CLI_SYNC_LAST_EXPORT, "last_export"),
                (ids::CLI_SYNC_LAST_IMPORT, "last_import"),
            ] {
                let when = match report[key].as_u64() {
                    Some(at) => self.line(
                        ids::CLI_SYNC_AGO,
                        [("seconds", self.now.saturating_sub(at).to_string())],
                    ),
                    None => self.line(ids::CLI_SYNC_NEVER, []),
                };
                writeln!(out, "{}", self.line(id, [("when", when)]))?;
            }
        }
        let seen: Vec<String> = report["seen"]
            .as_object()
            .into_iter()
            .flatten()
            .filter(|(machine, _)| report["machine"].as_str() != Some(machine.as_str()))
            .map(|(machine, generation)| format!("{machine} ({generation})"))
            .collect();
        if let Some(computers) = report["machines"].as_array() {
            for computer in computers {
                let Ok(computer) =
                    serde_json::from_value::<tessera_app::SyncComputer>(computer.clone())
                else {
                    continue;
                };
                let (name, details) =
                    crate::preferences::sync::computer_lines(&computer, &text("folder"), self.now);
                writeln!(out, "{name}")?;
                for line in details {
                    writeln!(out, "{}", line.resolve(self.localizer))?;
                }
                if computer.format > tessera_core::sync::snapshot::FORMAT {
                    writeln!(out, "{}", self.localizer.text(ids::UI_SYNC_UPDATE_HERE))?;
                }
            }
        } else if !seen.is_empty() {
            let pairs = [("machines", seen.join(", "))];
            writeln!(out, "{}", self.line(ids::CLI_SYNC_MACHINES, pairs))?;
        }
        let waiting: Vec<&str> = report["waiting"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        if !waiting.is_empty() {
            let pairs = [("machines", waiting.join(", "))];
            writeln!(out, "{}", self.line(ids::CLI_SYNC_WAITING, pairs))?;
        }
        for conflict in report["conflicts"].as_array().into_iter().flatten() {
            let pairs = [
                (
                    "key",
                    shown_name(conflict["key"].as_str().unwrap_or_default()),
                ),
                ("local", self.value(&conflict["local"])),
                (
                    "label",
                    conflict["label"].as_str().unwrap_or_default().to_owned(),
                ),
                ("remote", self.value(&conflict["remote"])),
            ];
            writeln!(out, "{}", self.line(ids::CLI_SYNC_CONFLICT, pairs))?;
            if let Some(key) = conflict["answer_key"].as_str() {
                let key = quoted(&shown_name(key));
                for side in ["local", "remote"] {
                    writeln!(out, "  tessera sync resolve {key} --take {side}")?;
                }
            }
        }
        let mut restored = report["restored"]
            .as_array()
            .into_iter()
            .flatten()
            .peekable();
        if restored.peek().is_some() {
            writeln!(out, "{}", self.localizer.text(ids::UI_SYNC_RESTORED))?;
        }
        for path in restored {
            writeln!(out, "{}", shown_name(path.as_str().unwrap_or_default()))?;
        }
        if let Some(error) = report["last_error"].as_str() {
            writeln!(
                out,
                "{}",
                self.line(ids::CLI_SYNC_LAST_ERROR, [("error", shown_name(error))])
            )?;
        }
        Ok(())
    }

    fn value(&self, value: &Value) -> String {
        match value {
            Value::Null => self.line(ids::CLI_SYNC_ABSENT, []),
            other => match shown_value(other) {
                (text, true) => format!("{text} ({})", self.line(ids::UI_SYNC_REMOVED, [])),
                (text, false) => text,
            },
        }
    }

    fn line<const N: usize>(&self, id: Message, pairs: [(&'static str, String); N]) -> String {
        let mut args = FluentArgs::new();
        for (name, value) in pairs {
            args.set(name, value);
        }
        self.localizer.text_with(id.as_str(), &args)
    }
}

/// `word` as one argument of a shell: another computer chose the name of a file.
fn quoted(word: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "._-/:".contains(c);
    if word.chars().all(plain) {
        return word.to_owned();
    }
    format!("'{}'", word.replace('\'', r"'\''"))
}

fn request(action: &SyncAction) -> Request {
    match action {
        SyncAction::Status => Request::Local(tessera_control::LocalRequest::ReadSync),
        SyncAction::SetFolder { path } => Request::Local(
            tessera_control::LocalRequest::SetSyncFolder(path.display().to_string()),
        ),
        SyncAction::Disable => Request::Local(tessera_control::LocalRequest::DisableSync),
        SyncAction::Now => Request::Local(tessera_control::LocalRequest::SyncNow),
        SyncAction::Resolve { key, take } => {
            Request::Local(tessera_control::LocalRequest::ResolveSyncConflict {
                key: key.clone(),
                take_remote: *take == SyncSide::Remote,
            })
        }
    }
}
