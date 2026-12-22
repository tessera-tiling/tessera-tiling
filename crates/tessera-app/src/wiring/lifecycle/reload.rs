// SPDX-License-Identifier: GPL-3.0-or-later
//! Refresh the session from the configuration file.
use super::*;
impl App {
    /// Re-reads the configuration without ending the session (`SIGHUP`).
    ///
    /// An unreadable or invalid file leaves the running configuration and the
    /// tiled windows untouched and returns the error for the caller to report.
    /// A binding that loads but cannot be registered is another matter: the
    /// new file is already in force, so, as at the start, the failure is
    /// reported and the reload goes on with the observation and the layout
    /// pass, and returns the file's diagnostics.
    ///
    /// The remembered per-output layouts obey the
    /// `restore-layouts-on-launch` preference here too: the file carries both
    /// the preference and the remembered layouts, so a reload must not bring
    /// back what the user asked not to restore.
    pub(crate) fn reload_config(&mut self) -> Result<Vec<ConfigDiagnostic>, AppError> {
        self.reload_license();
        // A layout change still waiting for its save goes into the file first,
        // or the reload would bring back the older entry.
        self.flush_scheduled_save(true);
        let recovering = self.store.fault.is_some();
        if recovering {
            self.preferences_changes
                .insert(tessera_ui::preferences::SessionChange::Configuration);
        }
        let mut diagnostics = self.store.reload()?;
        if recovering {
            self.load_initial_values();
        }
        let mut commands = Vec::new();
        let (mut ctx, components) = self.components(&mut commands);
        for component in components {
            component.on_config_changed(&mut ctx);
        }
        diagnostics.extend(self.project(ProjectionCause::Reload)?);
        self.process_requests.insert(ProcessRequest::FollowLanguage);
        self.tile_as_the_backend_allows();
        if recovering {
            self.push_feedback(self.localizer.text(if self.state.policy.tiling_enabled {
                "ui-config-back"
            } else {
                "ui-config-off"
            }));
            // The other problems wait again, so none of them covers this notice.
            self.problems.start(self.clock.now());
        }
        Ok(diagnostics)
    }
}
