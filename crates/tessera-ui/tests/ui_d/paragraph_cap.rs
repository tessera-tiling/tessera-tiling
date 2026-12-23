// SPDX-License-Identifier: GPL-3.0-or-later
//! The paragraphs of a card (note, information line, feedback line) stop growing at the
//! paragraph width, so the cards of a wrapping row, as the Layouts gallery has them, share one
//! line of the page instead of the last one wrapping.

use tessera_ui::preferences::pages::cards::{card, card_id};
use tessera_ui::toolkit::component::{NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Axis, Direction, Frame, LayoutSpec, Size, SizeRule, TranslationTable, Viewport, solve,
};
use tessera_ui::toolkit::names::{ControlSize, Measure, Spacing, Text};
use tessera_ui_test_support::test_support::TestTable;
const PAGE_WIDTH: u32 = 900;
const TABLE: Capped = Capped(TestTable);
/// The paragraph width the test needs: the product leaves it open, and every natural line is
/// longer than this one.
const CAP: u32 = 200;

/// The reference table with the paragraph cap this test is about.
struct Capped(TestTable);

impl TranslationTable for Capped {
    fn spacing(&self, name: Spacing) -> u32 {
        self.0.spacing(name)
    }

    fn control_size(&self, name: ControlSize) -> u32 {
        self.0.control_size(name)
    }

    fn text(&self, name: Text) -> u32 {
        self.0.text(name)
    }

    fn metric(&self, name: Measure) -> u32 {
        match name {
            Measure::ParagraphMaxWidth => CAP,
            _ => self.0.metric(name),
        }
    }

    fn rule_row_step(&self) -> u32 {
        self.metric(tessera_ui::toolkit::names::Measure::RuleRowMinHeight)
            + self.metric(tessera_ui::toolkit::names::Measure::Hairline)
    }
    fn one_control(&self, _look: tessera_ui::toolkit::component::Look) -> bool {
        false
    }
    fn row_cards(&self) -> bool {
        false
    }
    fn page_head_in_list(&self) -> bool {
        true
    }
    fn shell_frame(&self, role: tessera_ui::toolkit::layout::ShellFrame) -> u32 {
        match role {
            tessera_ui::toolkit::layout::ShellFrame::PageBlock => 22,
            tessera_ui::toolkit::layout::ShellFrame::TreeGap => {
                self.spacing(tessera_ui::toolkit::names::Spacing::Tight)
            }
            tessera_ui::toolkit::layout::ShellFrame::SelectorMargin
            | tessera_ui::toolkit::layout::ShellFrame::SelectorHeight => 0,
        }
    }
}
/// What the three paragraphs measure on one line: together, more than the page.
const NATURAL: [u32; 3] = [375, 268, 264];

fn paragraph_width() -> u32 {
    TABLE.metric(Measure::ParagraphMaxWidth)
}

fn gap() -> u32 {
    TABLE.spacing(Spacing::Related)
}

fn line_height() -> u32 {
    TABLE.text(Text::Body)
}

fn gallery() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
        .child("gallery")
}

fn gallery_cards() -> Tree {
    let gallery = gallery();
    let cards = NATURAL.iter().enumerate().map(|(place, _)| {
        let key = format!("card{place}");
        let node = card(
            &gallery,
            &key,
            TextRef::new(tessera_i18n::ids::UI_AREAS_AREA),
            TextRef::new(tessera_i18n::ids::UI_AREAS_SEARCH),
            [TextRef::new(tessera_i18n::ids::UI_ABOUT_UNKNOWN)],
            [],
        );
        // The gallery wraps: a card is never narrower than a card of any page.
        let layout = LayoutSpec {
            size: SizeRule::AtLeast(Measure::CardMinWidth),
            ..node.layout
        };
        node.with_layout(layout)
    });
    let group = TreeNode::new(gallery.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            gap: Some(Spacing::Related),
            wrap: true,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(cards);
    let page = TreeNode::new(
        NodeId::root(Surface::Preferences)
            .child("window")
            .child("content"),
        NodeKind::Page,
    )
    .with_child(group);
    let root = TreeNode::new(
        NodeId::root(Surface::Preferences).child("window"),
        NodeKind::Window,
    )
    .with_child(page);
    Tree::new(root).expect("the ids are unique and nested")
}

/// A line of a card is as wide as its place says it measures, up to the room it is given.
fn frames(tree: &Tree) -> Vec<Frame> {
    let viewport = Viewport {
        size: Size {
            width: PAGE_WIDTH,
            height: 600,
        },
        compact: false,
    };
    solve(
        tree,
        &TABLE,
        viewport,
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |node, limit| {
            let text = node.text.as_ref().map_or("", |text| text.id.as_str());
            let place = text
                .chars()
                .last()
                .and_then(|digit| digit.to_digit(10))
                .map_or(0, |digit| digit as usize);
            Size {
                width: NATURAL[place].min(limit),
                height: line_height(),
            }
        },
    )
}

fn frame<'a>(frames: &'a [Frame], id: &NodeId) -> &'a Frame {
    frames
        .iter()
        .find(|frame| &frame.id == id)
        .unwrap_or_else(|| panic!("{id} has a frame"))
}

#[test]
fn the_paragraphs_of_a_card_stop_at_the_paragraph_width() {
    let frames = frames(&gallery_cards());
    let paragraph = paragraph_width();
    for (place, natural) in NATURAL.iter().enumerate() {
        let card = card_id(&gallery(), &format!("card{place}"));
        assert!(*natural > paragraph, "the paragraph is longer than the cap");
        for child in ["title", "line"] {
            let id = if child == "title" {
                card.child("title")
            } else {
                card.keyed("line", "0")
            };
            let width = frame(&frames, &id).rect.width;
            assert!(
                width <= paragraph,
                "{id} is {width} wide, the cap is {paragraph}"
            );
        }
    }
}

#[test]
fn the_cards_of_the_gallery_share_one_line_of_the_page() {
    assert!(
        NATURAL.iter().sum::<u32>() + 2 * gap() > PAGE_WIDTH,
        "without the cap the third card would wrap"
    );
    let frames = frames(&gallery_cards());
    let tops: Vec<u32> = (0..NATURAL.len())
        .map(|place| {
            frame(&frames, &card_id(&gallery(), &format!("card{place}")))
                .rect
                .y
        })
        .collect();
    assert_eq!(tops[0], tops[1]);
    assert_eq!(tops[1], tops[2]);
}
