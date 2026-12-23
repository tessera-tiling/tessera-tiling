// SPDX-License-Identifier: GPL-3.0-or-later
//! A restore request asks before acting, from the About page
//! and from the tray alike.

use tessera_i18n::Localizer;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ConsentPrompt {
    pub title: String,
    pub body: String,
    pub confirm: String,
    pub cancel: String,
}

use crate::preferences::PreferencesChange;

/// Catalog id of the sentence a provider announces once the restore succeeded.
pub const RESET_LAYOUTS_DONE_ID: tessera_i18n::Message = tessera_i18n::ids::UI_RESET_LAYOUTS_DONE;

/// Whether the restore prompt is open: [`PreferencesChange::ResetLayouts`] comes
/// out of [`Self::confirm`] only, after [`Self::request`] opened the prompt.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ResetLayoutsConfirmation {
    asking: bool,
}

impl ResetLayoutsConfirmation {
    /// Opens the prompt; nothing is restored.
    pub fn request(&mut self) {
        self.asking = true;
    }

    /// Whether the prompt is open.
    pub const fn is_asking(&self) -> bool {
        self.asking
    }

    /// The person said yes: the change to emit. `None` when no prompt is open,
    /// so a stray call restores nothing.
    pub fn confirm(&mut self) -> Option<PreferencesChange> {
        std::mem::take(&mut self.asking).then_some(PreferencesChange::ResetLayouts)
    }

    /// The person said no (or closed the prompt): nothing was restored.
    pub fn cancel(&mut self) {
        self.asking = false;
    }
}

/// Words the prompt that asks before the layouts are restored.
pub fn reset_layouts_prompt(localizer: &Localizer) -> ConsentPrompt {
    ConsentPrompt {
        title: localizer.text("ui-reset-layouts-confirm-title"),
        body: localizer.text("ui-reset-layouts-confirm-body"),
        confirm: localizer.text("ui-reset-layouts-confirm"),
        cancel: localizer.text("ui-reset-layouts-cancel"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restore_runs_only_after_the_prompt_was_confirmed() {
        let mut flow = ResetLayoutsConfirmation::default();
        assert_eq!(flow.confirm(), None, "no prompt, no restore");
        flow.request();
        assert!(flow.is_asking());
        flow.cancel();
        assert_eq!(flow.confirm(), None, "a cancelled prompt restores nothing");
        flow.request();
        assert_eq!(flow.confirm(), Some(PreferencesChange::ResetLayouts));
        assert!(!flow.is_asking());
        assert_eq!(flow.confirm(), None, "one yes restores once");
    }
}
