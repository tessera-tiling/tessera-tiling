// SPDX-License-Identifier: GPL-3.0-or-later
//! The rich panels of the preferences window, and the section each one belongs to.
//!
//! The window shows one section at a time. The rich panels (the rules editor, the gallery of
//! the layouts, the diagnostics report) open over the section page: the window loads the panel
//! in a Qt `Loader` (see `qml/PreferencesWindow.qml`) and goes back to the section page when the
//! reader leaves it. This module is the plain half of that navigation, so the rule that decides
//! which panel belongs to which section is testable without a display.
//!
//! A panel is not a section: every panel belongs to a section that already exists in the
//! shared table ([`tessera_ui::SectionId`]), and the provider never declares a section of
//! its own.

use tessera_ui::SectionId;

/// A rich panel the window can open on top of the section page.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Panel {
    /// The rules editor, of the rules section.
    Rules,
    /// The gallery of the layouts, of the layouts section.
    Layouts,
}

impl Panel {
    /// Every panel, in the order the sections declare them.
    pub const ALL: [Panel; 2] = [Panel::Rules, Panel::Layouts];

    /// The section the panel belongs to.
    pub const fn section(self) -> SectionId {
        match self {
            Panel::Rules => SectionId::Rules,
            Panel::Layouts => SectionId::Layouts,
        }
    }

    /// The name of the panel in the `panel` role of the sidebar model: the key the window picks
    /// the title and the component by (empty in the role when the section has no panel).
    pub const fn role(self) -> &'static str {
        match self {
            Panel::Rules => "rules",
            Panel::Layouts => "layouts",
        }
    }

    /// Whether the panel is its section's page, under the heading of the page, instead of a
    /// page the reader opens with a button (`inlinePanel` in `qml/PreferencesWindow.qml` says
    /// the same): it opens with the section and has no way back.
    pub const fn inline(self) -> bool {
        matches!(self, Panel::Layouts | Panel::Rules)
    }

    /// The QML type the window loads for this panel. The window does not look the name up: it
    /// picks the component by the `panel` role (`sourceComponent` in `qml/PreferencesWindow.qml`),
    /// and `the_rules_page_is_its_panel_without_a_back_button` (`qt_ui` `window::sidebar`) and
    /// `the_layouts_page_draws_its_rows_in_its_panel_in_one_scroll` (`window::header_pages`) check
    /// that the loaded item has this type.
    pub const fn component(self) -> &'static str {
        match self {
            Panel::Rules => "RulesPagePanel",
            Panel::Layouts => "LayoutGalleryPanel",
        }
    }

    /// The catalog id of the panel's title.
    pub const fn title_id(self) -> &'static str {
        match self {
            Panel::Rules => "ui-label-rules-list",
            Panel::Layouts => "ui-section-layouts-available",
        }
    }
}

/// The panel of the section, when the section has one.
pub fn panel_of(section: SectionId) -> Option<Panel> {
    Panel::ALL
        .into_iter()
        .find(|panel| panel.section() == section)
}

/// The `panel` role of the About section, whose page is `AboutPanel`. About is not a rich
/// panel the reader opens over a page: the shared page builder lists no control for it
/// (`SectionId::About` has no rows), so the window shows `AboutPanel` as the page itself, with
/// no button to open it and none to leave it.
pub const ABOUT_ROLE: &str = "about";

/// The `panel` role of the Areas and windows section, whose page is `AreasPanel` itself: it draws
/// the tree of `tessera_ui::preferences::pages::areas::page`, realized by `platform::areas`.
pub const AREAS_ROLE: &str = "areas";

/// The `panel` role of the Shortcuts section, whose page is `ShortcutsPanel` itself: it draws
/// the tree of `tessera_ui::preferences::pages::shortcuts::page`, realized by `platform::shortcuts`.
pub const SHORTCUTS_ROLE: &str = "shortcuts";

/// The QML type of the Shortcuts page.
pub const SHORTCUTS_COMPONENT: &str = "ShortcutsPanel";

/// The `panel` role of the settings sections (Application, Appearance, Mouse) and of
/// every other section without a panel of its own (the contributed ones), whose page is `SettingsPanel`: it draws the tree `tessera_ui` declares for the section,
/// realized by `platform::settings` from `preferences::pages::settings`.
pub const SETTINGS_ROLE: &str = "settings";

/// The QML type of the settings pages.
pub const SETTINGS_COMPONENT: &str = "SettingsPanel";

/// Whether `slug` names a page that is already part of its section.
pub fn is_inline_panel(slug: &str) -> bool {
    [ABOUT_ROLE, AREAS_ROLE, SHORTCUTS_ROLE, SETTINGS_ROLE].contains(&slug)
        || Panel::ALL
            .into_iter()
            .any(|panel| panel.role() == slug && panel.inline())
}

/// The `panel` role of the section: the name of its panel, [`ABOUT_ROLE`] for the section that
/// is a page of its own, and [`SETTINGS_ROLE`] for every other section: its page is the tree
/// the core declares, drawn by the settings panel.
pub fn panel_role(section: SectionId) -> &'static str {
    match panel_of(section) {
        Some(panel) => panel.role(),
        None if section == SectionId::About => ABOUT_ROLE,
        None if section == SectionId::Session => AREAS_ROLE,
        None if section == SectionId::Shortcuts => SHORTCUTS_ROLE,
        None => SETTINGS_ROLE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_panel_policy_covers_page_roles_and_rich_panels() {
        for slug in [ABOUT_ROLE, AREAS_ROLE, SHORTCUTS_ROLE, SETTINGS_ROLE] {
            assert!(is_inline_panel(slug));
        }
        for panel in Panel::ALL {
            assert!(is_inline_panel(panel.role()));
        }
        assert!(!is_inline_panel(""));
    }

    #[test]
    fn every_section_without_a_panel_of_its_own_is_drawn_from_its_tree() {
        for section in tessera_ui::preferences::pages::settings_state::sections()
            .iter()
            .copied()
        {
            assert_eq!(panel_role(section), SETTINGS_ROLE, "{section:?}");
        }
        for section in SectionId::all().iter().copied() {
            assert!(!panel_role(section).is_empty(), "{section:?}");
        }
    }
}
