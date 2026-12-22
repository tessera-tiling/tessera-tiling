// SPDX-License-Identifier: GPL-3.0-or-later
//! A failed start owns no writable document. Only a fresh read can release it.
use super::*;
use crate::wiring::{App, config_apply::checked_policy};
use tessera_core::{Command, Effect};

#[derive(Clone, Debug)]
pub(in crate::wiring) struct Fault {
    pub(in crate::wiring) line: Option<usize>,
    pub(in crate::wiring) setting: Option<String>,
    pub(in crate::wiring) source: Option<String>,
    pub(in crate::wiring) error: AppError,
    text: Option<String>,
}
fn failure(error: ConfigError, text: Option<String>) -> Fault {
    let line = match &error {
        ConfigError::Parse { line, .. } => *line,
        _ => None,
    };
    let setting = match &error {
        ConfigError::Invalid { field, .. } => Some(field.clone()),
        _ => None,
    };
    let source = line
        .and_then(|n| text.as_ref()?.lines().nth(n.checked_sub(1)?))
        .map(str::to_owned);
    Fault {
        line,
        setting,
        source,
        error: AppError::config_error(&error),
        text,
    }
}
type Document = (AppConfig, Vec<ConfigDiagnostic>, Option<String>);
pub(super) fn read(path: &Path, overrides: &ConfigOverrides) -> Result<Document, Box<Fault>> {
    let text = read_file_text(path).map_err(|source| {
        Box::new(failure(
            ConfigError::Read {
                path: path.into(),
                source,
            },
            None,
        ))
    })?;
    decode(path, overrides, text)
}

pub(super) fn decode(
    path: &Path,
    overrides: &ConfigOverrides,
    text: Option<String>,
) -> Result<Document, Box<Fault>> {
    let Some(text) = text else {
        return Ok((
            AppConfig::default(),
            vec![ConfigDiagnostic {
                code: message_ids::CONFIG_DEFAULTS.as_str().into(),
                field: None,
                detail: path.display().to_string(),
                args: Vec::new(),
            }],
            None,
        ));
    };
    let (config, diagnostics) = tessera_config::persistence::decode_config(&text, path)
        .map_err(|error| Box::new(failure(error, Some(text.clone()))))?;
    let mut effective = config.clone();
    effective.apply_overrides(overrides);
    let settings = effective
        .project()
        .map_err(|error| Box::new(failure(error, Some(text.clone()))))?;
    checked_policy(&Default::default(), &settings)
        .map_err(|error| Box::new(failure(error, Some(text.clone()))))?;
    Ok((config, diagnostics, Some(text)))
}
impl ConfigStore {
    pub(in crate::wiring) fn refuse_while_broken(&self) -> Result<(), AppError> {
        if self.fault.is_some() {
            return Err(AppError::new(tessera_i18n::ids::ERROR_CONFIG_PAUSED));
        }
        Ok(())
    }
    pub(in crate::wiring) fn allow_arrangement(&self) -> Result<(), AppError> {
        if self.stopped {
            return Err(AppError::new(tessera_i18n::ids::ERROR_WINDOW_STOPPED));
        }
        self.refuse_while_broken()
    }
    pub(in crate::wiring) fn stable_correction(&mut self, now: Instant) -> bool {
        let Some(fault) = &self.fault else {
            return false;
        };
        if self.checked.is_some_and(|last| {
            now.saturating_duration_since(last) < tessera_core::timing::HEARTBEAT
        }) {
            return false;
        }
        self.checked = Some(now);
        let text = read_file_text(&self.path).ok().flatten();
        if text.is_none() || text == fault.text {
            self.candidate = None;
            return false;
        }
        let stable = self.candidate == text;
        self.candidate = text;
        if stable {
            self.confirmed = self.candidate.take();
        }
        stable
    }
}

impl App {
    /// Whether two heartbeats saw the same corrected document.
    pub fn correction_due(&mut self) -> bool {
        self.store.stable_correction(self.clock.now())
    }
    pub(in crate::wiring) fn check_paused(&self, command: &Command) -> Result<(), AppError> {
        if self.store.allow_arrangement().is_ok() {
            return Ok(());
        }
        match command {
            Command::Relaunch
            | Command::RestoreSlot { .. }
            | Command::RestoreSlotOptions { .. } => return Ok(()),
            _ if self.store.stopped => return self.store.allow_arrangement(),
            Command::RestoreWindowPositions | Command::SelectWorkspace(_) => return Ok(()),
            Command::SelectLayout(_)
            | Command::ToggleLayout(_)
            | Command::CycleLayout { .. }
            | Command::ReevaluateWindows
            | Command::EnableTiling
            | Command::DisableTiling
            | Command::SaveFocusedWindowRule
            | Command::ToggleTiling => return self.store.refuse_while_broken(),
            _ => {}
        }
        let mut scratch = self.state.clone();
        let effects = self
            .run_command(&mut scratch, command.clone())
            .map_err(|e| AppError::command(&e))?;
        if scratch.policy != self.state.policy
            || scratch.layouts() != self.state.layouts()
            || scratch.presets != self.state.presets
            || effects.iter().any(|e| {
                matches!(
                    e,
                    Effect::SaveFocusedWindowRule { .. }
                        | Effect::SetTilingEnabled { .. }
                        | Effect::SetFocusFollowsMouse { .. }
                        | Effect::SetNewWindowsToMain { .. }
                        | Effect::ApplyFrames { .. }
                )
            })
        {
            return self.store.refuse_while_broken();
        }
        Ok(())
    }
}

impl Fault {
    pub(in crate::wiring) fn title(&self, l: &Localizer, tray: bool) -> String {
        use tessera_i18n::ids::*;
        use tessera_ui::toolkit::component::{TextArg, TextRef};
        if let Some(line) = self.line {
            TextRef::new(if tray { UI_CONFIG_TRAY } else { UI_CONFIG_LINE })
                .arg("line", TextArg::Data(line.to_string()))
                .resolve(l)
        } else if let Some(setting) = &self.setting {
            TextRef::new(UI_CONFIG_SETTING)
                .arg("setting", TextArg::Data(setting.clone()))
                .resolve(l)
        } else {
            l.text(UI_CONFIG_READ)
        }
    }
    pub(in crate::wiring) fn view(
        &self,
        l: &Localizer,
    ) -> tessera_ui::preferences::ConfigurationFault {
        tessera_ui::preferences::ConfigurationFault {
            title: self.title(l, false),
            code: self
                .line
                .zip(self.source.as_ref())
                .map(|(n, s)| format!("{n}  {s}")),
            reason: self.error.render(l),
        }
    }
    pub(in crate::wiring) fn notice(&self, l: &Localizer) -> tessera_ui::hud::HudNotice {
        use tessera_i18n::ids::*;
        use tessera_ui::{
            hud::{HudNotice, NoticeAction},
            toolkit::component::TextRef,
            tray::TrayAction,
        };
        HudNotice::from(format!(
            "{}\n{}",
            self.title(l, true),
            l.text(UI_CONFIG_UNMOVED)
        ))
        .with_actions(
            NoticeAction {
                label: TextRef::new(UI_CONFIG_PREFERENCES),
                action: TrayAction::OpenPreferences,
            },
            Some(NoticeAction {
                label: TextRef::new(UI_CONFIG_OPEN),
                action: TrayAction::OpenConfigFile,
            }),
            l,
        )
    }
}

impl App {
    pub(crate) fn allow_arrangement(&self) -> Result<(), AppError> {
        self.store.allow_arrangement()
    }

    pub(crate) fn stopped(&self) -> bool {
        self.store.stopped
    }

    /// Once terminal, no queued work or new command may touch the lost connection, and the loop
    /// drops its watch: nobody reads an event any more, and an unread one keeps it ready.
    pub(crate) fn stop_arranging(&mut self) -> tessera_ui::hud::HudNotice {
        use tessera_ui::{
            hud::{HudNotice, NoticeAction},
            toolkit::component::TextRef,
            tray::TrayAction,
        };
        self.store.stopped = true;
        self.backend_reopened = true;
        self.problems.recovered = false;
        self.effects.clear();
        self.state.update_policy(|p| p.tiling_enabled = false);
        self.preferences_changes
            .insert(tessera_ui::preferences::SessionChange::Configuration);
        HudNotice::from(format!(
            "{}\n{}",
            self.localizer.text("error-window-stopped"),
            self.localizer.text("ui-config-still")
        ))
        .with_actions(
            NoticeAction {
                label: TextRef::new(tessera_i18n::ids::UI_TRAY_RELAUNCH),
                action: TrayAction::Relaunch,
            },
            None,
            &self.localizer,
        )
    }
}

#[test]
fn broken_configuration_names_the_setting_rejected_by_projection() {
    let mut settings = AppConfig::default().project().unwrap();
    settings.resize_step = 2.0;
    let error = checked_policy(&Default::default(), &settings).unwrap_err();
    let fault = failure(error, None);
    assert_eq!(fault.setting.as_deref(), Some("window-resize-step"));
}
