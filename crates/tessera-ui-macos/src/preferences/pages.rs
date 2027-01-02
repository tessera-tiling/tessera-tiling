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

/// Translate AppKit key codes; capture policy lives in `tessera_ui`.
pub mod shortcuts {
    use tessera_ui::preferences::chord::ChordKey;

    /// Physical keys (ANSI positions) that have the same name in every layout.
    pub const KEYS: &[(u16, &str)] = &[
        (29, "0"),
        (18, "1"),
        (19, "2"),
        (20, "3"),
        (21, "4"),
        (23, "5"),
        (22, "6"),
        (26, "7"),
        (28, "8"),
        (25, "9"),
        (43, "comma"),
        (47, "period"),
        (27, "minus"),
        (24, "equal"),
        (33, "bracketleft"),
        (30, "bracketright"),
        (41, "semicolon"),
        (39, "apostrophe"),
        (44, "slash"),
        (42, "backslash"),
        (50, "grave"),
        (36, "Return"),
        (76, "Return"),
        (48, "Tab"),
        (49, "space"),
        (51, "BackSpace"),
        (53, "Escape"),
        (117, "Delete"),
        (114, "Insert"),
        (115, "Home"),
        (119, "End"),
        (116, "Page_Up"),
        (121, "Page_Down"),
        (123, "Left"),
        (124, "Right"),
        (125, "Down"),
        (126, "Up"),
        (122, "F1"),
        (120, "F2"),
        (99, "F3"),
        (118, "F4"),
        (96, "F5"),
        (97, "F6"),
        (98, "F7"),
        (100, "F8"),
        (101, "F9"),
        (109, "F10"),
        (103, "F11"),
        (111, "F12"),
        (105, "F13"),
        (107, "F14"),
        (113, "F15"),
        (106, "F16"),
        (64, "F17"),
        (79, "F18"),
        (80, "F19"),
        (90, "F20"),
    ];

    /// A table key by code, a letter by what the layout types, or an unnamed key.
    pub fn chord_key(code: u16, typed: Option<char>) -> ChordKey {
        KEYS.iter()
            .find(|(known, _)| *known == code)
            .and_then(|(_, name)| ChordKey::from_name(name))
            .or_else(|| typed.and_then(ChordKey::from_char))
            .unwrap_or(ChordKey::Other)
    }
}

#[cfg(test)]
mod tests {
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::PreferencesModel;
    use tessera_ui::preferences::navigation::SectionId;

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
    }
}
