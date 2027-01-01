// SPDX-License-Identifier: GPL-3.0-or-later
//! The foot of a settings page: the help and the button that restores the page stand together
//! under a line, on one line in the wide form and one under the other in the compact form.

use std::rc::Rc;

use rstest::rstest;
use tessera_i18n::Localizer;
use tessera_ui::SectionId;
use tessera_ui::accent::{AccentPart, AccentUptake};
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::pages::page_set::PageSet;
use tessera_ui::preferences::window_controller::{WindowController, WindowInput};
use tessera_ui::preferences::{PreferencesModel, SessionTerms, WindowSession};
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Direction, Rect, Size, TranslationTable, Viewport, solve};
use tessera_ui::toolkit::names::{Measure, Spacing};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui_tables::qt::QtTable;
use tessera_ui_test_support::assert_eq;

const TABLE: QtTable = QtTable::REFERENCE;
const LINE: u32 = 20;
const BUTTON: Size = Size {
    width: 140,
    height: 32,
};

struct Plain;

impl Profile for Plain {
    type Role = ();
    const FEW_OPTIONS: usize = usize::MAX;

    fn accent_uptake(_: AccentPart) -> AccentUptake {
        AccentUptake::SystemAccent
    }

    fn role(_: NodeKind) {}

    fn sidebar_role() {}
}

/// The page of `section` with its foot under one block of text.
fn page(section: SectionId) -> Tree {
    let words = Rc::new(Localizer::with_locale("en"));
    let model = PreferencesModel::new(&words);
    let root = NodeId::root(Surface::Preferences).child("window");
    let content = root.child("content");
    let session = WindowSession::new(
        Rc::clone(&words),
        Rc::new(|_| Ok(())),
        Rc::new(move || model.clone()),
        NoticesState::new(root.clone(), content.clone(), true, false),
    );
    let mut window =
        WindowController::sharing(session.shared_notices(), SessionTerms::default(), words)
            .with_pages(Box::new(PageSet::<Plain>::new(session, root, content)));
    window.handle(WindowInput::Open { page: None }, &mut Vec::new());
    window.handle(WindowInput::SectionPicked(section), &mut Vec::new());
    let mut page = window
        .finished_page()
        .expect("the page is open")
        .root()
        .clone();
    let foot = page.children.pop().expect("the page has a foot");
    let block = TreeNode::new(page.id.child("block"), NodeKind::Info);
    page.children = vec![block, foot];
    Tree::new(page).expect("the ids are unique")
}

/// The places of the block, the foot, the help and the button, with `text` px of help.
fn places(section: SectionId, width: u32, compact: bool, text: u32) -> [Rect; 4] {
    let tree = page(section);
    let viewport = Viewport {
        size: Size { width, height: 900 },
        compact,
    };
    let frames = solve(
        &tree,
        &TABLE,
        viewport,
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |node, limit| match node.kind {
            NodeKind::Note => Size {
                width: text.min(limit),
                height: LINE * text.div_ceil(limit.max(1)),
            },
            NodeKind::Button => BUTTON,
            _ => Size {
                width: 80.min(limit),
                height: LINE,
            },
        },
    );
    let [block, foot] = &tree.root().children[..] else {
        panic!("a block and the foot");
    };
    let [help, button] = &foot.children[..] else {
        panic!("the foot holds the help and the button");
    };
    assert_eq!(help.id.name(), Some("restore-help"));
    assert_eq!(button.id.name(), Some("restore-page"));
    [block, foot, help, button].map(|node| {
        let frame = frames.iter().find(|frame| frame.id == node.id);
        frame.expect("the node has a place").rect
    })
}

#[rstest]
fn the_wide_foot_is_one_line_with_the_button_at_its_end(
    #[values(SectionId::Application, SectionId::Rules, SectionId::Session)] section: SectionId,
    #[values(300, 1500)] text: u32,
) {
    let [_, foot, help, button] = places(section, 860, false, text);

    assert_eq!(help.x, foot.x);
    assert_eq!(button.x + button.width, foot.x + foot.width);
    assert_eq!(
        help.x + help.width + TABLE.spacing(Spacing::Row),
        button.x,
        "the help takes the room the button leaves"
    );
    let middle = |rect: Rect| rect.y + rect.height / 2;
    assert!(
        middle(help).abs_diff(middle(button)) <= 1,
        "{help:?} {button:?}"
    );
    assert!(foot.x + foot.width <= 860);
}

#[rstest]
fn the_compact_foot_puts_the_button_under_the_help(
    #[values(SectionId::Application, SectionId::Rules, SectionId::Session)] section: SectionId,
    #[values(300, 1500)] text: u32,
) {
    let [_, foot, help, button] = places(section, 430, true, text);

    assert_eq!((help.x, button.x), (foot.x, foot.x));
    assert_eq!(
        help.y + help.height + TABLE.spacing(Spacing::RowCompact),
        button.y
    );
    assert_eq!(button.width, BUTTON.width);
    assert_eq!(button.y + button.height, foot.y + foot.height);
    assert!(foot.x + foot.width <= 430);
}

#[rstest]
#[case::wide(860, false)]
#[case::compact(430, true)]
fn the_foot_keeps_the_room_of_the_line_above_it(
    #[values(SectionId::Application, SectionId::Session)] section: SectionId,
    #[case] width: u32,
    #[case] compact: bool,
) {
    let [block, foot, ..] = places(section, width, compact, 300);

    let line = TABLE.metric(Measure::Hairline) + TABLE.spacing(Spacing::FilterRow);
    assert_eq!(
        foot.y - (block.y + block.height),
        TABLE.spacing(Spacing::Section) + line
    );
}
