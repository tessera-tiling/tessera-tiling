// SPDX-License-Identifier: GPL-3.0-or-later
//! Section table and local search of the preferences window.
//!
//! The window presents the preference sections in a list that stays
//! visible, so the reader always knows where they are. A local search narrows
//! the list down to the controls that match the words they type, in the
//! language currently in use.
//!
//! This is the plain-data half: the section table, the search index, and the
//! matching rules. Reading them needs no display, so the behaviour of the
//! search is testable without one. The shell that renders the list, the search
//! field, and the results belongs to the UI provider, which
//! also maps each section to the builder of its page.
//!
//! Every section is declared once, in [`SECTIONS`]: its slug, its catalog ids,
//! its place in the navigation, and its search anchors. The model tab and the
//! navigation section are the same [`SectionId`].
//!
//! The search never replaces the navigation: an empty query shows all
//! sections again, and a result only moves the reader to a section and to the
//! control it names.

mod anchors;
mod page_memory;
mod panel;
mod presentation;
mod query;
mod search;
mod section_registry;
mod tables;

use tessera_i18n::Localizer;
use tessera_i18n::Message;

use self::anchors::{ABOUT_ANCHORS, localized};
use self::tables::{
    APPLICATION_ANCHORS, LAYOUTS_ANCHORS, MOUSE_ANCHORS, RULES_ANCHORS, SESSION_ANCHORS, SHORTCUTS,
    SPACING_ANCHORS,
};
use super::{ShortcutAction, ShortcutActionExt};

pub use self::anchors::{Caption, Presence, SearchAnchor, show_icon_ids_on};
pub use self::page_memory::{PageMemory, last_preference_page};
pub use self::panel::SectionPanel;
pub use self::presentation::{SearchHitRow, SearchPopupUpdate, SearchPresentation};
pub use self::query::{
    NavigationSearch, result_index_to_open, result_to_open, search_accelerator, search_clear_node,
    search_listens, search_node, search_shortcut, starts_search,
};
pub(in crate::preferences) use self::search::normalize;
pub use self::search::{
    SEARCH_RESULT_LIMIT, SearchEntry, SearchIndex, SearchMatch, build_search_index,
};

pub use self::section_registry::{
    ContributedSection, SectionRegistryError, register_sections, registered_sections,
};

/// The preference sections, in the order the navigation lists them.
///
/// The same enum names the model's tabs ([`super::PreferenceTab`] is an alias
/// of it). Everything a section declares lives in its row of [`SECTIONS`];
/// the methods below only read that row, except [`Self::offered`], which also
/// asks the session's [`super::PreferencesModel`].
///
/// The key of the [`SECTIONS`] table, as `LayoutId` is the key of `LAYOUT_META`.
#[derive(
    Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, serde::Serialize, serde::Deserialize,
)]
pub enum SectionId {
    Application,
    Session,
    Layouts,
    Rules,
    Spacing,
    Shortcuts,
    Mouse,
    About,
    /// A section an extension declares; [`register_sections`] lists it.
    Contributed(ContributedSection),
}

impl SectionId {
    /// Whether the page of this section is offered: its row's [`SectionDescriptor::offered`].
    #[must_use]
    pub fn offered(self, model: &super::PreferencesModel) -> bool {
        model.features.shows(self.descriptor().requires) && (self.descriptor().offered)(model)
    }

    /// The section whose slug is `slug` among [`Self::all`].
    #[must_use]
    pub fn by_slug(slug: &str) -> Option<Self> {
        Self::all()
            .iter()
            .copied()
            .find(|section| section.id() == slug)
    }

    /// The position of a core section's row in [`SECTIONS`].
    const fn core_index(self) -> usize {
        match self {
            Self::Application => 0,
            Self::Session => 1,
            Self::Layouts => 2,
            Self::Rules => 3,
            Self::Spacing => 4,
            Self::Shortcuts => 5,
            Self::Mouse => 6,
            Self::About => 7,
            Self::Contributed(_) => usize::MAX,
        }
    }

    /// Stable slug, shared by the page stack and the search keys.
    pub const fn id(self) -> &'static str {
        self.descriptor().slug
    }

    /// Catalog id of the section name.
    pub const fn message_id(self) -> tessera_i18n::Message {
        self.descriptor().title_id
    }

    /// Catalog id of the heading of the page: its own, or the section name.
    pub const fn heading_id(self) -> tessera_i18n::Message {
        match self.descriptor().heading_id {
            Some(id) => id,
            None => self.message_id(),
        }
    }

    /// Localized section name: the title of its stack page, its entry in the
    /// navigation, and its name in the search.
    pub fn title(self, localizer: &Localizer) -> String {
        localizer.text(self.message_id().as_str())
    }

    /// Symbolic theme icon name, including application-shipped pictograms.
    pub const fn icon_name(self) -> &'static str {
        self.descriptor().icon_name
    }

    /// Unicode glyph for the section, or `None` to draw the registered SVG.
    pub const fn glyph(self) -> Option<&'static str> {
        self.descriptor().glyph
    }

    /// Navigation group this section belongs to.
    pub const fn group(self) -> NavGroup {
        self.descriptor().group
    }

    /// Whether the reader goes to the section to read it (Help) rather than to return to it.
    pub const fn is_help(self) -> bool {
        matches!(self, Self::About)
    }

    /// The section whose slug ([`Self::id`]) is `id`.
    pub fn from_id(id: &str) -> Option<Self> {
        Self::all()
            .iter()
            .copied()
            .find(|section| section.id() == id)
    }
}

/// The prefix of the actions that open the preferences window on one page.
const PAGE_ACTION_PREFIX: &str = "preferences-page-";

/// The name of the application action that opens the window on `section`.
pub fn preferences_page_action(section: SectionId) -> String {
    format!("{PAGE_ACTION_PREFIX}{}", section.id())
}

/// The section a [`preferences_page_action`] name opens, `None` for any
/// other name.
pub fn section_of_page_action(name: &str) -> Option<SectionId> {
    SectionId::from_id(name.strip_prefix(PAGE_ACTION_PREFIX)?)
}

/// Everything one preference section declares, in one row.
///
/// Adding a section takes a [`SectionId`] variant, a row here, the builder of
/// its tab in each UI provider, and its catalog ids; a section that brings its
/// own pane model also adds a field to [`super::PreferencesModel`].
///
/// Padrão flyweight (registro): cada linha é imutável e existe uma vez só. O modelo, a
/// navegação, a busca e a janela leem essa mesma linha, como faz `LAYOUT_META`.
#[derive(Clone, Copy, Debug)]
pub struct SectionDescriptor {
    /// The section this row declares.
    pub id: SectionId,
    /// Stable slug: the name of the page stack entry and the search key prefix.
    pub slug: &'static str,
    /// Catalog id of the section name: the stack page title, the navigation
    /// entry, the search and the debug report headings.
    pub title_id: tessera_i18n::Message,
    /// Catalog id of the heading of the page, for a page whose heading says more than the
    /// section name; `None` heads the page with the name.
    pub heading_id: Option<tessera_i18n::Message>,
    /// Catalog id of the supporting description under the heading.
    pub header_description_id: tessera_i18n::Message,
    /// Symbolic theme icon name, including application-shipped pictograms.
    pub icon_name: &'static str,
    /// Unicode glyph for the section, or `None` to draw the registered SVG.
    pub glyph: Option<&'static str>,
    /// Navigation group the section belongs to.
    pub group: NavGroup,
    /// The controls the local search reaches in this section.
    pub anchors: SectionAnchors,
    /// The grant needed before building this page.
    pub requires: Option<crate::extension::Feature>,
    /// Whether the page is offered to the session `model` describes. A feature the platform
    /// does not support is absent, never explained.
    pub offered: fn(&super::PreferencesModel) -> bool,
}

impl SectionDescriptor {
    /// The catalog ids of the section name and of its description.
    pub const fn catalog_ids(&self) -> [&'static str; 2] {
        [self.title_id.as_str(), self.header_description_id.as_str()]
    }

    /// The searchable controls of this section, in index order.
    ///
    /// [`build_search_index`] adds the section name to their keywords once
    /// every section has contributed its entries.
    pub fn search_entries(&self, localizer: &Localizer) -> Vec<SearchEntry> {
        match self.anchors {
            SectionAnchors::Controls(controls) => controls
                .iter()
                .map(|control| control.entry(self.id, localizer))
                .collect(),
            SectionAnchors::Shortcuts { synonym_ids } => {
                let synonyms = localized(localizer, synonym_ids);
                let synonyms: Vec<&str> = synonyms.iter().map(String::as_str).collect();

                // One entry stands for every command of the page, whatever its label.
                let command_key = format!("{}.command", self.slug);
                let command = SearchEntry::new(
                    &command_key,
                    self.id,
                    localizer.text(self.title_id.as_str()),
                    &command_key,
                    &synonyms,
                );

                // And one for the four base combinations, titled as their group.
                let bases_key = format!("{}.modifier-group", self.slug);
                let bases = SearchEntry::new(
                    &bases_key,
                    self.id,
                    localizer.text("ui-shortcuts-bases-title"),
                    &bases_key,
                    &synonyms,
                );

                ShortcutAction::ALL
                    .iter()
                    .map(|action| {
                        let key = format!("{}.{}", self.slug, action.action_id());

                        SearchEntry::new(
                            &key,
                            self.id,
                            localizer.text(action.message_id().as_str()),
                            &key,
                            &synonyms,
                        )
                    })
                    .chain([bases, command])
                    .collect()
            }
        }
    }
}

/// The control whose row the search entry `key` stands for, or `None` for an entry that is
/// no row of a control (the shortcut commands, the pages' own parts).
#[must_use]
pub fn control_of_key(key: &str) -> Option<crate::preferences::edit::ControlId> {
    use crate::preferences::edit::ControlId;

    ControlId::parse(key).or_else(|| anchor_of_key(key).and_then(|entry| entry.row))
}

/// The anchor table row of the search entry `key`.
#[must_use]
pub fn anchor_of_key(key: &str) -> Option<&'static SearchAnchor> {
    SectionId::all()
        .iter()
        .find_map(|section| match section.descriptor().anchors {
            SectionAnchors::Controls(controls) => controls.iter().find(|entry| entry.key == key),
            SectionAnchors::Shortcuts { .. } => None,
        })
}

/// Where the search anchors of a section come from.
///
/// A escolha é fechada: ou a seção lista os controles em uma tabela própria,
/// ou os atalhos já vêm declarados em `ShortcutAction::ALL` e não se repetem
/// aqui.
#[derive(Clone, Copy, Debug)]
pub enum SectionAnchors {
    /// Controls listed one by one.
    Controls(&'static [SearchAnchor]),
    /// One control per configurable shortcut, keyed by its action id.
    Shortcuts {
        /// Catalog ids of the words every shortcut also answers to.
        synonym_ids: &'static [Message],
    },
}

/// Symbolic theme icon of the application section; also the application's fallback icon.
pub const APPLICATION_ICON: &str = "app.tesseratiling.Tessera-application-symbolic";

/// Every preference section, in display order: the single declaration.
///
/// A section reads its row by position ([`SectionId::descriptor`]), so the
/// rows follow the declaration order of [`SectionId`]; a check at compile
/// time below enforces it.
pub const SECTIONS: &[SectionDescriptor] = &[
    SectionDescriptor {
        id: SectionId::Application,
        slug: "application",
        title_id: tessera_i18n::ids::UI_TAB_APPLICATION,
        heading_id: None,
        header_description_id: tessera_i18n::ids::UI_HEADER_DESC_APPLICATION,
        icon_name: APPLICATION_ICON,
        glyph: Some("◫"),
        group: NavGroup::General,
        anchors: SectionAnchors::Controls(APPLICATION_ANCHORS),
        requires: None,
        offered: always_offered,
    },
    SectionDescriptor {
        id: SectionId::Session,
        slug: "session",
        title_id: tessera_i18n::ids::UI_TAB_SESSION,
        heading_id: None,
        header_description_id: tessera_i18n::ids::UI_HEADER_DESC_SESSION,
        icon_name: "app.tesseratiling.Tessera-areas-symbolic",
        glyph: Some("▣"),
        group: NavGroup::Organization,
        anchors: SectionAnchors::Controls(SESSION_ANCHORS),
        requires: None,
        offered: always_offered,
    },
    SectionDescriptor {
        id: SectionId::Layouts,
        slug: "layouts",
        title_id: tessera_i18n::ids::UI_TAB_LAYOUTS,
        heading_id: None,
        header_description_id: tessera_i18n::ids::UI_HEADER_DESC_LAYOUTS,
        icon_name: "app.tesseratiling.Tessera-layouts-symbolic",
        glyph: Some("▦"),
        group: NavGroup::Organization,
        anchors: SectionAnchors::Controls(LAYOUTS_ANCHORS),
        requires: None,
        offered: always_offered,
    },
    SectionDescriptor {
        id: SectionId::Rules,
        slug: "rules",
        title_id: tessera_i18n::ids::UI_TAB_RULES,
        heading_id: None,
        header_description_id: tessera_i18n::ids::UI_HEADER_DESC_RULES,
        icon_name: "app.tesseratiling.Tessera-rules-symbolic",
        glyph: Some("≡"),
        group: NavGroup::Organization,
        anchors: SectionAnchors::Controls(RULES_ANCHORS),
        requires: None,
        offered: always_offered,
    },
    SectionDescriptor {
        id: SectionId::Spacing,
        slug: "spacing",
        title_id: tessera_i18n::ids::UI_TAB_SPACING,
        heading_id: None,
        header_description_id: tessera_i18n::ids::UI_HEADER_DESC_SPACING,
        icon_name: "app.tesseratiling.Tessera-spacing-symbolic",
        glyph: Some("↔"),
        group: NavGroup::Organization,
        anchors: SectionAnchors::Controls(SPACING_ANCHORS),
        requires: None,
        offered: always_offered,
    },
    SectionDescriptor {
        id: SectionId::Shortcuts,
        slug: "shortcuts",
        title_id: tessera_i18n::ids::UI_TAB_SHORTCUTS,
        heading_id: None,
        header_description_id: tessera_i18n::ids::UI_HEADER_DESC_SHORTCUTS,
        icon_name: "app.tesseratiling.Tessera-shortcuts-symbolic",
        glyph: Some("⌘"),
        group: NavGroup::Input,
        anchors: SectionAnchors::Shortcuts {
            synonym_ids: &[SHORTCUTS],
        },
        requires: None,
        offered: always_offered,
    },
    SectionDescriptor {
        id: SectionId::Mouse,
        slug: "mouse",
        title_id: tessera_i18n::ids::UI_TAB_MOUSE,
        heading_id: None,
        header_description_id: tessera_i18n::ids::UI_HEADER_DESC_MOUSE,
        icon_name: "app.tesseratiling.Tessera-mouse-symbolic",
        glyph: Some("↗"),
        group: NavGroup::Input,
        anchors: SectionAnchors::Controls(MOUSE_ANCHORS),
        requires: None,
        offered: always_offered,
    },
    SectionDescriptor {
        id: SectionId::About,
        slug: "about",
        title_id: tessera_i18n::ids::UI_TAB_ABOUT_DIAGNOSTICS,
        heading_id: None,
        header_description_id: tessera_i18n::ids::UI_HEADER_DESC_ABOUT,
        icon_name: "app.tesseratiling.Tessera-about-symbolic",
        glyph: Some("ⓘ"),
        group: NavGroup::Footer,
        anchors: SectionAnchors::Controls(ABOUT_ANCHORS),
        requires: None,
        offered: always_offered,
    },
];

// Each section reads its row by position, so a row out of order is a build
// error rather than a section showing another section's data.
const _: () = {
    let mut index = 0;

    while index < SECTIONS.len() {
        assert!(
            SECTIONS[index].id.core_index() == index,
            "SECTIONS must follow the declaration order of SectionId"
        );
        index += 1;
    }
};

/// The group a preference section belongs to in the sidebar navigation.
///
/// The groups are General, Organization, Input, the groups extensions name, and the untitled
/// Footer (About), last.
/// [`SECTIONS`] lists each group's sections contiguously, so the grouped
/// sidebar and the flat table share one order.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum NavGroup {
    General,
    Organization,
    Input,
    /// A group an extension declares, titled by this catalog id; it sits before the Footer.
    Contributed(tessera_i18n::Message),
    Footer,
}

impl NavGroup {
    /// The core groups, in display order.
    pub const ALL: [Self; 4] = [Self::General, Self::Organization, Self::Input, Self::Footer];

    /// Catalog id of the group title; empty for the untitled last group.
    pub fn message_id(self) -> Option<tessera_i18n::Message> {
        match self {
            Self::Footer => None,
            Self::Organization => Some(tessera_i18n::ids::UI_NAV_LABEL_ORGANIZATION),
            Self::Input => Some(tessera_i18n::ids::UI_NAV_LABEL_INPUT),
            Self::General => Some(tessera_i18n::ids::UI_NAV_LABEL_GENERAL),
            Self::Contributed(title) => Some(title),
        }
    }

    /// Localized group title.
    pub fn title(self, localizer: &Localizer) -> String {
        self.message_id()
            .map_or_else(String::new, |id| localizer.text(id.as_str()))
    }
}

/// One row of the sidebar navigation, in the order every provider shows it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NavRow {
    /// The title of a group, over its first row.
    Caption(NavGroup),
    /// The entry of a section.
    Item(SectionId),
    /// A decorative line that sets the untitled last group apart; it never takes focus.
    Separator,
}

/// The rows of the navigation for the offered `sections`, given in display order.
///
/// A titled group with an offered section gets its caption before its first item; a group
/// without one gets none. The untitled group gets one [`NavRow::Separator`] before its first
/// item when any row precedes it.
#[must_use]
pub fn navigation_rows(sections: &[SectionId]) -> Vec<NavRow> {
    let mut rows = Vec::with_capacity(sections.len() + NavGroup::ALL.len());
    let mut open = None;
    for &section in sections {
        let group = section.group();
        if open != Some(group) {
            open = Some(group);
            match group.message_id() {
                Some(_) => rows.push(NavRow::Caption(group)),
                None if !rows.is_empty() => rows.push(NavRow::Separator),
                None => {}
            }
        }
        rows.push(NavRow::Item(section));
    }
    rows
}

/// Localized text of a search result, naming the section it belongs to.
///
/// The section name is an argument, so the id is not part of the plain
/// catalog list; this helper is the only place that fills it in.
pub fn navigation_result_label(localizer: &Localizer, section: SectionId) -> String {
    let mut args = tessera_i18n::FluentArgs::new();
    args.set("section", section.title(localizer));

    localizer.text_with("ui-nav-result-in-section", &args)
}

/// How many results the search kept, as the catalog words it.
///
/// The count is an argument, so the id is not part of the plain catalog list; this helper is
/// the only place that fills it in.
pub fn navigation_result_count(localizer: &Localizer, count: usize) -> String {
    let mut args = tessera_i18n::FluentArgs::new();
    args.set("count", count as u128);

    localizer.text_with("ui-nav-search-result-count", &args)
}

fn always_offered(_: &super::PreferencesModel) -> bool {
    true
}

/// The page a new Preferences window opens on: Areas and windows, whatever row it is in the
/// sidebar.
pub const OPENING_PAGE: SectionId = SectionId::Session;

/// Keep the selected page whenever possible, otherwise stay in its group.
pub(super) fn resolve(wanted: SectionId, model: &super::PreferencesModel) -> SectionId {
    if wanted.offered(model) {
        return wanted;
    }
    SectionId::all()
        .iter()
        .copied()
        .find(|section| section.group() == wanted.group() && section.offered(model))
        .unwrap_or(OPENING_PAGE)
}
