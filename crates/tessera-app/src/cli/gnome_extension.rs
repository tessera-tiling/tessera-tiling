// SPDX-License-Identifier: GPL-3.0-or-later
//! `tessera gnome-extension`: the opt-in GNOME Shell extension, installed, updated and removed
//! only when the user asks for it and agrees. Normal startup never touches the extension
//! directory or GNOME's settings (AGENTS.md, Never).

use std::io::{BufRead, Write};

use tessera_backend::integration::{IntegrationInstaller, IntegrationState};
use tessera_i18n::Localizer;

use crate::cli::GnomeExtensionAction;
use crate::{AppError, message_ids};

const CONSENT_INSTALL: &str = "cli-gnome-ext-consent-install";
const CONSENT_REMOVE: &str = "cli-gnome-ext-consent-remove";
const DECLINED: &str = "cli-gnome-ext-declined";
const INSTALLED: &str = "cli-gnome-ext-installed";
const ENABLED: &str = "cli-gnome-ext-enabled";
const ENABLE_PENDING: &str = "cli-gnome-ext-enable-pending";
const ALL_OFF: &str = "ui-integration-result-all-off";
const REMOVED: &str = "cli-gnome-ext-removed";
const NOT_INSTALLED: &str = "cli-gnome-ext-not-installed";
const STATUS_CURRENT: &str = "cli-gnome-ext-status-current";
const STATUS_DRIFTED: &str = "cli-gnome-ext-status-drifted";
const STATUS_UNREADABLE: &str = "cli-gnome-ext-status-unreadable";
const CLEANUP_WARNING: &str = "cli-gnome-ext-cleanup-warning";

/// The terminal the command talks to: where it asks, whether a person can answer, and the
/// language it speaks.
pub struct Console<'a> {
    pub input: &'a mut dyn BufRead,
    pub output: &'a mut dyn Write,
    pub interactive: bool,
    pub localizer: &'a Localizer,
}

impl Console<'_> {
    fn say(&mut self, key: &str, pairs: &[(&'static str, String)]) -> Result<(), AppError> {
        let text = self.localizer.text_with_pairs(key, pairs);
        writeln!(self.output, "{text}").map_err(|error| {
            AppError::with_detail(message_ids::GNOME_EXTENSION_FAILED, error.to_string())
        })
    }

    /// The user's yes, given with `--yes` or at the prompt; anything else is a no.
    fn consent(
        &mut self,
        yes: bool,
        key: &str,
        pairs: &[(&'static str, String)],
    ) -> Result<bool, AppError> {
        if yes {
            return Ok(true);
        }
        if !self.interactive {
            return Err(AppError::new(message_ids::GNOME_EXTENSION_NEEDS_CONSENT));
        }
        let text = self.localizer.text_with_pairs(key, pairs);
        write!(self.output, "{text} ")
            .and_then(|()| self.output.flush())
            .map_err(|error| {
                AppError::with_detail(message_ids::GNOME_EXTENSION_FAILED, error.to_string())
            })?;
        let mut answer = String::new();
        self.input.read_line(&mut answer).map_err(|error| {
            AppError::with_detail(message_ids::GNOME_EXTENSION_FAILED, error.to_string())
        })?;
        Ok(matches!(
            answer.trim().to_ascii_lowercase().as_str(),
            "y" | "yes"
        ))
    }
}

fn path_pair(extension: &dyn IntegrationInstaller) -> [(&'static str, String); 1] {
    [("path", extension.location().display().to_string())]
}

/// Runs one `tessera gnome-extension` action against `extension`.
pub fn execute(
    action: GnomeExtensionAction,
    extension: &dyn IntegrationInstaller,
    console: &mut Console<'_>,
) -> Result<(), AppError> {
    let path = path_pair(extension);
    match action {
        GnomeExtensionAction::Status => match extension.state() {
            IntegrationState::Absent => console.say(NOT_INSTALLED, &path),
            IntegrationState::Current => console.say(STATUS_CURRENT, &path),
            IntegrationState::Drifted => console.say(STATUS_DRIFTED, &path),
            IntegrationState::Unreadable(cause) => console.say(
                STATUS_UNREADABLE,
                &[(path[0].0, path[0].1.clone()), ("detail", cause)],
            ),
        },
        GnomeExtensionAction::Install { yes } => {
            if !console.consent(yes, CONSENT_INSTALL, &path)? {
                return console.say(DECLINED, &[]);
            }
            let report = extension.install().map_err(|error| {
                AppError::with_detail(message_ids::GNOME_EXTENSION_FAILED, error.to_string())
            })?;
            console.say(INSTALLED, &path)?;
            use tessera_backend::integration::InstallReport;
            match report {
                InstallReport::NextLogin => console.say("cli-gnome-ext-next-login", &[]),
                InstallReport::Enabled => console.say(ENABLED, &[]),
                InstallReport::NotEnabled(detail) => console.say(
                    ENABLE_PENDING,
                    &[
                        ("detail", detail),
                        ("uuid", extension.identifier().to_owned()),
                    ],
                ),
                InstallReport::AllOff => console.say(ALL_OFF, &[]),
            }
        }
        GnomeExtensionAction::Remove { yes } => {
            if extension.state() == IntegrationState::Absent {
                return console.say(NOT_INSTALLED, &path);
            }
            if !console.consent(yes, CONSENT_REMOVE, &path)? {
                return console.say(DECLINED, &[]);
            }
            let report = extension.remove().map_err(|error| {
                AppError::with_detail(message_ids::GNOME_EXTENSION_FAILED, error.to_string())
            })?;
            for detail in report.cleanup_failures {
                console.say(CLEANUP_WARNING, &[("detail", detail)])?;
            }
            console.say(REMOVED, &path)
        }
    }
}

/// The real command: the extension of the user's data directory and the process terminal.
pub fn run_live(
    action: GnomeExtensionAction,
    extension: &dyn IntegrationInstaller,
    out: &mut dyn Write,
) -> Result<(), AppError> {
    use std::io::IsTerminal;
    let localizer = crate::resolve_locale_from_env().localizer();
    let stdin = std::io::stdin();
    let interactive = stdin.is_terminal();
    let mut input = stdin.lock();
    let mut console = Console {
        input: &mut input,
        output: out,
        interactive,
        localizer: &localizer,
    };
    execute(action, extension, &mut console)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use std::path::PathBuf;

    use tessera_backend::IntegrationKind;
    use tessera_backend::integration::{InstallReport, IntegrationProbe, RemoveReport};
    use tessera_i18n::Localizer;

    use super::*;

    /// A terminal that refuses every byte written to it.
    struct Refused;

    impl Write for Refused {
        fn write(&mut self, _buffer: &[u8]) -> std::io::Result<usize> {
            Err(std::io::Error::new(
                std::io::ErrorKind::BrokenPipe,
                "output closed",
            ))
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// An extension directory that holds nothing and is never written.
    struct NoExtension;

    impl IntegrationProbe for NoExtension {
        fn kind(&self) -> IntegrationKind {
            IntegrationKind::ShellExtension
        }

        fn identifier(&self) -> &'static str {
            "tessera@example"
        }

        fn location(&self) -> PathBuf {
            PathBuf::from("/nowhere")
        }

        fn state(&self) -> IntegrationState {
            IntegrationState::Absent
        }
    }

    impl IntegrationInstaller for NoExtension {
        fn install(&self) -> std::io::Result<InstallReport> {
            unreachable!("the status command writes nothing")
        }

        fn remove(&self) -> std::io::Result<RemoveReport> {
            unreachable!("the status command removes nothing")
        }
    }

    #[test]
    fn a_terminal_that_refuses_the_answer_is_the_extension_failure_with_the_system_text() {
        let localizer = Localizer::with_locale("en");
        let mut input = Cursor::new(Vec::new());
        let mut output = Refused;
        let mut console = Console {
            input: &mut input,
            output: &mut output,
            interactive: true,
            localizer: &localizer,
        };

        let error = execute(GnomeExtensionAction::Status, &NoExtension, &mut console)
            .expect_err("the terminal refuses the answer");
        assert_eq!(error.message_id(), message_ids::GNOME_EXTENSION_FAILED);
        assert_eq!(error.detail(), Some("output closed"));
    }
}
