// SPDX-License-Identifier: GPL-3.0-or-later
use super::common::Scheme;
use crate::support;
use crate::support::colour::{MUTED_TEXT_RATIO, read_contrast};
use crate::support::fixtures::{KEY_A, KEY_DOWN, KEY_K, KEY_RETURN, KEY_UP, OpenWindow, Probe};
use tessera_ui::SectionId;
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::view_model::UiModel;

impl Scheme {
    /// The text colour of `label` keeps the contrast a muted role keeps over `background.property`,
    /// the colour the surface behind it draws now.
    fn assert_readable(self, open: &OpenWindow, label: &str, background: &str, property: &str) {
        let (text, ground) = (open.text(label, "color"), open.text(background, property));
        let window = if matches!(self, Self::Dark) {
            30.0
        } else {
            252.0
        };
        let ratio = read_contrast(&text, &ground, [window; 3]);
        assert!(
            ratio >= MUTED_TEXT_RATIO,
            "{self:?}: {label} {text} over {background}.{property} {ground} is {ratio:.2}:1, under {MUTED_TEXT_RATIO}:1"
        );
    }
}

crate::support::qt_tests! {
    /// A note is wrapped, never elided: a long note on the General page (the decorations
    /// note) shows all its words and its row is as tall as the wrapped text.
    fn a_long_note_is_wrapped_and_not_elided_on_the_general_page() {
        let open = OpenWindow::builder()
            .edit(|model| {
                model.general.decorations_support =
                    tessera_ui::preferences::DecorationsSupport::Supported {
                        refusals: vec!["Dialogs keep their decorations.".to_owned()],
                    };
            })
            .open();
        let page = open.show(SectionId::Spacing);
        let mut notes = 0;
        for (index, row) in open.state.rows_of(page).iter().enumerate() {
            let data = row.data();
            if data.kind != NodeKind::Info || data.title.is_empty() {
                continue;
            }
            let row_name = open.item(page, index);
            // The note of a page the tree draws is the label itself.
            let text = if row_name.starts_with("settings-note-") {
                row_name.clone()
            } else {
                format!("{row_name}-text")
            };
            assert_eq!(
                open.text(&text, "truncated"),
                "false",
                "row {index} ({:?}) is elided",
                data.title
            );
            assert_eq!(
                open.text(&text, "elide"),
                "ElideNone",
                "row {index} is elided on the right"
            );
            assert!(
                open.number(&row_name, "height") >= open.number(&text, "contentHeight"),
                "row {index} is shorter than its wrapped text"
            );
            notes += 1;
        }
        assert!(notes > 0, "the General page has no note row: {:?}", open.state.rows_of(page).iter().map(|r| (r.kind, r.title.clone(), r.anchor.clone())).collect::<Vec<_>>());
    }

    /// A search hit on the General page names an anchor that one of its rows holds, so
    /// the window can scroll to it (`rowOfAnchor`).
    fn a_search_anchor_of_the_general_page_reaches_its_row() {
        // The window searches `build_search_index(..).offered(model)`: the decorations choice is
        // listed, and drawn, only where the session can hide them.
        for hideable in [false, true] {
            let support = if hideable {
                tessera_ui::preferences::DecorationsSupport::Supported {
                    refusals: Vec::new(),
                }
            } else {
                tessera_ui::preferences::DecorationsSupport::default()
            };
            let mut model = UiModel::for_locale("en").preferences;
            model.general.decorations_support = support.clone();
            let open = OpenWindow::builder()
                .edit(move |model| model.general.decorations_support = support)
                .open();
            let page = open.show(SectionId::Spacing);
            let index = tessera_ui::build_search_index(&tessera_i18n::Localizer::with_locale("en"))
                .offered(&model);
            let mut reached = 0;
            let mut decorations = false;
            for entry in index.entries() {
                if entry.section != SectionId::Spacing {
                    continue;
                }
                assert!(
                    open.state.row_of(page, &entry.anchor).is_some(),
                    "{} reaches no row of the General page (decorations hideable: {hideable})",
                    entry.anchor
                );
                decorations |= entry.key == "spacing.window-decorations";
                reached += 1;
            }
            assert!(
                reached >= 6,
                "only {reached} Appearance anchors were checked"
            );
            assert_eq!(
                decorations, hideable,
                "the decorations anchor is searchable exactly where the choice is drawn"
            );
        }
    }

    /// The answers of the search float in a popup under the field: the
    /// sidebar, the body and the page stay where they were, at most eight answers are drawn, and
    /// each says the bare name of its section. A click on an answer opens its page and closes the popup.
    fn search_results_float_and_do_not_move_the_page() {
        let open = OpenWindow::open();
        let watched = ["body", "sidebar", "sections", "page-column", "page-box"];
        let before: Vec<String> = watched.iter().map(|name| open.text(name, "y")).collect();
        assert!(open.root.set_text("search", "text", "layout"));
        support::settle();
        assert_eq!(open.text("search-popup", "visible"), "true");
        for (name, y) in watched.iter().zip(&before) {
            assert_eq!(&open.text(name, "y"), y, "{name} moved with the search");
        }
        let hits = open.app().search("layout");
        assert!(
            !hits.is_empty() && hits.len() <= 8,
            "{} answers for \"layout\"",
            hits.len()
        );
        assert!(open.root.type_of("search-result-0").is_some());
        assert!(
            open.root
                .type_of(&format!("search-result-{}", hits.len()))
                .is_none(),
            "the popup lists more answers than the search found"
        );
        assert_eq!(
            open.text("search-result-0-title", "text"),
            hits[0].label,
            "the first answer"
        );
        let section = open.text("search-result-0-section", "text");
        assert_eq!(section, hits[0].section_title);
        assert!(!section.starts_with("In "), "{section:?}");

        assert!(open.root.emit("search-result-0", "clicked"));
        support::settle();
        assert_eq!(
            open.text("preferences", "section"),
            hits[0].page.to_string()
        );
        assert_eq!(open.text("search-popup", "visible"), "false");
    }

    fn search_arrows_mark_only_existing_answers_and_return_opens_the_marked_one() {
        let open = OpenWindow::open();
        assert!(open.root.emit("search", "forceActiveFocus"));
        assert!(open.root.set_text("search", "text", "layout"));
        support::settle();
        let hits = open.app().search("layout");
        assert!(hits.len() > 1);
        assert_eq!(open.text("search-results", "currentIndex"), "-1");
        for (key, expected) in [(KEY_UP, 0), (KEY_UP, 0), (KEY_DOWN, 1)] {
            assert!(open.root.press_key("", key, 0, ""));
            support::settle();
            assert_eq!(open.text("search-results", "currentIndex"), expected.to_string());
            assert_eq!(open.text("search", "activeFocus"), "true");
        }
        let hit = &hits[1];
        assert_eq!(open.text("search-result-1", "highlighted"), "true");
        assert_ne!(open.text("preferences", "section"), hit.page.to_string());
        open.root.press_key("search", KEY_RETURN, 0, "");
        support::settle();
        assert_eq!(open.text("preferences", "section"), hit.page.to_string());
        assert_eq!(open.text("search-popup", "visible"), "false");
        assert_eq!(open.text("search", "text"), "");
        let tree = open.state.tree(hit.page).expect("the opened page tree");
        let target = tree.nodes().find(|node| node.anchor.as_deref() == Some(&hit.anchor))
            .expect("the result's focus target");
        assert_eq!(open.app().heard().focus, target.id.to_string());
        assert_eq!(open.text("search", "activeFocus"), "false");
    }

    /// An empty answer is two grey paragraphs (the answer, then the hint) in the same popup,
    /// under the field, and the page stays where it was.
    fn an_empty_search_says_so_inside_the_popup() {
        let open = OpenWindow::open();
        let before = open.text("body", "y");
        assert!(open.root.set_text("search", "text", "zzzzqqqq"));
        support::settle();
        assert_eq!(open.text("search-popup", "visible"), "true");
        assert_eq!(
            open.text("body", "y"),
            before,
            "the body moved with the search"
        );
        assert_eq!(open.text("no-results", "visible"), "true");
        assert_eq!(
            open.text("no-results", "text"),
            open.state.text("ui-nav-search-no-results")
        );
        assert_eq!(open.text("no-results-hint", "visible"), "true");
        assert_eq!(
            open.text("no-results-hint", "text"),
            open.state.text("ui-nav-search-no-results-hint")
        );
        assert_eq!(open.text("search-results", "visible"), "false");
    }

    /// The shortcut hint stays visible and the popup follows `NavigationSearch` across typed,
    /// blank, and cleared queries without reading back `field.text`.
    fn search_hint_and_results_follow_navigation_search() {
        let open = OpenWindow::open();
        assert_eq!(open.text("search-hint", "visible"), "true");
        assert_eq!(open.text("sidebar", "searching"), "false");

        assert!(open.root.set_text("search", "text", "layout"));
        support::settle();
        assert_eq!(open.text("sidebar", "searching"), "true");
        assert_eq!(open.text("search-hint", "visible"), "true");
        assert_eq!(open.text("search-popup", "visible"), "true");
        assert!(open.root.type_of("search-result-0").is_some());

        assert!(open.root.set_text("search", "text", "   "));
        support::settle();
        assert_eq!(open.text("sidebar", "searching"), "false");
        assert_eq!(open.text("search-hint", "visible"), "true");
        assert_eq!(open.text("search-popup", "visible"), "false");
        assert!(open.root.type_of("search-result-0").is_none());
    }

    /// A reload of the window while the reader types keeps the text, the cursor and the focus,
    /// so the next letter lands where the reader left off.
    fn a_reload_between_two_letters_keeps_the_typed_search() {
        let open = OpenWindow::open();
        assert!(open.root.emit("search", "forceActiveFocus"));
        support::settle();
        assert!(open.root.press_key("", KEY_A, 0, "a"));
        support::settle();
        assert!(open.root.invoke("reload"));
        support::settle();
        assert_eq!(open.text("search", "text"), "a");
        assert_eq!(open.text("search", "cursorPosition"), "1");
        assert_eq!(open.text("search", "activeFocus"), "true");
        assert!(open.root.press_key("", KEY_K, 0, "k"));
        support::settle();
        assert_eq!(open.text("search", "text"), "ak");
    }

    /// A result that opens empties the field, on a page of rows and on the Areas page, so the
    /// next search is not typed after the old one.
    fn an_opened_result_empties_the_search_field() {
        let open = OpenWindow::open();
        for section in [SectionId::Spacing, SectionId::Session] {
            let entry = tessera_ui::build_search_index(&tessera_i18n::Localizer::with_locale("en"))
                .offered(&open.app().model())
                .entries_for(section)[0]
                .label
                .clone();
            assert!(open.root.set_text("search", "text", &entry));
            support::settle();
            assert!(open.root.emit("search-result-0", "clicked"));
            support::settle();
            assert_eq!(open.text("search", "text"), "", "after {entry:?} of {section:?}");
        }
    }

    /// The two grey paragraphs of an empty answer read at WCAG AA over the popup that holds
    /// them, in the light and in the dark appearance the theme publishes.
    fn an_empty_search_reads_at_aa_contrast_in_both_schemes() {
        let open = OpenWindow::open();
        for scheme in Scheme::BOTH {
            let _theme = scheme.pin();
            assert!(open.root.set_text("search", "text", "zzzzqqqq"));
            support::settle();
            assert_eq!(open.text("no-results", "visible"), "true");
            for label in ["no-results", "no-results-hint"] {
                scheme.assert_readable(&open, label, "search-popup", "background.color");
            }
            assert!(open.root.set_text("search", "text", ""));
            support::settle();
        }
    }

    /// The section an answer names reads at WCAG AA over the row that holds it, in both
    /// appearances, and takes the selection ink once the row is the selected one.
    fn a_search_answer_names_its_section_at_aa_contrast_in_both_schemes() {
        let open = OpenWindow::open();
        for scheme in Scheme::BOTH {
            let _accent = crate::support::fixtures::PinnedAccent::new((0x3d, 0xae, 0xe9));
            let _theme = scheme.pin();
            assert!(open.root.set_text("search", "text", "layout"));
            support::settle();
            assert!(open.app().search("layout").len() > 1, "two answers to compare");
            let plain = open.text("search-result-0-section", "color");
            for answer in ["search-result-0", "search-result-1"] {
                assert_eq!(open.text(answer, "highlighted"), "false");
                scheme.assert_readable(
                    &open,
                    &format!("{answer}-section"),
                    answer,
                    "background.color",
                );
            }
            assert!(open.root.set_text("search-results", "currentIndex", "0"));
            support::settle();
            assert_eq!(open.text("search-result-0", "highlighted"), "true");
            assert_eq!(open.text("search-result-0-section", "color"),
                open.text("search-result-0", "palette.highlightedText"),
                "{scheme:?}: the selected section does not use the theme ink");
            assert_ne!(
                open.text("search-result-0-section", "color"),
                plain,
                "{scheme:?}: the section did not change with the selection"
            );
            assert!(open.root.set_text("search", "text", ""));
            support::settle();
        }
    }

    /// The caption over the selector of the compact window reads at WCAG AA over the band that
    /// holds it, in both appearances: the band follows the View colour of the theme in force.
    fn the_compact_caption_reads_at_aa_contrast_over_its_band() {
        let open = OpenWindow::open();
        assert!(open.root.set_text("preferences", "compactWidth", "2000"));
        for scheme in Scheme::BOTH {
            let _theme = scheme.pin();
            assert_eq!(open.text("section-label", "visible"), "true");
            scheme.assert_readable(&open, "section-label", "section-band", "color");
        }
    }
}
