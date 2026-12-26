// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn the_navigation_lists_the_sections_of_each_group_in_order() {
    let sections: Vec<_> = SectionId::all()
        .iter()
        .map(|section| (section.id(), section.group()))
        .collect();
    assert_eq!(
        sections,
        [
            ("application", NavGroup::General),
            ("session", NavGroup::Organization),
            ("layouts", NavGroup::Organization),
            ("rules", NavGroup::Organization),
            ("spacing", NavGroup::Organization),
            ("shortcuts", NavGroup::Input),
            ("mouse", NavGroup::Input),
            ("about", NavGroup::Footer),
        ]
    );
}

/// The section names are the prototype `PAGES` names (`prototype-en.js` `pages`,
/// `prototype.js` `PAGES`), in the same order. Slugs stay stable (`session`, `spacing`,
/// `shortcuts`, ...): they key search anchors and page memory, which no prototype id changes.
#[test]
fn the_section_names_are_the_prototype_page_names() {
    let titles = |localizer: &Localizer| -> Vec<String> {
        SectionId::all()
            .iter()
            .map(|section| section.title(localizer))
            .collect()
    };
    assert_eq!(
        titles(&english()),
        [
            "Application",
            "Areas and windows",
            "Layouts",
            "Rules",
            "Spacing",
            "Shortcuts",
            "Mouse",
            "About and diagnostics",
        ]
    );
    assert_eq!(
        titles(&portuguese()),
        [
            "Aplicativo",
            "Áreas e janelas",
            "Layouts",
            "Regras",
            "Espaçamento",
            "Atalhos",
            "Mouse",
            "Sobre e diagnóstico",
        ]
    );
}

#[test]
fn every_section_is_declared_once() {
    // The model's tab and the navigation's section are one type, so there is
    // no mapping between them to keep in step.
    let tabs: &[PreferenceTab] = SectionId::all();
    assert_eq!(tabs.len(), 8);

    // One row per section, in display order, and each section reads its row.
    assert_eq!(SECTIONS.len(), SectionId::all().len());
    for (row, &section) in SECTIONS.iter().zip(SectionId::all()) {
        assert_eq!(
            row.id, section,
            "SECTIONS must follow SectionId::all() order"
        );
        assert_eq!(
            section.descriptor().id,
            section,
            "{section:?} reads another row"
        );
        assert_eq!(section.id(), row.slug);
    }

    // Slugs and catalog ids are declared once.
    let mut slugs = BTreeSet::new();
    let mut catalog_ids = BTreeSet::new();
    for row in SECTIONS {
        assert!(
            slugs.insert(row.slug),
            "slug {} is declared twice",
            row.slug
        );
        for id in row.catalog_ids() {
            assert!(catalog_ids.insert(id), "catalog id {id} is declared twice");
        }
    }

    // Every row declares search anchors.
    for row in SECTIONS {
        let ids: Vec<tessera_i18n::Message> = match row.anchors {
            SectionAnchors::Controls(controls) => controls
                .iter()
                .flat_map(|control| {
                    std::iter::once(control.label_id).chain(control.synonym_ids.iter().copied())
                })
                .collect(),
            SectionAnchors::Shortcuts { synonym_ids } => synonym_ids.to_vec(),
        };
        assert!(!ids.is_empty(), "section {} declares no anchor", row.slug);
    }

    // The search index is the rows' anchors: every entry
    // belongs to the row that declares it, under a key declared once.
    let mut keys = BTreeSet::new();
    let mut declared = Vec::new();
    for row in SECTIONS {
        for entry in row.search_entries(&english()) {
            assert_eq!(entry.section, row.id, "{} sits in another row", entry.key);
            assert!(
                keys.insert(entry.key.clone()),
                "search key {} is declared twice",
                entry.key
            );
            declared.push(entry.key);
        }
    }
    // The index lists the sections in the search order, not the sidebar's.
    let mut indexed: Vec<String> = build_search_index(&english())
        .entries()
        .iter()
        .map(|entry| entry.key.clone())
        .collect();
    indexed.sort();
    declared.sort();
    assert_eq!(indexed, declared);
}

/// The title of a page is the name of its tab, never a slogan:
/// the heading above the page and the navigation entry read the same text in
/// every shipped language, and the catalogs carry no separate heading id.
#[test]
fn the_page_title_is_the_name_of_its_tab() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for section in SectionId::all().iter().copied() {
            assert_eq!(
                tessera_ui::preferences::sections::section_header_title(section, &localizer),
                section.title(&localizer),
                "{locale}: the heading of {section:?} differs from its tab"
            );
            let id = format!("ui-header-title-{}", section.id());
            assert_eq!(
                localizer.text(&id),
                id,
                "{locale}: the catalog still carries {id}"
            );
        }
    }
}

/// The header switch names the two organization states. The ids it renders
/// resolve in every shipped language.
#[test]
fn the_header_switch_ids_resolve_in_every_locale() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for id in ["ui-header-tiling-on", "ui-header-tiling-off"] {
            let text = localizer.text(id);
            assert!(
                !text.trim().is_empty() && text != id,
                "{locale}: {id} does not resolve"
            );
        }
    }
}

#[test]
fn test_search_index_covers_every_section_with_its_labels() {
    let index = build_search_index(&english());

    for section in SectionId::all().iter().copied() {
        let hits = index.entries_for(section);
        assert!(
            !hits.is_empty(),
            "section {} has no searchable entries",
            section.id()
        );
        for entry in hits {
            assert_eq!(entry.section, section);
            assert!(
                !entry.label.trim().is_empty(),
                "entry in {} has no label",
                section.id()
            );
            assert!(
                !entry.keywords.is_empty(),
                "entry {} in {} has no keywords",
                entry.label,
                section.id()
            );
        }
    }
}

#[test]
fn test_search_matches_labels_case_insensitively() {
    let index = build_search_index(&english());
    let hits = index.search("margin");

    assert!(!hits.is_empty(), "no result for 'margin'");
    assert!(
        hits.iter()
            .any(|hit| hit.entry.label.to_lowercase().contains("margin")),
        "{hits:?}"
    );
    // Every hit names the section it belongs to.
    for hit in &hits {
        assert!(SectionId::all().contains(&hit.entry.section));
    }
}

#[test]
fn test_search_matches_localized_synonyms_in_the_active_language() {
    // "espaçamento" is the Portuguese label; the English index must not match it.
    let en = build_search_index(&english());
    assert!(
        en.search("espaçamento").is_empty(),
        "the English index matched a Portuguese-only word"
    );

    let pt = build_search_index(&portuguese());
    let hits = pt.search("espaçamento");
    assert!(
        !hits.is_empty(),
        "the Portuguese index missed 'espaçamento'"
    );
}

#[test]
fn test_search_matches_localized_synonyms_and_routes_to_the_right_section() {
    let pt = build_search_index(&portuguese());

    // "atalhos" is the Portuguese name of the Shortcuts section.
    let hits = pt.search("atalhos");
    assert!(!hits.is_empty(), "{hits:?}");
    assert!(
        hits.iter()
            .any(|hit| hit.entry.section == SectionId::Shortcuts),
        "{hits:?}"
    );

    // "diagnóstico" routes to the Debug section.
    let debug_hits = pt.search("diagnóstico");
    assert!(
        debug_hits
            .iter()
            .any(|hit| hit.entry.section == SectionId::About),
        "{debug_hits:?}"
    );
}

#[test]
fn a_singular_query_finds_the_plural_label() {
    // "Margens" is the label; the singular is not a prefix of it, so the
    // catalog synonym `margem` is what makes the control reachable.
    let pt = build_search_index(&portuguese());
    let hits = pt.search("margem");
    assert!(
        hits.iter()
            .any(|hit| hit.entry.anchor == "tiling.outer-margins"),
        "{hits:?}"
    );

    // Only the Portuguese half discriminates: the English label "Window
    // margins" already contains "margin", so it would pass without a synonym.
}

/// The retired per-side padding words still reach the unified padding control
/// in every shipped language.
#[test]
fn retired_side_padding_labels_find_the_unified_appearance_control() {
    for (locale, queries) in [
        (
            "en",
            [
                "top screen padding",
                "right screen padding",
                "bottom screen padding",
                "left screen padding",
            ],
        ),
        (
            "de",
            [
                "Bildschirmrand-Abstand oben",
                "Bildschirmrand-Abstand rechts",
                "Bildschirmrand-Abstand unten",
                "Bildschirmrand-Abstand links",
            ],
        ),
        (
            "es",
            [
                "Margen superior de la pantalla",
                "Margen derecho de la pantalla",
                "Margen inferior de la pantalla",
                "Margen izquierdo de la pantalla",
            ],
        ),
        (
            "fr",
            [
                "Espacement du bord supérieur de l’écran",
                "Espacement du bord droit de l’écran",
                "Espacement du bord inférieur de l’écran",
                "Espacement du bord gauche de l’écran",
            ],
        ),
        (
            "it",
            [
                "Spaziatura superiore dello schermo",
                "Spaziatura destra dello schermo",
                "Spaziatura inferiore dello schermo",
                "Spaziatura sinistra dello schermo",
            ],
        ),
        (
            "ja",
            [
                "上の画面端の余白",
                "右の画面端の余白",
                "下の画面端の余白",
                "左の画面端の余白",
            ],
        ),
        (
            "ko",
            [
                "위쪽 화면 여백",
                "오른쪽 화면 여백",
                "아래쪽 화면 여백",
                "왼쪽 화면 여백",
            ],
        ),
        (
            "pt-BR",
            [
                "Espaçamento superior da tela",
                "Espaçamento direito da tela",
                "Espaçamento inferior da tela",
                "Espaçamento esquerdo da tela",
            ],
        ),
        (
            "ru",
            [
                "Отступ от верхнего края экрана",
                "Отступ от правого края экрана",
                "Отступ от нижнего края экрана",
                "Отступ от левого края экрана",
            ],
        ),
        (
            "zh-CN",
            ["屏幕上边距", "屏幕右边距", "屏幕下边距", "屏幕左边距"],
        ),
    ] {
        let index = build_search_index(&Localizer::with_locale(locale));
        for query in queries {
            assert!(
                index
                    .search(query)
                    .iter()
                    .any(|hit| hit.entry.section == SectionId::Spacing
                        && hit.entry.anchor == "tiling.padding"),
                "{locale}: {query:?}"
            );
        }
    }
}

#[test]
fn accents_do_not_change_the_result() {
    for (index, plain, accented, shouting) in [
        (
            build_search_index(&portuguese()),
            "espacamento",
            "espaçamento",
            "ESPAÇAMENTO",
        ),
        (
            build_search_index(&english()),
            "margins",
            "mårgíns",
            "MÁRGINS",
        ),
    ] {
        let expected = index.search(plain);
        assert!(!expected.is_empty(), "'{plain}' finds nothing");
        assert_eq!(index.search(accented), expected, "'{accented}'");
        assert_eq!(index.search(shouting), expected, "'{shouting}'");
    }
}

#[test]
fn accent_folding_keeps_japanese_and_russian_words_apart() {
    // The voiced sound mark (ガ vs カ) and the breve (й vs и) change the word
    // in their scripts; only the accents of Latin letters are folded away.
    let entry = |key: &str, label: &str| {
        SearchEntry::new(key, SectionId::Spacing, label, "general.demo", &[])
    };
    for (voiced, plain) in [("ガイド", "カイド"), ("война", "воина")] {
        let index = SearchIndex::new(vec![entry("voiced", voiced), entry("plain", plain)]);
        let keys = |query: &str| -> Vec<String> {
            index
                .search(query)
                .into_iter()
                .map(|hit| hit.entry.key)
                .collect()
        };
        assert_eq!(keys(voiced), ["voiced"], "'{voiced}'");
        assert_eq!(keys(plain), ["plain"], "'{plain}'");
    }
}

#[test]
fn test_search_returns_an_empty_state_for_an_unknown_query() {
    let index = build_search_index(&english());
    assert!(index.search("zzzzz-not-a-preference").is_empty());
}

#[test]
fn test_search_tolerates_a_blank_query() {
    let index = build_search_index(&english());
    assert!(index.search("").is_empty());
    assert!(index.search("   ").is_empty());
}

#[test]
fn test_search_index_is_deterministic_and_free_of_duplicates() {
    let index = build_search_index(&english());
    let keys: Vec<String> = index
        .entries()
        .iter()
        .map(|entry| entry.key.clone())
        .collect();

    let mut unique = keys.clone();
    unique.sort_unstable();
    unique.dedup();
    assert_eq!(unique.len(), keys.len(), "duplicate search keys: {keys:?}");
}

#[test]
fn test_search_entry_carries_the_control_anchor_used_to_move_focus() {
    let index = build_search_index(&english());
    let hits = index.search("margin");

    let hit = hits
        .iter()
        .find(|hit| hit.entry.label.to_lowercase().contains("margin"))
        .expect("a margin result");

    // The anchor is the stable id of the control, so the GTK layer can find
    // the widget again and move the focus there.
    assert!(!hit.entry.anchor.is_empty());
    assert_eq!(hit.entry.section, SectionId::Spacing);
}
