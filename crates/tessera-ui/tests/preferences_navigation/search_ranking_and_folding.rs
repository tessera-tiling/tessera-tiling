// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn search_keeps_the_index_order_between_equal_scores() {
    let index = SearchIndex::new(vec![
        SearchEntry::new("first", SectionId::Spacing, "foo", "a.first", &[]),
        SearchEntry::new("second", SectionId::Spacing, "foo", "a.second", &[]),
    ]);

    assert_eq!(ranked(&index, "foo"), ["first", "second"]);
}

/// The combining marks U+0300 and U+036F are both folded away from a Latin
/// letter, so a label spelled with either still answers to the plain word.
#[test]
fn accent_folding_covers_the_whole_combining_block() {
    let index = SearchIndex::new(vec![
        SearchEntry::new("low", SectionId::Spacing, "a\u{300}b", "a.low", &[]),
        SearchEntry::new("high", SectionId::Spacing, "a\u{36f}c", "a.high", &[]),
    ]);

    assert_eq!(ranked(&index, "ab"), ["low"]);
    assert_eq!(ranked(&index, "ac"), ["high"]);
}

/// U+1EFF belongs to the Latin Extended Additional block and has no
/// decomposition, so only the block test tells it is Latin: its accent folds
/// away and the word equals the plain query, so both entries match in index order.
#[test]
fn accent_folding_treats_latin_extended_additional_letters_as_latin() {
    let index = SearchIndex::new(vec![
        SearchEntry::new(
            "keyword",
            SectionId::Spacing,
            "other",
            "a.keyword",
            &["\u{1eff}"],
        ),
        SearchEntry::new(
            "label",
            SectionId::Spacing,
            "\u{1eff}\u{301}",
            "a.label",
            &[],
        ),
    ]);

    assert_eq!(ranked(&index, "\u{1eff}"), ["keyword", "label"]);
}

#[test]
fn the_section_name_joins_each_entry_keywords_exactly_once() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let index = build_search_index(&localizer);
        for entry in index.entries() {
            let name = entry.section.title(&localizer);
            let count = entry.keywords.iter().filter(|word| **word == name).count();
            assert_eq!(
                count, 1,
                "{locale}: {} holds '{name}' {count} times",
                entry.key
            );
        }
    }
}

#[test]
fn every_section_has_an_icon() {
    for section in SECTIONS {
        assert!(
            !section.icon_name.is_empty(),
            "{} has no icon",
            section.slug
        );
    }
}

#[test]
fn the_layouts_page_holds_scope_and_main_pane() {
    let index = build_search_index(&english());
    let anchors_of = |section: SectionId| -> BTreeSet<String> {
        index
            .entries_for(section)
            .iter()
            .map(|entry| entry.anchor.clone())
            .collect()
    };
    let layouts = anchors_of(SectionId::Layouts);
    let moved = [
        "session.scope",
        "session.output",
        "session.arrangement",
        "session.main-pane-count",
        "session.main-pane-ratio",
    ];
    for anchor in moved {
        assert!(layouts.contains(anchor), "Layouts lacks {anchor}");
        for other in [SectionId::Spacing, SectionId::Session] {
            assert!(
                !anchors_of(other).contains(anchor),
                "{anchor} must not be on {}",
                other.id()
            );
        }
    }
}

#[test]
fn a_new_model_opens_on_the_areas_and_windows_section() {
    let model = tessera_ui::PreferencesModel::new(&english());
    assert_eq!(model.active_tab, SectionId::Session);
}

#[test]
fn the_report_and_recovery_controls_live_on_about() {
    let index = tessera_ui::build_search_index(&english());
    for key in [
        tessera_ui::preferences::pages::about::DEBUG_COPY,
        tessera_ui::preferences::pages::about::DEBUG_RESET_LAYOUTS,
    ] {
        let entry = index
            .entries()
            .iter()
            .find(|entry| entry.key == key)
            .unwrap_or_else(|| panic!("{key} is not in the index"));
        assert_eq!(entry.section, SectionId::About, "{key}");
    }
}

#[test]
fn the_neutral_model_names_the_body_of_the_rows_that_draw_more_than_a_control() {
    use tessera_ui::preferences::edit::{RowBody, row_body};

    assert_eq!(row_body("application.mcp-tools-scope"), RowBody::Boxed);
    assert_eq!(
        row_body("application.notification-style"),
        RowBody::Plain,
        "no sample shows under the channel"
    );
    assert_eq!(row_body("mouse.open-shortcuts"), RowBody::Link);
    assert_eq!(row_body("application.mcp-status"), RowBody::Status);
    assert_eq!(row_body("application.language"), RowBody::Plain);
    assert_eq!(row_body(""), RowBody::Plain);
}

/// Every section carries an icon and names itself with a translated title in every shipped
/// locale, never with the bare catalog id.
#[test]
fn every_section_has_a_title_and_icon_in_every_locale() {
    for section in SectionId::all().iter().copied() {
        assert!(
            !section.icon_name().is_empty(),
            "{} has no icon",
            section.id()
        );
        for locale in shipped_locales() {
            let title = section.title(&Localizer::with_locale(locale));
            assert!(
                !title.is_empty(),
                "{} has no title in {locale}",
                section.id()
            );
            assert_ne!(
                title,
                section.message_id().as_str(),
                "{} names the catalog id in {locale}",
                section.id()
            );
        }
    }
}

/// The keys the redesign added resolve in every shipped locale and hold that locale's wording,
/// not the English one. The list mirrors the one the tessera-i18n parity tests hold.
#[test]
fn redesign_keys_exist_in_all_locales_and_are_translated() {
    // Navigation shell
    const REDESIGN_KEYS: &[&str] = &[
        "ui-nav-label-organization",
        "ui-nav-label-input",
        "ui-nav-search-placeholder",
        "ui-nav-search-label",
        "ui-nav-sections-label",
        "ui-nav-back",
        "ui-nav-search-no-results",
        "ui-nav-search-no-results-hint",
        "ui-nav-result-in-section",
        // Floating notice window ("toast")
        "ui-toast-undo",
        // Destinations adjustment
        "ui-destination-saved",
        "ui-destination-session",
        "ui-destination-unavailable",
        "ui-destination-saved-hint",
        "ui-destination-session-hint",
        "ui-destination-unavailable-hint",
        // Section states
        "ui-section-mouse-focus",
        "ui-section-mouse-movement",
        "ui-section-layouts-session-hint",
        "ui-section-general-monitors",
        "ui-section-debug-summary",
        "ui-section-debug-details",
        "ui-section-layouts-cycle",
        "ui-section-layouts-available",
        "ui-section-empty-shortcuts",
        // Debug
        "ui-debug-refresh",
        "ui-debug-refreshed",
        "ui-debug-copy-confirmed",
        "ui-debug-privacy-warning",
        "ui-debug-snapshot-missing",
        "ui-debug-snapshot-collected",
        "ui-debug-snapshot-failed",
    ];
    /// The words that read the same in another language as in English — `In` in German and
    /// Italian, `Session` in French — the borrowing the tessera-i18n parity tests also allow.
    const BORROWED: &[(&str, &str)] = &[
        ("ui-nav-result-in-section", "de"),
        ("ui-nav-result-in-section", "it"),
        ("ui-section-debug-summary", "fr"),
    ];
    for key in REDESIGN_KEYS {
        // `ui-nav-result-in-section` is the one key of the list that names an argument.
        let args: Vec<(&'static str, String)> = match *key {
            "ui-nav-result-in-section" => vec![("section", "X".to_owned())],
            _ => Vec::new(),
        };
        let english = english().text_with_pairs(key, &args);
        for locale in shipped_locales() {
            let text = Localizer::with_locale(locale).text_with_pairs(key, &args);
            assert_ne!(text, *key, "{key} is missing from {locale}");
            if locale != "en" && !BORROWED.contains(&(*key, locale)) {
                assert_ne!(text, english, "{key} stays English in {locale}");
            }
        }
    }
}

/// No section takes a generic bucket name: the approved "General" heading lives on the
/// navigation group, never on a section, and no catalog ships a standalone "Advanced"
/// heading (only the "Advanced log" subsection), so the English word is pinned.
#[test]
fn no_section_is_named_general_or_advanced() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        // Owner-approved (general=yes): the General heading exists and groups sections.
        let general = NavGroup::General.title(&localizer);
        assert!(
            !general.is_empty(),
            "{locale}: the approved General heading is missing"
        );
        for section in SectionId::all().iter().copied() {
            let title = section.title(&localizer);
            assert_ne!(
                title,
                general,
                "{locale}: {} takes the General heading",
                section.id()
            );
            assert!(
                !title.eq_ignore_ascii_case("advanced"),
                "{locale}: {} is named Advanced",
                section.id()
            );
        }
    }
}
