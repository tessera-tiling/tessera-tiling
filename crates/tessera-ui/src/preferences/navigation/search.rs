// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_i18n::Localizer;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

use super::{SECTIONS, SectionId};
use crate::view_model::pages::areas::{BOARD_ANCHOR, board_monitors};

/// Search entries that exist only while the session moves windows between areas
/// (`destination_unavailable` is `None`).
const AREAS_ONLY: [&str; 5] = [
    "session.windows",
    "session.follow-space",
    "session.workspace-auto-back-and-forth",
    "layouts.workspace-layouts",
    "rules.area-order",
];

/// The Layouts rows the page no longer draws: the matrix of "Where to use" lists every monitor,
/// so there is no scope or output choice.
const NOT_ON_THE_PAGE: [&str; 2] = ["session.scope", "session.output"];

/// The entries about custom layouts: absent where the platform does not support them.
const CUSTOM_ONLY: [&str; 2] = ["layouts.custom", "layouts.custom-layouts-folder"];

/// The search entry that exists only while the page moves windows to monitors instead.
pub(super) const MONITORS_ONLY: &str = "session.windows-monitors";

/// One searchable control.
///
/// `label` is what the reader sees, `anchor` names the control so the window
/// can move the focus to it, and `keywords` holds the localized words the
/// search also answers to.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SearchEntry {
    /// Stable key of the entry, unique inside one index.
    pub key: String,
    /// Section the control belongs to.
    pub section: SectionId,
    /// Localized label of the control.
    pub label: String,
    /// Localized words the search answers to, beyond the label.
    pub keywords: Vec<String>,
    /// Id of the widget the focus moves to when the result is chosen.
    pub anchor: String,
    /// The entry as it reads where the icon lives in a menu bar; `SearchIndex::offered` swaps
    /// it in there.
    pub(super) menu_bar: Option<Box<SearchEntry>>,
}

impl SearchEntry {
    /// Builds an entry from its label and synonyms.
    ///
    /// The label is always searchable, so it joins the keyword list.
    pub fn new(
        key: &str,
        section: SectionId,
        label: impl Into<String>,
        anchor: &str,
        keywords: &[&str],
    ) -> Self {
        let label = label.into();

        let mut words = vec![label.clone()];
        words.extend(keywords.iter().map(|word| (*word).to_owned()));

        Self {
            key: key.to_owned(),
            section,
            label,
            keywords: words,
            anchor: anchor.to_owned(),
            menu_bar: None,
        }
    }
}

/// One search result: the entry and the section that holds it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SearchMatch {
    pub entry: SearchEntry,
}

/// The searchable controls of one preferences window.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct SearchIndex {
    entries: Vec<SearchEntry>,
    /// The localized name of each section, folded: a query that names a section ranks the
    /// rows of that section first, so the first hit opens the page the reader named.
    titles: Vec<(SectionId, String)>,
}

impl SearchIndex {
    /// Builds an index from a list of entries.
    pub fn new(entries: Vec<SearchEntry>) -> Self {
        Self {
            entries,
            titles: Vec::new(),
        }
    }

    /// The index without the controls the session cannot back (`GeneralPaneModel::
    /// control_offered`): a row that is not on the page is not found by the search either.
    /// Like the area capability, the entries about areas exist only
    /// while the session moves windows between areas, and the one about monitors only while
    /// the page moves windows to monitors instead (`monitor_alternative`).
    #[must_use]
    pub fn offered(mut self, model: &crate::preferences::PreferencesModel) -> Self {
        let general = &model.general;
        let areas = crate::preferences::destination_unavailable(model).is_none();
        let monitor_cards = board_monitors(model);
        let to_monitors = monitor_cards.is_some_and(|(_, view_only)| !view_only);
        let board_shown = !model.workspace_layout_rows.is_empty() || monitor_cards.is_some();
        let on_menu_bar = general.terms.status_icon == crate::preferences::StatusIconPlace::MenuBar;
        for entry in &mut self.entries {
            if let Some(variant) = entry.menu_bar.take()
                && on_menu_bar
            {
                *entry = *variant;
            }
        }
        let sides = crate::preferences::edit::sides_start_on(model);
        let custom = model.custom_layouts != crate::extension::FeatureGate::Unsupported;
        self.entries.retain(|entry| {
            let id = entry.anchor.as_str();
            entry.section.offered(model)
                && general.control_offered(id)
                && (areas || !AREAS_ONLY.contains(&entry.key.as_str()))
                && (to_monitors || entry.key != MONITORS_ONLY)
                && (board_shown || id != BOARD_ANCHOR)
                && !NOT_ON_THE_PAGE.contains(&id)
                && (custom || !CUSTOM_ONLY.contains(&id))
                // `areas::on_move` draws `WorkspaceAutoBackAndForth` only inside the "When moving"
                // group, which is omitted when `FollowThrown` is not offered.
                && (general.control_offered(crate::preferences::edit::ControlId::FollowThrown.id())
                    || id != crate::preferences::edit::ControlId::WorkspaceAutoBackAndForth.id())
                && (model.per_monitor_switch_offered()
                    || id != crate::preferences::edit::ControlId::Arrangement.id())
                // A host with one look has no row to choose it with (`ui_style_offered`).
                && (general.ui_style_offered()
                    || id != crate::preferences::edit::ControlId::UiStyle.id())
                // The decorations choice is drawn only where they can be hidden.
                && (general.title_bars_offered()
                    || id != crate::preferences::edit::ControlId::Look.id())
                // The rows the pages leave out for the state they are in: the notice options
                // off the overlay channel, the sides or the one distance, and the rows a
                // section's anchors declare. The same rules the pages ask.
                && crate::preferences::edit::overlay_row_shown(id, model)
                && crate::preferences::edit::sides_row_shown(id, sides)
                && super::anchors::shown(entry.section, &entry.key, model)
        });
        self
    }

    /// Every entry, in index order.
    pub fn entries(&self) -> &[SearchEntry] {
        &self.entries
    }

    /// The entries of one section.
    pub fn entries_for(&self, section: SectionId) -> Vec<&SearchEntry> {
        self.entries
            .iter()
            .filter(|entry| entry.section == section)
            .collect()
    }

    /// Answers a query: every query word must
    /// appear inside the entry's label, section name or synonyms, with accents and
    /// plurals folded away (`fold`); the hits keep the index order and stop at
    /// [`SEARCH_RESULT_LIMIT`].
    pub fn search(&self, query: &str) -> Vec<SearchMatch> {
        self.search_with_total(query).0
    }

    /// Answers a query with both the top [`SEARCH_RESULT_LIMIT`] matches and the total
    /// number of matching entries before truncation.
    pub fn search_with_total(&self, query: &str) -> (Vec<SearchMatch>, usize) {
        let query = fold(query);
        let words: Vec<&str> = query.split_whitespace().collect();

        if words.is_empty() {
            return (Vec::new(), 0);
        }

        let mut all_matches: Vec<&SearchEntry> = self
            .entries
            .iter()
            .filter(|entry| {
                let text = fold(&entry.keywords.join(" "));
                words.iter().all(|word| text.contains(word))
            })
            .collect();
        let names_section = |section: SectionId| {
            self.titles.iter().any(|(titled, title)| {
                *titled == section && words.iter().all(|word| title.contains(word))
            })
        };
        // Stable: the index order holds inside each group.
        all_matches.sort_by_key(|entry| !names_section(entry.section));
        let total = all_matches.len();
        let hits = all_matches
            .into_iter()
            .take(SEARCH_RESULT_LIMIT)
            .map(|entry| SearchMatch {
                entry: entry.clone(),
            })
            .collect();
        (hits, total)
    }
}

/// The most results one query shows.
pub const SEARCH_RESULT_LIMIT: usize = 8;

/// [`normalize`], then plural folding: a final "ns" becomes
/// "m" ("margens" → "margem") and a final "s" after three Latin letters goes
/// ("layouts" → "layout"), so a singular query finds a plural label and back.
fn fold(text: &str) -> String {
    normalize(text)
        .split_whitespace()
        .map(|word| {
            if let Some(stem) = word.strip_suffix("ns") {
                return format!("{stem}m");
            }
            match word.strip_suffix('s') {
                Some(stem)
                    if stem
                        .bytes()
                        .rev()
                        .take(3)
                        .filter(u8::is_ascii_lowercase)
                        .count()
                        == 3 =>
                {
                    stem.to_owned()
                }
                _ => word.to_owned(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Lowercases, drops the accents of Latin letters and strips the punctuation
/// that separates words, so "configuração" and "configuracao" meet in the
/// same form. Marks that belong to other scripts (the Japanese voiced sound
/// marks, the Cyrillic breve) change the word and stay.
pub(in crate::preferences) fn normalize(text: &str) -> String {
    /// What the last decomposed character was, which decides its marks.
    enum Base {
        Latin,
        Other,
        Dropped,
    }

    let mut base = Base::Dropped;
    let mut folded = String::with_capacity(text.len());

    for c in text.nfd() {
        if is_combining_mark(c) {
            let accent = ('\u{300}'..='\u{36f}').contains(&c);
            if matches!(base, Base::Other) || (matches!(base, Base::Latin) && !accent) {
                folded.push(c);
            }
        } else if c.is_alphanumeric() || c.is_whitespace() {
            base = if is_latin(c) {
                Base::Latin
            } else {
                Base::Other
            };
            folded.extend(c.to_lowercase());
        } else {
            base = Base::Dropped;
        }
    }

    folded.nfc().collect()
}

/// Whether the letter belongs to the Latin script blocks that carry accents.
fn is_latin(c: char) -> bool {
    matches!(c, 'A'..='Z' | 'a'..='z' | '\u{c0}'..='\u{24f}' | '\u{1e00}'..='\u{1eff}')
}

/// The order the search lists the controls of the sections in: the `INDEX`
/// (the search index), which is not the order of the sidebar, so a query ranks the same rows first
/// wherever a page sits in the navigation.
const SEARCH_ORDER: [SectionId; SECTIONS.len()] = [
    SectionId::Session,
    SectionId::Layouts,
    SectionId::Rules,
    SectionId::Spacing,
    SectionId::Shortcuts,
    SectionId::Mouse,
    SectionId::Application,
    SectionId::About,
];

/// The sections in [`SEARCH_ORDER`], then the others in display order.
fn search_order() -> impl Iterator<Item = SectionId> {
    SEARCH_ORDER.iter().copied().chain(
        SectionId::all()
            .iter()
            .copied()
            .filter(|section| !SEARCH_ORDER.contains(section)),
    )
}

/// Builds the search index of every control of every section.
///
/// The index holds the localized labels and the localized synonyms of the
/// active language, so a reader searching for "espaçamento" in Portuguese
/// finds the spacing controls and the same reader searching for "spacing" in
/// English finds them too. The controls are the anchors each row of
/// [`SECTIONS`] and the contributed sections declare, in search order.
pub fn build_search_index(localizer: &Localizer) -> SearchIndex {
    let mut entries: Vec<SearchEntry> = search_order()
        .flat_map(|section| section.descriptor().search_entries(localizer))
        .collect();

    // The name of the section itself is searchable, so a reader who types the
    // name of a section reaches the controls it holds.
    for entry in &mut entries {
        let section_name = entry.section.title(localizer);

        if !entry.keywords.contains(&section_name) {
            entry.keywords.push(section_name);
        }
    }

    SearchIndex {
        entries,
        titles: search_order()
            .map(|section| (section, fold(&section.title(localizer))))
            .collect(),
    }
}
