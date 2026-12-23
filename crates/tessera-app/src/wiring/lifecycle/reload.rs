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
        self.store.yield_to_newer_choice();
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
            // As at the start: the desktops have the numbers of the file before the layouts go to
            // them by number. A failure comes back from the projection, which reads again.
            let _ = self.observe_backend();
            self.state.forget_layouts();
            self.problems.recovered = true;
        }
        // The file is in force from here, so its language is too, whatever the steps below answer.
        self.process_requests.insert(ProcessRequest::FollowLanguage);
        let mut commands = Vec::new();
        let (mut ctx, components) = self.components(&mut commands);
        for component in components {
            component.on_config_changed(&mut ctx);
        }
        match self.project(ProjectionCause::Reload) {
            Ok(projected) => diagnostics.extend(projected),
            Err(error) => {
                // The error takes the place of the answer that carries them.
                for diagnostic in &diagnostics {
                    report_diagnostic(&self.localizer, diagnostic);
                }
                return Err(error);
            }
        }
        self.tile_as_the_backend_allows();
        self.tell_recovery();
        Ok(diagnostics)
    }
}
