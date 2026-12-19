// SPDX-License-Identifier: GPL-3.0-or-later
//! What the window keeps of the pages: the search index it offers and the key grammar of the
//! Shortcuts recorder. The pages themselves (state, requests, effects) are the core's.

/// The search index of this window: the neutral one, offered by the model.
///
/// The provider adds no rule of its own. A control the session cannot back is in no index: the
/// "When moving" switches, which no macOS page draws, are unavailable in the model.
pub fn search_index(
    localizer: &tessera_i18n::Localizer,
    model: &tessera_ui::preferences::PreferencesModel,
) -> tessera_ui::preferences::navigation::SearchIndex {
    use tessera_ui::preferences::navigation::build_search_index;
    build_search_index(localizer).offered(model)
}

#[allow(unsafe_code)]
pub mod shortcuts;

#[cfg(target_os = "macos")]
pub(crate) use shortcuts::app_menu_chord;

#[cfg(test)]
mod tests {
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::PreferencesModel;
    use tessera_ui::preferences::navigation::{SectionId, build_search_index};

    use super::search_index;

    /// What the search of the window offers is what the model offers: every page the model
    /// shows is reachable by its name, and a row the page does not draw is not found by the
    /// search either.
    #[test]
    fn the_search_is_the_one_the_model_offers() {
        let localizer = Localizer::with_locale("en");
        let model = PreferencesModel::new(&localizer);
        let index = search_index(&localizer, &model);

        for section in SectionId::all().iter().copied() {
            if !section.offered(&model) {
                continue;
            }
            let title = section.title(&localizer);
            assert!(
                index
                    .search(&title)
                    .iter()
                    .any(|hit| hit.entry.section == section),
                "{title} is offered by the model, so the search leads to it"
            );
        }

        // The rows the page does not draw are built into the index and kept out of the
        // search: a query for one of them must not lead to it.
        let built = build_search_index(&localizer);
        for anchor in ["session.scope", "session.output"] {
            let Some(entry) = built.entries().iter().find(|entry| entry.anchor == anchor) else {
                continue;
            };
            assert!(
                index
                    .search(&entry.label)
                    .iter()
                    .all(|hit| hit.entry.anchor != anchor),
                "{anchor} is not on the page, so the search does not offer it"
            );
        }
    }
}
