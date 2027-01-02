// SPDX-License-Identifier: Elastic-2.0
//! Named layout presets: the active layout saved under a name, and applied again by it.

use crate::access::ProFeature;
use tessera_app::{AppError, CommandHandler, LicensePort};
use tessera_core::{Command, CoreError, Effect, Session, apply_layout_preset};

/// Runs `save-preset-<name>` and `apply-preset-<name>`. Deleting a preset stays in
/// the core: it frees data the user already has.
pub struct PresetHandler;

impl CommandHandler for PresetHandler {
    fn handles(&self, command: &Command) -> bool {
        matches!(
            unwrapped(command),
            Command::SavePreset(_) | Command::ApplyPreset(_)
        )
    }

    fn run(&self, session: &mut Session, command: Command) -> Result<Vec<Effect>, CoreError> {
        match unwrapped_owned(command) {
            Command::SavePreset(name) => {
                let name = preset_name(&name)?;
                let preset = session.layout_preset();
                session.presets.save(name, preset);
                Ok(Vec::new())
            }
            Command::ApplyPreset(name) => {
                let preset = session
                    .presets
                    .get(preset_name(&name)?)
                    .cloned()
                    .ok_or(CoreError::UnknownPreset)?;
                apply_layout_preset(session, &preset)
            }
            _ => Err(CoreError::Unhandled),
        }
    }

    /// Saving and applying a preset need [`ProFeature::LayoutPresets`].
    fn admit(
        &self,
        license: &dyn LicensePort,
        access: &tessera_app::LicenseState,
        _command: &Command,
    ) -> Result<(), AppError> {
        license.require(access, ProFeature::LayoutPresets.feature())
    }
}

/// A preset command runs the same on any output: `OnOutput` only aims layout choices.
fn unwrapped(command: &Command) -> &Command {
    match command {
        Command::OnOutput { command, .. } => unwrapped(command),
        other => other,
    }
}

fn unwrapped_owned(command: Command) -> Command {
    match command {
        Command::OnOutput { command, .. } => unwrapped_owned(*command),
        other => other,
    }
}

fn preset_name(name: &str) -> Result<&str, CoreError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        Err(CoreError::InvalidPresetName)
    } else {
        Ok(trimmed)
    }
}
