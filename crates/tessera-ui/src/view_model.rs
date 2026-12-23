// SPDX-License-Identifier: GPL-3.0-or-later
//! Toolkit-neutral view model shared by every UI provider.
//!
//! [`UiModel`] is the state a provider renders: the preferences, the look, the
//! HUD overlay and the active section. [`PreferencesDraft`] holds a model and
//! records the applied changes. The
//! types here are plain data with pure logic; turning them into widgets,
//! dialogs or overlays is the job of each platform's provider crate.

mod descriptor;
pub(crate) mod draft;
mod hud_model;
mod ids;
pub(crate) mod pages;

pub use descriptor::{
    ControlGroup, ControlKind, ControlOption, LAYOUTS_WHERE_TITLE, SectionControlDescriptor,
    drawn_by_page, is_header_control, is_workspace_row, toggle_row, usable_area_label_id_on,
    usable_area_tooltip_id_on,
};
pub use draft::PreferencesDraft;
pub use hud_model::HudModel;
pub use ids::{
    NotificationChoice, NotificationSection, SMART_GAPS_CHOICES, THEME_CHOICES, UiStyleChoice,
    WINDOW_DECORATIONS_CHOICES, mcp_mode_message, notification_overlay_rows_shown,
    notification_section, notification_style_message_id_on, smart_gaps_message_id,
    theme_message_id, ui_style_choices_for, ui_style_for_name, window_decorations_message_id,
};
pub use pages::{
    AboutField, AboutState, DiagnosticsState, HiddenControlsGroup, IntegrationFeedback,
    IntegrationStrip, LICENSE_URL, LayoutGalleryEntry, LayoutTable, LayoutTableRow, LayoutsGallery,
    McpSectionState, ReservedChord, RulesRequest, RulesSnapshot, SettingsRequest,
    ShortcutsSnapshot, ShortcutsState, WarningKind, copyright_line, cycle_moved, cycle_toggled,
    integration_outcome, layout_position_changed_text, layout_table, layout_use_in_text,
    layout_used_in, layout_used_in_text, license_name, license_text, no_main_pane_note,
    split_sentence, third_party_licenses_file,
};
pub(crate) use pages::{DEBUG_INFO_COMMAND, RuleEditor};

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_settings::Settings;

use crate::SectionId;
use crate::preferences::{PreferencesModel, WorkspaceLayoutRow};

/// Neutral page for one preferences section: the localized text and controls every provider renders.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PreferencesPage {
    pub section: SectionId,
    pub slug: &'static str,
    pub title: String,
    pub header_title: String,
    pub description: String,
    pub selected: bool,
    pub controls: Vec<SectionControlDescriptor>,
}

/// Complete UI model consumed by every UI provider.
#[derive(Clone, Debug, PartialEq)]
pub struct UiModel {
    pub locale: &'static str,
    pub preferences: PreferencesModel,
    pub hud: HudModel,
}

impl UiModel {
    /// Creates a default `UiModel` for `locale` (`"en"` or `"pt-BR"`).
    pub fn for_locale(locale: &str) -> Self {
        let localizer = Localizer::with_locale(locale);
        let resolved_locale = localizer.locale();
        let config = Settings::default();
        let mut preferences = PreferencesModel::from_config(config, &localizer);
        preferences.general.language = Some(resolved_locale);
        if preferences.workspace_layout_rows.is_empty() {
            preferences.workspace_layout_rows.push(WorkspaceLayoutRow {
                workspace: 0,
                name: String::new(),
                layout: LayoutId::Tall,
            });
        }
        Self {
            locale: resolved_locale,
            preferences,
            hud: HudModel {
                visible: true,
                workspace_index: 0,
                workspace_name: None,
                active_layout: LayoutId::Tall,
                window_count: Some(2),
                debug_line: None,
                timeout: crate::hud::HUD_TIMEOUT,
            },
        }
    }

    /// Returns a [`Localizer`] for the model's current locale.
    pub fn localizer(&self) -> Localizer {
        Localizer::with_locale(self.locale)
    }
}

impl Default for UiModel {
    fn default() -> Self {
        Self::for_locale("en")
    }
}
