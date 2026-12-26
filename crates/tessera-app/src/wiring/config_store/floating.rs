// SPDX-License-Identifier: GPL-3.0-or-later
//! The removal of one floating rule and its undo.

use tessera_settings::RemovedFloatingRule;

use super::ConfigStore;
use crate::AppError;

impl ConfigStore {
    /// Removes and saves one rule, retaining its template and syntax only after
    /// a successful write. A failed removal leaves the previous undo intact.
    pub(in crate::wiring) fn remove_floating_rule(
        &mut self,
        index: usize,
    ) -> Result<bool, AppError> {
        let previous = self.config.clone();
        let Some(removed) = self.config.remove_floating_rule(index) else {
            return Ok(false);
        };
        let source = self.file_text.clone();
        self.save_or_restore(previous)?;
        self.floating_undo = Some((removed, source));
        Ok(true)
    }

    /// Uses the saved removal rather than the UI's typed-only row. The source
    /// supplies formatting, never values that could overwrite a later edit.
    pub(in crate::wiring) fn restore_floating_rule(
        &mut self,
        removed: RemovedFloatingRule,
    ) -> Result<(), AppError> {
        let previous = self.config.clone();
        let undo = self.floating_undo.take();
        let matching = undo
            .as_ref()
            .filter(|(saved, _)| saved.index == removed.index && saved.bundle == removed.bundle);
        let (removed, source) = matching.map_or((removed, None), |(saved, source)| {
            (saved.clone(), source.as_deref())
        });
        self.config.restore_floating_rule(removed);
        let result = self.save_from(source, || {});
        if result.is_err() {
            self.config = previous;
            self.failed_change_stays = false;
            self.floating_undo = undo;
        }
        result
    }
}
