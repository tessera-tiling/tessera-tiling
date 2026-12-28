// SPDX-License-Identifier: GPL-3.0-or-later
//! What the Qt preferences window reads and reports through: the application's snapshot and
//! change channel, the opener of its links and the notices it shares with the controller. The
//! window's sections, pages and search are the core's (`tessera_ui::preferences::window_controller`);
//! [`QtApp`](super::app::QtApp) runs them.

use std::cell::RefCell;
use std::rc::Rc;
use tessera_i18n::Localizer;
use tessera_ui::extension::SectionContribution;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel, WindowPicker};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::{ChangeFailure, Opener, UnsupportedOpener};

use crate::peers::factory::{content, window};

/// The messages that take the `modifier` argument, the key that reorders with the arrows.
const ORDER_HINT_IDS: [&str; 1] = ["ui-rules-order-keys"];

/// The text of `id` in `localizer`, with `modifier` set to `Alt` for the order hints only.
pub fn text_in(localizer: &Localizer, id: &str) -> String {
    if ORDER_HINT_IDS.contains(&id) {
        use tessera_ui::toolkit::design_values::DesignValues;
        localizer.text_with_pairs(
            id,
            &[(
                "modifier",
                DesignValues::QT_RULE_REORDER_MODIFIER.to_owned(),
            )],
        )
    } else {
        localizer.text(id)
    }
}

/// What the window reads and reports through: the application's snapshot and change
/// channel (the same `on_change` the GTK window reports through, so a refusal reaches the
/// reader the same way).
#[derive(Clone)]
pub struct Services {
    /// The drawn values every page of the window is realized with.
    pub drawn: DrawnValues,
    pub snapshot: Rc<dyn Fn() -> PreferencesModel>,
    pub on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>,
    pub open_windows: Rc<dyn Fn() -> OpenWindows>,
    pub click_picker: Option<Rc<dyn WindowPicker>>,
    /// What opens the links of the pages; unsupported until the application hands one.
    pub opener: Rc<dyn Opener>,
    /// The pages of the sections the extensions of the build add.
    pub sections: Vec<std::sync::Arc<dyn SectionContribution>>,
    /// The notices of the window, shared by every session and controller over it: a rebuilt
    /// window keeps them, and the core owns whether the look applies from the next start.
    pub notices: Rc<RefCell<NoticesState>>,
}

impl Services {
    pub fn new(
        drawn: DrawnValues,
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
        on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>,
    ) -> Self {
        Self {
            drawn,
            snapshot,
            on_change,
            open_windows: Rc::new(|| OpenWindows::Unsupported),
            click_picker: None,
            opener: Rc::new(UnsupportedOpener),
            sections: Vec::new(),
            notices: Rc::new(RefCell::new(NoticesState::new(
                window(),
                content(),
                true,
                false,
            ))),
        }
    }

    pub fn with_open_windows(mut self, open_windows: Rc<dyn Fn() -> OpenWindows>) -> Self {
        self.open_windows = open_windows;
        self
    }

    pub fn with_click_picker(mut self, picker: Option<Rc<dyn WindowPicker>>) -> Self {
        self.click_picker = picker;
        self
    }

    pub fn with_opener(mut self, opener: Rc<dyn Opener>) -> Self {
        self.opener = opener;
        self
    }

    pub fn with_sections(mut self, sections: Vec<std::sync::Arc<dyn SectionContribution>>) -> Self {
        self.sections = sections;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::text_in;
    use tessera_i18n::Localizer;

    #[test]
    fn order_hint_carries_its_modifier_argument() {
        let localizer = Localizer::with_locale(tessera_i18n::FALLBACK_LOCALE);
        assert!(text_in(&localizer, "ui-rules-order-keys").contains("Alt"));
    }
}
