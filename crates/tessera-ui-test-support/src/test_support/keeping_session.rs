// SPDX-License-Identifier: GPL-3.0-or-later
//! A session that saves what its window asks for, for the suites that read a value after its
//! change.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_ui::Platform;
use tessera_ui::preferences::capture::keep;
use tessera_ui::preferences::{
    ChangeFailure, OpenWindowRow, OpenWindows, PreferencesChange, PreferencesModel,
};

use crate::conformance::{SessionState, swept_session};

/// The busy session of the sweep on one platform, with its open windows. A clone is the same
/// session.
#[derive(Clone)]
pub struct KeepingSession {
    model: Rc<RefCell<PreferencesModel>>,
    windows: Rc<Vec<OpenWindowRow>>,
}

impl KeepingSession {
    #[must_use]
    pub fn new(platform: Platform) -> Self {
        let (mut model, windows) = swept_session(SessionState::Populated, platform);
        model.general.accent_color = tessera_ui::accent::to_hex([53, 132, 228]);
        Self {
            model: Rc::new(RefCell::new(model)),
            windows: Rc::new(windows),
        }
    }

    /// The model of the session now.
    #[must_use]
    pub fn model(&self) -> PreferencesModel {
        self.model.borrow().clone()
    }

    /// The windows the session has open.
    #[must_use]
    pub fn windows(&self) -> OpenWindows {
        OpenWindows::Listed(self.windows.to_vec())
    }

    /// Saves `change`.
    pub fn save(&self, change: PreferencesChange) -> Result<(), ChangeFailure> {
        let mut model = self.model.borrow_mut();
        match change {
            PreferencesChange::SetTheme(theme) => model.general.theme = theme,
            PreferencesChange::SetLanguage(tag) => model.general.language = tag,
            PreferencesChange::SetAccentColor(color) => model.general.accent_color = color,
            PreferencesChange::MoveWorkspaceAssignment { index, to } => {
                let row = model.workspace_assignment_rows.remove(index);
                model.workspace_assignment_rows.insert(to, row);
            }
            change => keep(&mut model, &change),
        }
        Ok(())
    }
}
