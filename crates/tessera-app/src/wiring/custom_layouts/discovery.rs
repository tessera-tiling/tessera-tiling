// SPDX-License-Identifier: GPL-3.0-or-later
//! Discovery, load checks and status of custom layout scripts.

use super::{App, Feature, Level, PathBuf, ScriptFailure, SessionChange};

impl App {
    /// Directory holding the user's `.js` layouts: `layouts/` beside the
    /// configuration file (`~/.config/tessera/layouts/`).
    pub(in crate::wiring) fn custom_layouts_directory(&self) -> Option<PathBuf> {
        Some(self.store.path().parent()?.join("layouts"))
    }

    /// Discovers the user's custom layouts again.
    ///
    /// A missing directory is the normal case. Any other I/O failure is
    /// reported as localized feedback and never aborts the session.
    pub fn refresh_custom_layouts(&mut self) {
        let Some(directory) = self.custom_layouts_directory() else {
            return;
        };
        if let Some(feedback) = self.layouts.discover(&directory, &self.localizer) {
            self.push_feedback(tessera_ui::hud::HudNotice::told(Level::Failure, feedback));
        }
        self.check_custom_layouts();
    }

    /// Forgets whether the discovered scripts load and asks the engine again, for each one that
    /// can be read. A session that may not use custom layouts runs none.
    pub(in crate::wiring) fn check_custom_layouts(&mut self) {
        let allowed = self.require(Feature::CUSTOM_LAYOUTS).is_ok();
        let mut readable = Vec::new();
        self.discovered_layouts = self
            .layouts
            .keys()
            .into_iter()
            .map(|key| match self.layouts.load(&key, &self.localizer) {
                Ok(script) => {
                    readable.push(script);
                    (key, None)
                }
                Err(error) => (key, Some(Err(ScriptFailure::Load(error)))),
            })
            .collect();
        if !allowed {
            readable.clear();
        }
        self.layouts.check_scripts(readable);
    }

    /// Takes the answers of the load checks, and tells an open preferences window.
    pub(super) fn take_custom_layout_checks(&mut self) {
        while let Some((key, answer)) = self.layouts.next_checked() {
            if let Some((_, loads)) = self
                .discovered_layouts
                .iter_mut()
                .find(|(discovered, _)| *discovered == key)
            {
                // The script loads, and failed on a monitor before this answer came.
                if answer.is_ok() && matches!(loads, Some(Err(ScriptFailure::Run(_)))) {
                    continue;
                }
                *loads = Some(answer.map_err(ScriptFailure::Load));
                self.record_preferences_change(SessionChange::Values);
            }
        }
    }

    /// Marks the script `key` by how its evaluation ended, `failure` being the feedback of one
    /// that failed, and tells an open preferences window. A script that works on one monitor
    /// stays marked while it fails on another.
    pub(super) fn mark_script(&mut self, key: &str, failure: Option<String>) {
        let fails_elsewhere = || {
            self.failed_layouts.keys().any(|output| {
                self.custom_layout_of(Some(*output))
                    .is_some_and(|layout| layout.key == key)
            })
        };
        if failure.is_none() && fails_elsewhere() {
            return;
        }
        let Some((_, loads)) = self
            .discovered_layouts
            .iter_mut()
            .find(|(discovered, _)| discovered == key)
        else {
            return;
        };
        *loads = match (&*loads, failure) {
            (Some(Err(ScriptFailure::Run(_))), None) => Some(Ok(())),
            (Some(Err(ScriptFailure::Load(_))), _) | (_, None) => return,
            (Some(Err(ScriptFailure::Run(known))), Some(feedback)) if *known == feedback => return,
            (_, Some(feedback)) => Some(Err(ScriptFailure::Run(feedback))),
        };
        self.record_preferences_change(SessionChange::Values);
    }

    /// The rows of the discovered layouts on the Layouts page.
    pub(in crate::wiring) fn custom_layout_rows(
        &self,
    ) -> Vec<tessera_ui::preferences::CustomLayoutRow> {
        use tessera_ui::preferences::{CustomLayoutRow, CustomLayoutStatus};
        self.discovered_layouts
            .iter()
            .map(|(key, loads)| CustomLayoutRow {
                id: key.clone(),
                name: format!("{key}.js"),
                status: match loads {
                    None => CustomLayoutStatus::Unknown,
                    Some(Ok(())) => CustomLayoutStatus::Loads,
                    Some(Err(ScriptFailure::Load(error))) => {
                        CustomLayoutStatus::Fails(error.render(&self.localizer))
                    }
                    Some(Err(ScriptFailure::Run(feedback))) => {
                        CustomLayoutStatus::Fails(feedback.clone())
                    }
                },
            })
            .collect()
    }

    /// Keys of the discovered custom layouts, in stable filename order.
    pub fn available_custom_layouts(&self) -> Vec<String> {
        self.layouts.keys()
    }
}
