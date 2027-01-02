// SPDX-License-Identifier: GPL-3.0-or-later
//! `tessera kwin-script`: the opt-in KWin script, installed, updated and removed
//! only when the user asks for it and agrees. Normal startup never touches the script
//! directory (AGENTS.md, Never).

use std::io::{BufRead, Write};

use tessera_backend::integration::{IntegrationInstaller, IntegrationState};
use tessera_i18n::Localizer;

use crate::cli::KwinScriptAction;
use crate::{AppError, message_ids};

const CONSENT_INSTALL: &str = "cli-kwin-script-consent-install";
const CONSENT_REMOVE: &str = "cli-kwin-script-consent-remove";
const DECLINED: &str = "cli-kwin-script-declined";
const INSTALLED: &str = "cli-kwin-script-installed";
const ENABLED: &str = "cli-kwin-script-enabled";
const REMOVED: &str = "cli-kwin-script-removed";
const NOT_INSTALLED: &str = "cli-kwin-script-not-installed";
const STATUS_CURRENT: &str = "cli-kwin-script-status-current";
const STATUS_DRIFTED: &str = "cli-kwin-script-status-drifted";
const STATUS_UNREADABLE: &str = "cli-kwin-script-status-unreadable";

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
            AppError::with_detail(message_ids::KWIN_SCRIPT_FAILED, error.to_string())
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
            return Err(AppError::new(message_ids::KWIN_SCRIPT_NEEDS_CONSENT));
        }
        let text = self.localizer.text_with_pairs(key, pairs);
        write!(self.output, "{text} ")
            .and_then(|()| self.output.flush())
            .map_err(|error| {
                AppError::with_detail(message_ids::KWIN_SCRIPT_FAILED, error.to_string())
            })?;
        let mut answer = String::new();
        self.input.read_line(&mut answer).map_err(|error| {
            AppError::with_detail(message_ids::KWIN_SCRIPT_FAILED, error.to_string())
        })?;
        Ok(matches!(
            answer.trim().to_ascii_lowercase().as_str(),
            "y" | "yes"
        ))
    }
}

fn path_pair(script: &dyn IntegrationInstaller) -> [(&'static str, String); 1] {
    [("path", script.location().display().to_string())]
}

/// Runs one `tessera kwin-script` action against `script`.
pub fn execute(
    action: KwinScriptAction,
    script: &dyn IntegrationInstaller,
    console: &mut Console<'_>,
) -> Result<(), AppError> {
    let failed = |error: std::io::Error| {
        AppError::with_detail(message_ids::KWIN_SCRIPT_FAILED, error.to_string())
    };
    let path = path_pair(script);
    match action {
        KwinScriptAction::Status => match script.state() {
            IntegrationState::Current => console.say(STATUS_CURRENT, &path),
            IntegrationState::Absent => console.say(NOT_INSTALLED, &path),
            IntegrationState::Drifted => console.say(STATUS_DRIFTED, &path),
            IntegrationState::Unreadable(detail) => console.say(
                STATUS_UNREADABLE,
                &[(path[0].0, path[0].1.clone()), ("detail", detail)],
            ),
        },
        KwinScriptAction::Install { yes } => {
            if !console.consent(yes, CONSENT_INSTALL, &path)? {
                return console.say(DECLINED, &[]);
            }
            // The install counts only when the bytes on disk are the shipped ones.
            let report = script.install().map_err(failed)?;
            console.say(INSTALLED, &path)?;
            use tessera_backend::integration::InstallReport;
            match report {
                InstallReport::NextLogin => console.say("cli-kwin-script-next-login", &[]),
                InstallReport::Enabled => console.say(ENABLED, &[]),
                InstallReport::NotEnabled(detail) => {
                    console.say("cli-kwin-script-enable-failed", &[("detail", detail)])
                }
                // KWin has no main switch for its scripts.
                InstallReport::AllOff => Ok(()),
            }
        }
        KwinScriptAction::Remove { yes } => {
            if script.state() == IntegrationState::Absent {
                return console.say(NOT_INSTALLED, &path);
            }
            if !console.consent(yes, CONSENT_REMOVE, &path)? {
                return console.say(DECLINED, &[]);
            }
            for detail in script.remove().map_err(failed)?.cleanup_failures {
                console.say("cli-kwin-script-cleanup-warning", &[("detail", detail)])?;
            }
            console.say(REMOVED, &path)
        }
    }
}

/// The real command: the script of the user's data directory and the process terminal.
pub fn run_live(
    action: KwinScriptAction,
    script: &dyn IntegrationInstaller,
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
    execute(action, script, &mut console)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use tessera_backend::integration::IntegrationProbe;
    use tessera_backend_kwin::install::KwinScript;
    use tessera_i18n::Localizer;

    use super::*;

    fn console<'a>(
        input: &'a mut Cursor<Vec<u8>>,
        output: &'a mut Vec<u8>,
        interactive: bool,
        localizer: &'a Localizer,
    ) -> Console<'a> {
        Console {
            input,
            output,
            interactive,
            localizer,
        }
    }

    use tessera_backend::integration::{InstallReport, RemoveReport};

    struct Script(InstallReport);
    impl IntegrationProbe for Script {
        fn identifier(&self) -> &'static str {
            "test-script"
        }
        fn kind(&self) -> tessera_backend::IntegrationKind {
            tessera_backend::IntegrationKind::CompositorScript
        }
        fn location(&self) -> std::path::PathBuf {
            "/test/script".into()
        }
        fn state(&self) -> IntegrationState {
            IntegrationState::Current
        }
    }
    impl IntegrationInstaller for Script {
        fn install(&self) -> std::io::Result<InstallReport> {
            Ok(self.0.clone())
        }
        fn remove(&self) -> std::io::Result<RemoveReport> {
            Ok(RemoveReport {
                cleanup_failures: vec!["first".into(), "second".into()],
            })
        }
    }
    #[test]
    fn kwin_script_install_reports_activation_and_each_cleanup_failure() {
        let localizer = Localizer::with_locale("en");
        for (report, expected) in [
            (InstallReport::Enabled, localizer.text(ENABLED)),
            (
                InstallReport::NextLogin,
                localizer.text("cli-kwin-script-next-login"),
            ),
            (
                InstallReport::NotEnabled("refused".into()),
                "refused".to_owned(),
            ),
        ] {
            let mut input = Cursor::new(Vec::new());
            let mut output = Vec::new();
            let mut console = console(&mut input, &mut output, false, &localizer);
            let script = Script(report);
            execute(
                KwinScriptAction::Install { yes: true },
                &script,
                &mut console,
            )
            .unwrap();
            execute(
                KwinScriptAction::Remove { yes: true },
                &script,
                &mut console,
            )
            .unwrap();
            let text = String::from_utf8(output).unwrap();
            assert!(
                text.contains(&expected) && text.contains("first") && text.contains("second"),
                "{text}"
            );
        }
    }

    #[test]
    fn consent_refused_writes_nothing() {
        let home = tempfile::tempdir().unwrap();
        let localizer = Localizer::with_locale("en");
        let mut input = Cursor::new(b"n\n".to_vec());
        let mut output = Vec::new();
        let mut console = console(&mut input, &mut output, true, &localizer);

        let script = KwinScript::new(home.path().to_owned());

        execute(
            KwinScriptAction::Install { yes: false },
            &script,
            &mut console,
        )
        .expect("refusal is not an error");

        assert!(
            !script.location().exists(),
            "a refused install writes nothing"
        );
    }

    #[test]
    fn consent_missing_without_a_terminal_is_an_error_and_writes_nothing() {
        let home = tempfile::tempdir().unwrap();
        let localizer = Localizer::with_locale("en");
        let mut input = Cursor::new(Vec::new());
        let mut output = Vec::new();
        let mut console = console(&mut input, &mut output, false, &localizer);

        let script = KwinScript::new(home.path().to_owned());

        let error = execute(
            KwinScriptAction::Install { yes: false },
            &script,
            &mut console,
        )
        .expect_err("no consent and nobody to ask");
        assert_eq!(error.message_id(), message_ids::KWIN_SCRIPT_NEEDS_CONSENT);
        assert!(
            !script.location().exists(),
            "a missing consent writes nothing"
        );
    }
}
