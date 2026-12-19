// SPDX-License-Identifier: GPL-3.0-or-later
//! The texts and actions of the Preferences window frame that providers used to name with their
//! own strings: the catalog id of each shell text, and the actions a window exposes to the
//! tray, the launcher and the keyboard.

use tessera_i18n::{Localizer, Message, ids};

use super::pages::dialogs::DialogRequest;
use super::window_controller::WindowInput;
use crate::SectionId;

/// A text of the window frame, by its catalog id.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ShellText {
    /// The title of the window.
    Title,
    /// The brand at the head of the sidebar.
    Brand,
    /// The placeholder of the search field.
    SearchPlaceholder,
    /// The accessible label of the search field.
    SearchLabel,
    /// The keyboard hint beside the search field.
    ShortcutHint,
    /// What the results say when nothing matched.
    NoResults,
    /// How many results there are; takes `$count`.
    ResultCount,
}

impl ShellText {
    /// Every shell text.
    pub const ALL: [Self; 7] = [
        Self::Title,
        Self::Brand,
        Self::SearchPlaceholder,
        Self::SearchLabel,
        Self::ShortcutHint,
        Self::NoResults,
        Self::ResultCount,
    ];

    /// The catalog id of the text.
    #[must_use]
    pub const fn id(self) -> Message {
        match self {
            Self::Title => ids::UI_PREFERENCES_TITLE,
            Self::Brand => ids::UI_NAV_BRAND,
            Self::SearchPlaceholder => ids::UI_NAV_SEARCH_PLACEHOLDER,
            Self::SearchLabel => ids::UI_NAV_SEARCH_LABEL,
            Self::ShortcutHint => ids::UI_NAV_SEARCH_SHORTCUT,
            Self::NoResults => ids::UI_NAV_SEARCH_NO_RESULTS,
            Self::ResultCount => ids::UI_NAV_SEARCH_RESULT_COUNT,
        }
    }

    /// The text in `localizer`'s language; [`Self::ResultCount`] for `count` results.
    #[must_use]
    pub fn text(self, localizer: &Localizer, count: usize) -> String {
        if self == Self::ResultCount {
            let mut args = tessera_i18n::FluentArgs::new();
            args.set("count", count as u128);
            return localizer.text_with(self.id().as_str(), &args);
        }
        localizer.text(self.id().as_str())
    }
}

/// An action a Preferences window exposes by name to the tray, the launcher and the keyboard.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum WindowAction {
    /// Show the page of a section; the section is the parameter.
    ShowSection,
    /// Read a fresh snapshot into every part that shows the session, keeping drafts.
    FollowSession,
    /// Ask before the layouts are restored.
    AskResetLayouts,
}

impl WindowAction {
    /// Every window action.
    pub const ALL: [Self; 3] = [
        Self::ShowSection,
        Self::FollowSession,
        Self::AskResetLayouts,
    ];

    /// The name the toolkit registers the action under.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::ShowSection => "show-section",
            Self::FollowSession => "follow-session",
            Self::AskResetLayouts => "ask-reset-layouts",
        }
    }

    /// The action registered as `name`.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|action| action.name() == name)
    }

    /// What the window controller hears when the action fires with `parameter`; `None` when
    /// the parameter names no section.
    #[must_use]
    pub fn input(self, parameter: Option<&str>) -> Option<WindowInput> {
        Some(match self {
            Self::ShowSection => WindowInput::SectionPicked(SectionId::from_id(parameter?)?),
            Self::FollowSession => WindowInput::ModelChanged,
            Self::AskResetLayouts => WindowInput::Ask {
                request: DialogRequest::ResetLayouts,
                focus_return: None,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shell_text_exists_in_every_shipped_locale() {
        for locale in tessera_i18n::shipped_locales() {
            let localizer = Localizer::with_locale(locale);
            for text in ShellText::ALL {
                let shown = text.text(&localizer, 2);
                assert!(!shown.is_empty(), "{locale}: {text:?}");
                assert_ne!(shown, text.id().as_str(), "{locale}: {text:?} is missing");
            }
        }
    }

    #[test]
    fn window_actions_round_trip_their_names_and_reach_the_controller() {
        for action in WindowAction::ALL {
            assert_eq!(WindowAction::from_name(action.name()), Some(action));
        }
        let section = SectionId::all()[1];
        assert!(matches!(
            WindowAction::ShowSection.input(Some(section.id())),
            Some(WindowInput::SectionPicked(s)) if s == section
        ));
        assert!(WindowAction::ShowSection.input(Some("nowhere")).is_none());
        assert!(matches!(
            WindowAction::AskResetLayouts.input(None),
            Some(WindowInput::Ask {
                request: DialogRequest::ResetLayouts,
                ..
            })
        ));
    }
}
