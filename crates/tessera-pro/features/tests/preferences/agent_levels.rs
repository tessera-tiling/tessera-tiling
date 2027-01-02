// SPDX-License-Identifier: Elastic-2.0
//! The width of the permission levels of the AI agents page, with the words of every language.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_pro::preferences::agents_state::AgentsPageState;
use tessera_settings::McpMode;
use tessera_ui::toolkit::component::{Look, NodeKind, Tree};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Direction, Frame, Size, SizeRule, TranslationTable, Viewport, segments_share_line, solve,
};
use tessera_ui::toolkit::names::Measure;
use tessera_ui_test_support::test_support::TestTable;

use super::agents::model;

fn tree(locale: &str) -> Tree {
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let model = model(locale, McpMode::ReadOnly, &["list_windows"]);
    AgentsPageState::new(content, Rc::new(move || model.clone()))
        .expect("the page builds")
        .tree()
        .clone()
}

/// The width the word of a level takes: an average character of the body font for each letter,
/// and the padding of its segment.
fn word_width(text: &str) -> u32 {
    let letters = u32::try_from(text.chars().count()).expect("a short word");
    letters * TestTable.metric(Measure::CharPx) + 2 * DrawnValues::DEFAULT.chip.padding_inline
}

fn frames(tree: &Tree, locale: &str, width: u32) -> Vec<Frame> {
    let localizer = Localizer::with_locale(locale);
    solve(
        tree,
        &TestTable,
        Viewport {
            size: Size {
                width,
                height: 4000,
            },
            compact: width == 430,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |node, room| Size {
            width: match (node.kind, &node.text) {
                (NodeKind::Chip, Some(text)) => word_width(&text.resolve(&localizer)).min(room),
                _ => room.min(84),
            },
            height: 24,
        },
    )
}

#[test]
fn the_levels_declare_their_least_width_and_share_the_compact_line() {
    let tree = tree("en");
    let groups: Vec<_> = tree
        .nodes()
        .filter(|node| node.look == Look::Levels)
        .collect();
    assert_eq!(groups.len(), 4);
    for group in groups {
        assert!(segments_share_line(&group.layout, group.look, true));
        assert!(!segments_share_line(&group.layout, group.look, false));
        for chip in &group.children {
            assert_eq!(
                chip.layout.size,
                SizeRule::AtLeast(Measure::LevelMinWidth),
                "{}",
                chip.id
            );
        }
    }
}

#[test]
fn the_words_of_every_language_fit_their_equal_part_of_a_narrow_line() {
    let locales = tessera_i18n::shipped_locales();
    assert_eq!(locales.len(), 10);
    for locale in locales {
        let localizer = Localizer::with_locale(locale);
        let tree = tree(locale);
        let frames = frames(&tree, locale, 430);
        for group in tree.nodes().filter(|node| node.look == Look::Levels) {
            let parts: Vec<_> = group
                .children
                .iter()
                .map(|chip| {
                    let frame = frames
                        .iter()
                        .find(|frame| frame.id == chip.id)
                        .expect("a level has its frame");
                    let text = chip.text.as_ref().expect("a level has a word");
                    let text = text.resolve(&localizer);
                    assert!(
                        frame.rect.width >= word_width(&text),
                        "{locale}: {text:?} in {} px",
                        frame.rect.width
                    );
                    frame.rect
                })
                .collect();
            assert!(
                parts.iter().all(|part| part.y == parts[0].y),
                "{locale}: the levels stand on one line: {parts:?}"
            );
            assert!(
                parts
                    .iter()
                    .all(|part| part.width.abs_diff(parts[0].width) <= 2),
                "{locale}: the levels are equal parts: {parts:?}"
            );
        }
    }
}
