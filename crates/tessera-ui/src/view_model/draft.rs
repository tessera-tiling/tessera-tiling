// SPDX-License-Identifier: GPL-3.0-or-later
//! The editable draft of the preferences and the localized controls of every section.
//!
//! [`PreferencesDraft`] holds a [`UiModel`](super::UiModel) and answers, per section, the neutral
//! control descriptors every provider renders; one submodule per page holds that page's
//! descriptors.

mod about;
pub(crate) mod application;
mod layouts;
mod mouse;
mod rules;
mod shortcuts;
pub(crate) mod spacing;

use super::{ControlGroup, PreferencesPage, SectionControlDescriptor, UiModel, toggle_row};
use crate::SectionId;
use crate::preferences::edit::ControlId;
use crate::preferences::sections::page_description_id;
use tessera_i18n::Localizer;

/// Editable draft state for preferences.
#[derive(Clone, Debug, PartialEq)]
pub struct PreferencesDraft {
    pub model: UiModel,
    pub float_rules_text: String,
}

impl PreferencesDraft {
    /// Creates a draft from an initial [`UiModel`].
    pub fn from_model(model: UiModel) -> Self {
        let float_rules_text = model
            .preferences
            .floating
            .applications
            .iter()
            .map(|app| app.bundle_id.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        Self {
            model,
            float_rules_text,
        }
    }

    pub fn for_locale(locale: &str) -> Self {
        Self::from_model(UiModel::for_locale(locale))
    }

    /// Returns all localized controls for `section`.
    pub fn section_controls(&self, section: SectionId) -> Vec<SectionControlDescriptor> {
        self.section_controls_with(section, &self.model.localizer())
    }

    /// Serves `section_controls` and `pages` with an already-loaded `Localizer`.
    /// A section without controls shows only its heading. A control the session cannot back
    /// (`GeneralPaneModel::unavailable`) is left out, never shown disabled with a reason.
    fn section_controls_with(
        &self,
        section: SectionId,
        localizer: &Localizer,
    ) -> Vec<SectionControlDescriptor> {
        let unavailable = &self.model.preferences.general.unavailable;
        let mut controls = self.section_controls_unchecked(section, localizer);
        controls.retain(|control| !unavailable.contains_key(&control.id));
        controls
    }

    fn section_controls_unchecked(
        &self,
        section: SectionId,
        localizer: &Localizer,
    ) -> Vec<SectionControlDescriptor> {
        match section {
            SectionId::Application => self.application_controls(localizer),
            SectionId::Session => {
                let on_move = ControlGroup {
                    id: tessera_i18n::ids::UI_SECTION_AREAS_ON_MOVE,
                    title: tessera_i18n::ids::UI_SECTION_AREAS_ON_MOVE.text(localizer),
                };
                let prefs = &self.model.preferences;
                // The move of the Areas and windows page: whether the view
                // goes along with the moved window.
                let controls = vec![
                    toggle_row(
                        localizer,
                        ControlId::FollowThrown.id(),
                        (
                            tessera_i18n::ids::UI_LABEL_FOLLOW_SPACE_THROWN_WINDOWS,
                            tessera_i18n::ids::UI_TOOLTIP_FOLLOW_SPACE_THROWN_WINDOWS,
                        ),
                        prefs.general.follow_space_thrown_windows,
                    )
                    .in_group(&on_move),
                    toggle_row(
                        localizer,
                        ControlId::ReturnMonitor.id(),
                        (
                            tessera_i18n::ids::UI_LABEL_RETURN_MONITOR,
                            super::pages::areas::return_monitor_description(prefs),
                        ),
                        prefs.general.return_windows_with_monitor,
                    )
                    .in_group(&ControlGroup {
                        id: tessera_i18n::ids::UI_SECTION_RETURN_MONITORS,
                        title: tessera_i18n::ids::UI_SECTION_RETURN_MONITORS.text(localizer),
                    }),
                ];
                controls
            }
            SectionId::Layouts => self.layouts_controls(localizer),
            SectionId::Rules => self.rules_controls(localizer),
            SectionId::Shortcuts => self.shortcut_controls(localizer),
            SectionId::Spacing => self.appearance_controls(localizer),
            SectionId::Mouse => self.mouse_controls(localizer),
            SectionId::About => self.debug_controls(localizer),
            // The other sections declare no search controls of their own.
            _ => Vec::new(),
        }
    }

    /// Builds the neutral page for every section, in display order, shared by all providers.
    pub fn pages(&self, localizer: &Localizer) -> Vec<PreferencesPage> {
        let active = self.model.preferences.active_tab;
        SectionId::all()
            .iter()
            .copied()
            .filter(|section| section.offered(&self.model.preferences))
            .map(|section| {
                let row = section.descriptor();
                PreferencesPage {
                    section,
                    slug: row.slug,
                    title: section.title(localizer),
                    header_title: crate::preferences::sections::section_header_title(
                        section, localizer,
                    ),
                    description: localizer
                        .text(page_description_id(section, &self.model.preferences).as_str()),
                    selected: active == section,
                    controls: self.section_controls_with(section, localizer),
                }
            })
            .collect()
    }
}
