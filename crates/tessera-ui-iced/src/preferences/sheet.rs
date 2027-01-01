// SPDX-License-Identifier: GPL-3.0-or-later
//! The dialog window of the Preferences host: a question of the core or the sheet of the page.

use super::*;
use tessera_ui::preferences::PreferencesWindowPolicy;

impl Host {
    /// The page owns its sheet: it gets the dialog window while no
    /// question of the core is open.
    pub(super) fn sync_sheet(&mut self) {
        let tree = self
            .welcome
            .question
            .as_ref()
            .or_else(|| active_sheet(self.controller.question(), self.controller.page()));
        let dark = self.dark.get();
        let (_, height) = if self.welcome.active {
            self.welcome.size
        } else {
            self.size
        };
        match tree {
            Some(tree) => {
                let painted = dialogs::paint_tree(
                    &mut self.sheet,
                    &self.sheet_store,
                    tree,
                    &self.drawn,
                    &self.session.spoken(),
                    PreferencesWindowPolicy::dialog_width(
                        self.dialog_width,
                        self.controller.question().is_some(),
                    ),
                    height,
                );
                (self.services.paint_dialog)(Some(painted), dark);
                self.sheet_shown = true;
            }
            None if self.sheet_shown => {
                self.dialog_width = None;
                self.sheet = tessera_ui::toolkit::realize::Realizer::new(IcedFactory::new(
                    self.sheet_store.clone(),
                ));
                (self.services.paint_dialog)(None, dark);
                self.sheet_shown = false;
            }
            None => {}
        }
    }

    pub(crate) fn dialog_resized(&mut self, width: u32) {
        if PreferencesWindowPolicy::track_dialog_width(self.sheet_shown, self.dialog_width, width) {
            self.dialog_width = Some(width);
            self.sync_sheet();
        }
    }

    /// The reader closed the question's window (or the rule editor's): the question's cancel.
    pub(crate) fn dialog_closed(&mut self) {
        if self.welcome.active {
            return self.dismiss_welcome();
        }
        if self.controller.question().is_some() {
            self.handle_input(WindowInput::QuestionClosed);
        } else {
            self.handle_input(WindowInput::Escape);
        }
    }
}
