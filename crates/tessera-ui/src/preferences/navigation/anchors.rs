// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_i18n::Localizer;
use tessera_i18n::Message;

use super::{SearchEntry, SectionAnchors, SectionId};
use crate::preferences::PreferencesModel;
use crate::preferences::edit::ControlId;

/// Whether the control of an anchor is drawn on every session.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Presence {
    /// The page always draws the node the anchor names.
    Always,
    /// The page draws the node only where the session offers the control.
    WhenOffered,
    /// The node lives in the header of the window, not in the page of the section.
    InHeader,
}

/// How the page names the control of an anchor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Caption {
    /// The page shows the wording of the search entry.
    Shown,
    /// The page names the control by another name ([`SearchAnchor::control_label_id`]).
    NameOnly,
}

/// One searchable control a section declares.
///
/// Part of the immutable [`SECTIONS`] rows; the
/// localized [`SearchEntry`] is built from it for the active language.
#[derive(Clone, Copy, Debug)]
pub struct SearchAnchor {
    /// An additional grant required by this row.
    pub requires: Option<crate::extension::Feature>,
    /// Stable key of the entry, unique inside one index.
    pub key: &'static str,
    /// Id of the widget the focus moves to when the result is chosen.
    pub anchor: &'static str,
    /// Catalog id of the label the result shows.
    pub label_id: tessera_i18n::Message,
    /// Catalog ids of the words the control also answers to.
    pub synonym_ids: &'static [Message],
    /// Catalog id of the name the control carries on the page when it is not the search wording
    /// ([`Self::label_id`]) and no control id names it (`edit::ControlId::label_id`): the caption
    /// of its button, or the title of the list it is.
    pub control_label_id: Option<Message>,
    /// Catalog id of the label the result shows where the icon lives in a menu bar rather than
    /// a tray (`GeneralPaneModel::platform`); `None` for every other control.
    pub menu_bar_label_id: Option<Message>,
    /// The control whose row this entry is the search wording of, when the key is not the
    /// control's own id (`layouts.layout` for `tiling.layout`); the anchor is then that id.
    pub row: Option<ControlId>,
    /// Whether the node the anchor names is always drawn; tests read the rule here.
    pub presence: Presence,
    /// Whether the page draws the row in the state `model` is in; the search reaches only
    /// the rows the page draws.
    pub shown: fn(&PreferencesModel) -> bool,
}

impl SearchAnchor {
    /// A control whose search key is also the anchor the focus moves to.
    pub const fn control(
        key: &'static str,
        label_id: tessera_i18n::Message,
        synonym_ids: &'static [Message],
    ) -> Self {
        Self {
            key,
            requires: None,
            anchor: key,
            label_id,
            synonym_ids,
            control_label_id: None,
            menu_bar_label_id: None,
            row: None,
            presence: Presence::Always,
            shown: |_| true,
        }
    }

    /// Restrict this row to a granted feature.
    #[must_use]
    pub const fn requiring(self, feature: crate::extension::Feature) -> Self {
        Self {
            requires: Some(feature),
            ..self
        }
    }

    /// The same entry, its row drawn only while `shown` answers `true` for the model.
    pub const fn shown_when(self, shown: fn(&PreferencesModel) -> bool) -> Self {
        Self { shown, ..self }
    }

    /// The same entry, its node drawn only where the session offers the control.
    pub const fn when_offered(self) -> Self {
        Self {
            presence: Presence::WhenOffered,
            ..self
        }
    }

    /// The same entry, its node drawn in the header of the window.
    pub(super) const fn in_header(self) -> Self {
        Self {
            presence: Presence::InHeader,
            ..self
        }
    }

    /// How the page names the control.
    #[must_use]
    pub const fn caption(&self) -> Caption {
        if self.control_label_id.is_some() {
            Caption::NameOnly
        } else {
            Caption::Shown
        }
    }

    /// The same entry, the search wording of the row of `control`: the focus moves to that row.
    pub const fn of(self, control: ControlId) -> Self {
        Self {
            anchor: control.id(),
            row: Some(control),
            ..self
        }
    }

    /// The same entry, with the catalog id of the name its control carries on the page.
    pub(super) const fn named(self, control_label_id: Message) -> Self {
        Self {
            control_label_id: Some(control_label_id),
            ..self
        }
    }

    /// The same entry, worded as `menu_bar_label_id` where the icon lives in a menu bar.
    pub(super) const fn on_menu_bar(self, menu_bar_label_id: Message) -> Self {
        Self {
            menu_bar_label_id: Some(menu_bar_label_id),
            ..self
        }
    }

    /// The same entry, handing the reader to another control's anchor.
    pub(super) const fn focusing(self, anchor: &'static str) -> Self {
        Self { anchor, ..self }
    }

    /// The localized entry of this control.
    pub(super) fn entry(&self, section: SectionId, localizer: &Localizer) -> SearchEntry {
        let synonyms = localized(localizer, self.synonym_ids);
        let synonyms: Vec<&str> = synonyms.iter().map(String::as_str).collect();
        let mut entry = SearchEntry::new(
            self.key,
            section,
            localizer.text(self.label_id.as_str()),
            self.anchor,
            &synonyms,
        );
        entry.menu_bar = self.menu_bar_label_id.map(|label_id| {
            Box::new(SearchEntry::new(
                self.key,
                section,
                label_id.text(localizer),
                self.anchor,
                &synonyms,
            ))
        });
        entry
    }
}

/// Whether the page of `section` draws the row of the anchor `key` for `model`.
pub(super) fn shown(section: SectionId, key: &str, model: &PreferencesModel) -> bool {
    let SectionAnchors::Controls(anchors) = section.descriptor().anchors else {
        return true;
    };
    anchors
        .iter()
        .find(|anchor| anchor.key == key)
        .is_none_or(|anchor| model.features.shows(anchor.requires) && (anchor.shown)(model))
}

/// The localized texts of a list of catalog ids.
pub(super) fn localized(localizer: &Localizer, ids: &[Message]) -> Vec<String> {
    ids.iter().map(|id| id.text(localizer)).collect()
}

/// The label and tooltip of the icon switch where the session `terms` keep the status icon.
#[must_use]
pub const fn show_icon_ids_on(terms: crate::preferences::SessionTerms) -> (Message, Message) {
    match terms.status_icon {
        crate::preferences::StatusIconPlace::MenuBar => (
            tessera_i18n::ids::UI_LABEL_SHOW_MENUBAR_ICON,
            tessera_i18n::ids::UI_TOOLTIP_SHOW_MENUBAR_ICON,
        ),
        crate::preferences::StatusIconPlace::Tray => (
            tessera_i18n::ids::UI_LABEL_SHOW_TRAY_ICON,
            tessera_i18n::ids::UI_TOOLTIP_SHOW_TRAY_ICON,
        ),
    }
}

const DEBUG: tessera_i18n::Message = tessera_i18n::ids::UI_SEARCH_SYNONYM_DEBUG;
const ABOUT: tessera_i18n::Message = tessera_i18n::ids::UI_SEARCH_SYNONYM_ABOUT;
const ENVIRONMENT: tessera_i18n::Message = tessera_i18n::ids::UI_SEARCH_SYNONYM_ENVIRONMENT;

/// The About rows, then the other facts and controls in page order.
pub(super) const ABOUT_ANCHORS: &[SearchAnchor] = &[
    SearchAnchor::control(
        "about.copy",
        tessera_i18n::ids::UI_SEARCH_ENTRY_VERSION_ENVIRONMENT,
        &[ENVIRONMENT, ABOUT],
    )
    .named(tessera_i18n::ids::UI_BUTTON_ABOUT_COPY),
    SearchAnchor::control(
        "debug.copy",
        tessera_i18n::ids::UI_BUTTON_COPY_DEBUG_INFO,
        &[DEBUG],
    ),
    SearchAnchor::control(
        "debug.reset-layouts",
        tessera_i18n::ids::UI_SEARCH_ENTRY_RESTORE_LAYOUTS,
        &[DEBUG],
    )
    .named(tessera_i18n::ids::UI_BUTTON_RESET_LAYOUTS),
    SearchAnchor::control(
        "about.license",
        tessera_i18n::ids::UI_LABEL_ABOUT_LICENSE,
        &[ABOUT],
    ),
    SearchAnchor::control(
        "about.hidden",
        tessera_i18n::ids::UI_ABOUT_HIDDEN_TITLE,
        &[ABOUT],
    )
    .focusing("about.copy"),
    SearchAnchor::control(
        "about.version",
        tessera_i18n::ids::UI_LABEL_ABOUT_VERSION,
        &[ABOUT],
    ),
    SearchAnchor::control(
        "about.interface",
        tessera_i18n::ids::UI_LABEL_ABOUT_INTERFACE,
        &[ENVIRONMENT, ABOUT],
    ),
    SearchAnchor::control(
        "about.session",
        tessera_i18n::ids::UI_LABEL_ABOUT_SESSION,
        &[ENVIRONMENT, ABOUT],
    ),
    SearchAnchor::control(
        "about.window-manager",
        tessera_i18n::ids::UI_LABEL_ABOUT_WINDOW_MANAGER,
        &[ENVIRONMENT, ABOUT],
    ),
    SearchAnchor::control(
        "about.language",
        tessera_i18n::ids::UI_LABEL_ABOUT_LANGUAGE,
        &[ENVIRONMENT, ABOUT],
    ),
    SearchAnchor::control(
        "about.license-view",
        tessera_i18n::ids::UI_BUTTON_ABOUT_VIEW_LICENSE,
        &[ABOUT],
    ),
    SearchAnchor::control(
        crate::preferences::edit::ControlId::DebugShowInfo.id(),
        tessera_i18n::ids::UI_LABEL_SHOW_DEBUG_INFO,
        &[DEBUG],
    ),
    SearchAnchor::control(
        "debug.refresh",
        tessera_i18n::ids::UI_DEBUG_REFRESH,
        &[DEBUG],
    ),
    SearchAnchor::control(
        "debug.recovery-relaunch",
        tessera_i18n::ids::UI_TRAY_RELAUNCH,
        &[DEBUG],
    ),
    SearchAnchor::control(
        "debug.recovery-quit",
        tessera_i18n::ids::UI_TRAY_QUIT,
        &[DEBUG],
    ),
];
