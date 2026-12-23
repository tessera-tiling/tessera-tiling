// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[test]
fn test_search_matches_a_phrase_across_label_words() {
    let index = build_search_index(&english());
    // "small window" spans two words of the same label.
    let hits = index.search("small window");
    assert!(!hits.is_empty(), "{hits:?}");
}

#[test]
fn test_search_match_reports_the_section_and_the_entry() {
    let index = build_search_index(&english());
    let hits = index.search("mouse");

    let hit: &SearchMatch = hits
        .iter()
        .find(|hit| hit.entry.section == SectionId::Mouse)
        .expect("a mouse result");

    assert_eq!(hit.entry.section, SectionId::Mouse);
    assert!(hit.entry.key.starts_with("mouse."));
}

#[test]
fn test_search_entry_is_constructible_with_localized_synonyms() {
    let entry = SearchEntry::new(
        "general.demo",
        SectionId::Spacing,
        "Demo",
        "demo",
        &["alias", "outro"],
    );

    assert_eq!(entry.section, SectionId::Spacing);
    assert_eq!(entry.label, "Demo");
    // The label itself is searchable, so it joins the synonym list.
    assert_eq!(entry.keywords, ["Demo", "alias", "outro"]);
    assert!(!entry.anchor.is_empty());
}

#[test]
fn test_the_search_index_is_searchable_after_it_is_built() {
    let index: SearchIndex = build_search_index(&english());
    assert!(!index.search("mouse").is_empty());
}

#[test]
fn test_a_result_names_the_section_it_belongs_to() {
    let en = english();
    let pt = portuguese();

    let label = navigation_result_label(&en, SectionId::Shortcuts);
    assert!(label.contains(&SectionId::Shortcuts.title(&en)), "{label}");
    assert!(!label.contains('{'), "{label}");

    let localized = navigation_result_label(&pt, SectionId::Shortcuts);
    assert!(
        localized.contains(&SectionId::Shortcuts.title(&pt)),
        "{localized}"
    );
}

#[test]
fn navigation_sections_provide_icons_and_unique_glyphs() {
    for section in SectionId::all().iter().copied() {
        let icon = section.icon_name();
        assert!(!icon.is_empty(), "section {:?} missing icon", section);
        assert!(
            icon.ends_with("-symbolic"),
            "section {:?} icon should be symbolic: {}",
            section,
            icon
        );
        assert!(
            section.glyph().is_some_and(|glyph| !glyph.is_empty()),
            "section {:?} missing glyph",
            section
        );
    }

    let glyphs: std::collections::HashSet<_> = SectionId::all()
        .iter()
        .map(|section| section.glyph())
        .collect();
    assert_eq!(glyphs.len(), SectionId::all().len());
}

#[test]
fn test_navigation_groups_and_classification() {
    let en = english();

    assert_eq!(
        NavGroup::ALL,
        [
            NavGroup::General,
            NavGroup::Organization,
            NavGroup::Input,
            NavGroup::Footer
        ]
    );
    assert_eq!(NavGroup::Footer.title(&en), "");
    // General first, Input last before the untitled Footer, which holds About alone.
    let grouped: Vec<_> = SectionId::all()
        .iter()
        .map(|section| (section.group(), *section))
        .collect();
    assert_eq!(
        grouped,
        [
            (NavGroup::General, SectionId::Application),
            (NavGroup::Organization, SectionId::Session),
            (NavGroup::Organization, SectionId::Layouts),
            (NavGroup::Organization, SectionId::Rules),
            (NavGroup::Organization, SectionId::Spacing),
            (NavGroup::Input, SectionId::Shortcuts),
            (NavGroup::Input, SectionId::Mouse),
            (NavGroup::Footer, SectionId::About),
        ]
    );
    assert_eq!(SectionId::all()[0], SectionId::Application);
    assert_eq!(
        SectionId::all()[SectionId::all().len() - 1],
        SectionId::About
    );
}

/// Each About fact and control is found by its own label, in every shipped language, and the
/// environment facts also by the words of the environment (display server, compositor).
#[test]
fn every_about_fact_is_found_by_its_label_in_every_language() {
    const LABELS: &[(&str, &str)] = &[
        ("about.version", "ui-label-about-version"),
        ("about.license", "ui-label-about-license"),
        ("about.interface", "ui-label-about-interface"),
        ("about.session", "ui-label-about-session"),
        ("about.window-manager", "ui-label-about-window-manager"),
        ("about.language", "ui-label-about-language"),
        ("about.copy", "ui-search-entry-version-environment"),
        ("about.license-view", "ui-button-about-view-license"),
    ];
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let index = build_search_index(&localizer);
        // Scoped to About so broad terms from other pages cannot mask About matches.
        let about = SearchIndex::new(
            index
                .entries_for(SectionId::About)
                .into_iter()
                .cloned()
                .collect(),
        );
        for (key, label_id) in LABELS {
            // One entry at a time: each label must find its row without depending on result rank.
            let label = localizer.text(label_id);
            let entry = about
                .entries()
                .iter()
                .find(|entry| entry.key == *key)
                .unwrap_or_else(|| panic!("{key} is not in About"))
                .clone();
            let found = !SearchIndex::new(vec![entry]).search(&label).is_empty();
            assert!(found, "{locale}: {label:?} does not reach {key}");
        }
        for word in localizer
            .text("ui-search-synonym-environment")
            .split_whitespace()
        {
            for key in ["about.interface", "about.session", "about.window-manager"] {
                let found = about.search(word).iter().any(|hit| hit.entry.key == key);
                assert!(found, "{locale}: {word:?} does not reach {key}");
            }
        }
    }
}

/// The scope row of General is found by the tiling synonyms, in every shipped language.
#[test]
fn the_scope_row_is_found_by_the_tiling_synonyms() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let index = build_search_index(&localizer);
        for word in localizer
            .text("ui-search-synonym-tiling")
            .split_whitespace()
        {
            let found = index.search(word).iter().any(|hit| {
                hit.entry.anchor == "session.scope" && hit.entry.section == SectionId::Layouts
            });
            assert!(found, "{locale}: searching {word:?} finds session.scope");
        }
    }
}

/// The language and notification-style rows of General are found by their
/// label and by their synonyms. The words that name the interface look find
/// the look row.
#[test]
fn the_language_and_notification_rows_are_searchable() {
    let rows = [
        (
            "application.language",
            "ui-label-language",
            &["locale", "translation"][..],
            &["língua", "tradução"][..],
        ),
        (
            "application.notification-style",
            "ui-search-entry-notices",
            &["notifications", "hud"][..],
            &["notificações", "hud"][..],
        ),
    ];

    for localizer in [english(), portuguese()] {
        let index = build_search_index(&localizer);
        let locale = localizer.locale();
        for (anchor, label_id, english_words, portuguese_words) in rows {
            let words = if locale == "en" {
                english_words
            } else {
                portuguese_words
            };
            let queries = std::iter::once(localizer.text(label_id))
                .chain(words.iter().map(|word| (*word).to_owned()));
            for query in queries {
                let found = index.search(&query).iter().any(|hit| {
                    hit.entry.anchor == anchor && hit.entry.section == SectionId::Application
                });
                assert!(found, "{locale}: searching {query:?} finds {anchor}");
            }
        }

        // The look words find the look row among the Application rows, because a
        // broad word fills the eight results with other pages.
        let application = SearchIndex::new(
            index
                .entries_for(SectionId::Application)
                .into_iter()
                .cloned()
                .collect(),
        );
        let look_words: &[&str] = if locale == "en" {
            &["appearance", "theme"]
        } else {
            &["aparência", "tema"]
        };
        for word in look_words {
            assert!(
                application
                    .search(word)
                    .iter()
                    .any(|hit| hit.entry.anchor == "application.ui-style"),
                "{locale}: searching {word:?} finds the look row"
            );
        }
    }
}

/// The overflow policy row of General is found by its label and by its
/// synonyms.
#[test]
fn the_overflow_policy_row_is_searchable() {
    for localizer in [english(), portuguese()] {
        let index = build_search_index(&localizer);
        let locale = localizer.locale();
        let words: &[&str] = if locale == "en" {
            &["overflow", "policy", "excess"]
        } else {
            &["transbordamento", "política", "excesso"]
        };
        let queries = std::iter::once(localizer.text("ui-overflow-policy-label"))
            .chain(words.iter().map(|word| (*word).to_owned()));
        for query in queries {
            let found = index.search(&query).iter().any(|hit| {
                hit.entry.anchor == "layouts.overflow-policy"
                    && hit.entry.section == SectionId::Layouts
            });
            assert!(
                found,
                "{locale}: searching {query:?} finds layouts.overflow-policy"
            );
        }
    }
}

/// The overflow HUD warning switch of General is found by its label and by
/// its synonyms.
#[test]
fn the_overflow_hud_warning_row_is_searchable() {
    for localizer in [english(), portuguese()] {
        let index = build_search_index(&localizer);
        let locale = localizer.locale();
        let words: &[&str] = if locale == "en" {
            &["warning", "alert", "announcement"]
        } else {
            &["aviso", "alerta", "anúncio"]
        };
        let queries = std::iter::once(localizer.text("ui-overflow-hud-warning-label"))
            .chain(words.iter().map(|word| (*word).to_owned()));
        for query in queries {
            let found = index.search(&query).iter().any(|hit| {
                hit.entry.anchor == "layouts.overflow-hud-warning"
                    && hit.entry.section == SectionId::Layouts
            });
            assert!(
                found,
                "{locale}: searching {query:?} finds layouts.overflow-hud-warning"
            );
        }
    }
}

/// The main-area and workspace synonyms reach the rows that anchor them in
/// pt-BR: "painel principal" finds the new-windows-to-main row and
/// "workspace" the follow-space row, through the synonym words only.
#[test]
fn the_main_area_and_workspace_synonyms_reach_their_anchors() {
    let index = build_search_index(&portuguese());
    for (query, anchor, section) in [
        (
            "painel principal",
            "layouts.new-windows-to-main",
            SectionId::Layouts,
        ),
        (
            "monitor voltar",
            "session.return-monitor",
            SectionId::Session,
        ),
        ("workspace", "workspaces.follow-thrown", SectionId::Session),
    ] {
        let found = index
            .search(query)
            .iter()
            .any(|hit| hit.entry.anchor == anchor && hit.entry.section == section);
        assert!(found, "pt-BR: searching {query:?} finds {anchor}");
    }
}

/// No ranking: a hit keeps its index position whichever field it matched.
#[test]
fn search_keeps_the_index_order_whatever_field_matches() {
    let index = SearchIndex::new(vec![
        SearchEntry::new("prefix", SectionId::Spacing, "foobar", "a.prefix", &[]),
        SearchEntry::new(
            "keyword",
            SectionId::Spacing,
            "other",
            "a.keyword",
            &["foo"],
        ),
        SearchEntry::new("label", SectionId::Spacing, "foo", "a.label", &[]),
    ]);

    assert_eq!(ranked(&index, "foo"), ["prefix", "keyword", "label"]);
}

#[test]
fn search_stops_at_eight_results() {
    let index = SearchIndex::new(
        (0..12)
            .map(|n| {
                let key = format!("k{n}");
                SearchEntry::new(&key, SectionId::Spacing, "foo", &key, &[])
            })
            .collect(),
    );

    assert_eq!(
        ranked(&index, "foo"),
        ["k0", "k1", "k2", "k3", "k4", "k5", "k6", "k7"]
    );
}

/// pt-BR "layout" lists its
/// rows in order; "zzzz" lists nothing.
#[test]
fn the_layout_query_lists_the_matching_rows_in_order() {
    let index = build_search_index(&portuguese());
    let labels: Vec<String> = index
        .search("layout")
        .into_iter()
        .map(|hit| hit.entry.label)
        .collect();

    assert_eq!(
        labels,
        // "layout" names the Layouts page: its rows come first, the Session row after them.
        [
            "Ciclo de layouts",
            "Adicionar layout",
            "Janelas na área principal",
            "Tamanho da área principal",
            "Memorizar um layout por área",
            "Um layout para cada monitor",
            "Layout inicial",
            "Restaurar layouts ao iniciar",
        ]
    );
    assert!(index.search("zzzz").is_empty());
}

/// The Layouts page draws no scope or output row, and the per-monitor switch only with
/// several monitors: the search does not lead to a row that is not there.
#[test]
fn the_offered_search_skips_the_layout_rows_the_page_does_not_draw() {
    let localizer = english();
    let anchors = |outputs: &[&str]| -> Vec<String> {
        let mut model = tessera_ui::PreferencesModel::new(&localizer);
        model.outputs = outputs.iter().map(|name| (*name).to_owned()).collect();
        build_search_index(&localizer)
            .offered(&model)
            .entries()
            .iter()
            .map(|entry| entry.anchor.clone())
            .collect()
    };
    let one = anchors(&["DP-1"]);
    let two = anchors(&["DP-1", "HDMI-1"]);

    for anchors in [&one, &two] {
        assert!(
            !anchors
                .iter()
                .any(|a| a == "session.scope" || a == "session.output")
        );
    }
    assert!(!one.iter().any(|a| a == "session.arrangement"));
    assert!(two.iter().any(|a| a == "session.arrangement"));
}

#[test]
fn every_persisted_control_key_resolves_to_its_control() {
    use tessera_ui::preferences::edit::ControlId;
    use tessera_ui::preferences::navigation::control_of_key;

    for &control in ControlId::ALL {
        assert_eq!(
            control_of_key(control.id()),
            Some(control),
            "persisted key {}",
            control.id()
        );
    }
    assert_eq!(
        control_of_key("session.workspace-auto-back-and-forth"),
        Some(ControlId::WorkspaceAutoBackAndForth)
    );
}

/// Typing the name of a page puts a row of that page first, so Return (which opens the first
/// hit) lands on the page the reader named.
#[test]
fn a_section_name_query_ranks_that_section_first() {
    for localizer in [english(), portuguese()] {
        let index = build_search_index(&localizer);
        for section in [SectionId::Layouts, SectionId::Rules, SectionId::Shortcuts] {
            let hits = index.search(&section.title(&localizer));
            let first = hits
                .first()
                .map(|hit| (hit.entry.section, hit.entry.label.clone()));
            assert_eq!(
                first.map(|(section, _)| section),
                Some(section),
                "{:?}",
                hits.iter()
                    .map(|hit| (hit.entry.section, hit.entry.label.as_str()))
                    .collect::<Vec<_>>()
            );
        }
    }
}

/// The controls no search entry leads to: the agent rows belong to a contributed section, the
/// rules page has entries of its own for its lists, and the rest are buttons that show only
/// beside the row they serve.
const NOT_SEARCHABLE: &[ControlId] = &[
    ControlId::McpEnabled,
    ControlId::McpMode,
    ControlId::McpToolsScope,
    ControlId::RuleApplications,
    ControlId::RuleBlacklist,
    ControlId::UiStyleRelaunch,
    ControlId::OpenNotificationSettings,
    ControlId::OpenAutostartSettings,
];

#[test]
fn the_search_index_leads_to_every_control_with_a_row() {
    let index = build_search_index(&english());
    let missing: Vec<&str> = ControlId::ALL
        .iter()
        .filter(|control| !NOT_SEARCHABLE.contains(control))
        .map(|control| control.id())
        .filter(|id| !index.entries().iter().any(|entry| entry.anchor == *id))
        .collect();
    assert_eq!(missing, [""; 0]);
}
