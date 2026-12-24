// SPDX-License-Identifier: GPL-3.0-or-later
//! Where each adjustment lands (file, session or unavailable), its summary and the section headers.

use tessera_i18n::Localizer;

use crate::preferences::PreferencesModel;
use crate::preferences::navigation::SectionId;

/// Where an adjustment ends up.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AdjustmentDestination {
    /// Written to the configuration file and kept across restarts.
    SavedInConfiguration,
    /// Applied to the running session and forgotten on the next start.
    SessionOnly,
    /// Not available yet; the control stays as it is.
    Unavailable,
}

impl AdjustmentDestination {
    /// Catalog id of the badge shown next to the control.
    pub fn message_id(self) -> tessera_i18n::Message {
        match self {
            Self::SavedInConfiguration => tessera_i18n::ids::UI_DESTINATION_SAVED,
            Self::SessionOnly => tessera_i18n::ids::UI_DESTINATION_SESSION,
            Self::Unavailable => tessera_i18n::ids::UI_DESTINATION_UNAVAILABLE,
        }
    }

    /// Catalog id of the explanation shown when the badge is focused.
    pub fn hint_id(self) -> tessera_i18n::Message {
        match self {
            Self::SavedInConfiguration => tessera_i18n::ids::UI_DESTINATION_SAVED_HINT,
            Self::SessionOnly => tessera_i18n::ids::UI_DESTINATION_SESSION_HINT,
            Self::Unavailable => tessera_i18n::ids::UI_DESTINATION_UNAVAILABLE_HINT,
        }
    }

    /// Localized badge text.
    pub fn badge(self, localizer: &Localizer) -> String {
        localizer.text(self.message_id().as_str())
    }

    /// Localized explanation text.
    pub fn hint(self, localizer: &Localizer) -> String {
        localizer.text(self.hint_id().as_str())
    }
}

/// The title of a group whose rows all share `destination`, so the group says
/// where its values end up and no row has to repeat it.
pub fn destination_group_title(
    title: &str,
    destination: AdjustmentDestination,
    localizer: &Localizer,
) -> String {
    localizer.text_with(
        "ui-section-destination-group",
        &tessera_i18n::fluent_args![
            "title" => title,
            "destination" => destination.badge(localizer),
        ],
    )
}

/// Where the main pane count and size end up: saved per area while the area memory is on,
/// for the session otherwise. The one rule the Layouts group and the Areas card both show.
pub fn main_pane_destination(model: &PreferencesModel) -> AdjustmentDestination {
    if model.per_workspace_layouts {
        AdjustmentDestination::SavedInConfiguration
    } else {
        AdjustmentDestination::SessionOnly
    }
}

/// The title of the main pane settings, with where their values end up.
pub fn main_pane_group_title(model: &PreferencesModel, localizer: &Localizer) -> String {
    destination_group_title(
        &localizer.text("ui-section-main-pane"),
        main_pane_destination(model),
        localizer,
    )
}

/// The title of the monitor settings, which last for the session.
pub fn monitors_group_title(localizer: &Localizer) -> String {
    destination_group_title(
        &localizer.text("ui-section-general-monitors"),
        AdjustmentDestination::SessionOnly,
        localizer,
    )
}

/// A control with its destination and its explanation.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SectionSummary {
    /// Stable key of the control.
    pub key: String,
    /// Localized label of the control.
    pub label: String,
    /// Where the adjustment ends up.
    pub destination: AdjustmentDestination,
    /// Localized explanation of what this adjustment does and where it ends up.
    pub explanation: String,
}

impl SectionSummary {
    /// Builds a summary for one control.
    ///
    /// `explanation` spells out what the adjustment does, so the reader does
    /// not have to guess it from the label alone.
    pub fn new(
        key: &str,
        label: impl Into<String>,
        destination: AdjustmentDestination,
        explanation: impl Into<String>,
    ) -> Self {
        Self {
            key: key.to_owned(),
            label: label.into(),
            destination,
            explanation: explanation.into(),
        }
    }

    /// Localized badge text for this control.
    pub fn badge(&self, localizer: &Localizer) -> String {
        self.destination.badge(localizer)
    }

    /// Localized explanation text for this control.
    pub fn hint(&self, _localizer: &Localizer) -> String {
        self.explanation.clone()
    }
}

/// The state of the diagnostic snapshot.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SnapshotState {
    /// The session has not provided a snapshot.
    Missing,
    /// The session provided a snapshot.
    Collected,
    /// The snapshot could not be collected.
    Failed,
}

impl SnapshotState {
    /// Catalog id of the sentence that describes the state.
    pub fn message(self) -> tessera_i18n::Message {
        match self {
            Self::Missing => tessera_i18n::ids::UI_DEBUG_SNAPSHOT_MISSING,
            Self::Collected => tessera_i18n::ids::UI_DEBUG_SNAPSHOT_COLLECTED,
            Self::Failed => tessera_i18n::ids::UI_DEBUG_SNAPSHOT_FAILED,
        }
    }
}

/// The heading of a page, for every toolkit that draws it outside the page tree: the name of
/// its tab, or the longer heading the section declares (never a slogan).
pub fn section_header_title(section: SectionId, localizer: &Localizer) -> String {
    section.heading_id().text(localizer)
}

/// Catalog id of the supporting explanatory phrase.
pub fn section_header_description_id(section: SectionId) -> tessera_i18n::Message {
    section.descriptor().header_description_id
}

/// Catalog id of the phrase the page of `section` shows now: the one place that picks it, for
/// the shell tree and the neutral page. Appearance without title bars does not promise them,
/// and the session page names the monitors while it moves windows between them.
pub fn page_description_id(section: SectionId, model: &PreferencesModel) -> tessera_i18n::Message {
    match section {
        SectionId::Spacing if !model.general.title_bars_offered() => {
            tessera_i18n::ids::UI_HEADER_DESC_SPACING_NO_TITLE_BARS
        }
        SectionId::Session => crate::preferences::session_description_id(model),
        _ => section_header_description_id(section),
    }
}

/// Localized supporting explanatory phrase.
pub fn section_header_description(section: SectionId, localizer: &Localizer) -> String {
    localizer.text(section_header_description_id(section).as_str())
}
