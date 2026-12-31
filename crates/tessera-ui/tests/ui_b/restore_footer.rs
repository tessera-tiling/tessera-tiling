// SPDX-License-Identifier: GPL-3.0-or-later
//! The foot of a settings page: the help and the button that restores the page stand together
//! under a line, on one line while the help keeps its least width beside the button, and one under
//! the other when it does not.

use std::rc::Rc;

use rstest::rstest;
use tessera_i18n::Localizer;
use tessera_ui::SectionId;
use tessera_ui::accent::{AccentPart, AccentUptake};
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::pages::page_set::PageSet;
use tessera_ui::preferences::window_controller::{
    WindowController, WindowInput, restore_button, restore_foot, restore_help,
};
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
const BUTTON: u32 = 140;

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

/// The page of `section` in the language of `words`, with its foot under one block of text.
fn page(section: SectionId, words: &Rc<Localizer>) -> Tree {
    let model = PreferencesModel::new(words);
    let root = NodeId::root(Surface::Preferences).child("window");
    let content = root.child("content");
    let session = WindowSession::new(
        Rc::clone(words),
        Rc::new(|_| Ok(())),
        Rc::new(move || model.clone()),
        NoticesState::new(root.clone(), content.clone(), true, false),
    );
    let mut window = WindowController::sharing(
        session.shared_notices(),
        SessionTerms::default(),
        Rc::clone(words),
    )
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

/// The places of the block, the foot, the help and the button of `tree`, whose text is as wide as
/// `text` says of a node.
fn solved(tree: &Tree, width: u32, compact: bool, text: impl Fn(&TreeNode) -> u32) -> [Rect; 4] {
    let viewport = Viewport {
        size: Size { width, height: 900 },
        compact,
    };
    let frames = solve(
        tree,
        &TABLE,
        viewport,
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |node, limit| match node.kind {
            NodeKind::Note => Size {
                width: text(node).min(limit),
                height: LINE * text(node).div_ceil(limit.max(1)),
            },
            NodeKind::Button => Size {
                width: text(node),
                height: 32,
            },
            _ => Size {
                width: 80.min(limit),
                height: LINE,
            },
        },
    );
    let page = &tree.root().id;
    [
        page.child("block"),
        restore_foot(page),
        restore_help(page),
        restore_button(page),
    ]
    .map(|id| {
        let frame = frames.iter().find(|frame| frame.id == id);
        frame.expect("the node has a place").rect
    })
}

/// [`solved`] with `help` px of help and a button of [`BUTTON`] px.
fn places(section: SectionId, width: u32, compact: bool, help: u32) -> [Rect; 4] {
    let tree = page(section, &Rc::new(Localizer::with_locale("en")));
    solved(&tree, width, compact, |node| match node.kind {
        NodeKind::Note => help,
        _ => BUTTON,
    })
}

/// The gap between the parts of the foot, on its line and between its lines.
fn gap(compact: bool) -> u32 {
    TABLE.spacing(if compact {
        Spacing::RowCompact
    } else {
        Spacing::Row
    })
}

/// The help starts the line, the button ends it, and the foot holds all lines of the help.
fn assert_one_line([_, foot, help, button]: [Rect; 4], compact: bool) {
    assert_eq!(help.x, foot.x);
    assert_eq!(button.x + button.width, foot.x + foot.width);
    assert_eq!(help.x + help.width + gap(compact), button.x);
    let middle = |rect: Rect| rect.y + rect.height / 2;
    assert!(
        middle(help).abs_diff(middle(button)) <= 1,
        "{help:?} {button:?}"
    );
    assert_eq!(foot.height, help.height.max(button.height));
}

/// The button stands under the whole help, at its start.
fn assert_stacked([_, foot, help, button]: [Rect; 4], compact: bool) {
    assert_eq!((help.x, button.x), (foot.x, foot.x));
    assert_eq!(help.width, foot.width);
    assert_eq!(help.y + help.height + gap(compact), button.y);
    assert_eq!(button.y + button.height, foot.y + foot.height);
}

#[rstest]
fn the_foot_stacks_only_when_the_help_has_less_than_its_least_width_beside_the_button(
    #[values(SectionId::Application, SectionId::Rules, SectionId::Session)] section: SectionId,
    #[values(false, true)] compact: bool,
    #[values(100, 300, 1500)] help: u32,
) {
    let outside = 1000 - places(section, 1000, compact, help)[1].width;
    let fits = outside + TABLE.metric(Measure::FootHelpMinWidth) + gap(compact) + BUTTON;

    assert_one_line(places(section, fits, compact, help), compact);
    assert_stacked(places(section, fits - 1, compact, help), compact);
}

#[rstest]
fn the_foot_holds_the_text_of_every_language(
    #[values(SectionId::Application, SectionId::Rules)] section: SectionId,
    #[values("en", "de", "fr", "ru", "ja")] locale: &str,
    #[values((760, false), (430, true))] (width, compact): (u32, bool),
) {
    let words = Rc::new(Localizer::with_locale(locale));
    let tree = page(section, &words);
    let text = |node: &TreeNode| {
        let text = node.text.as_ref().expect("a part of the foot has a text");
        let chars = text.resolve(&words).chars().count();
        TABLE.metric(Measure::CharPx) * u32::try_from(chars).expect("a short text")
    };
    let all = solved(&tree, width, compact, text);
    let [_, foot, _, button] = all;

    assert!(foot.x + foot.width <= width, "{foot:?}");
    let least = TABLE.metric(Measure::FootHelpMinWidth) + gap(compact);
    if least + button.width <= foot.width {
        assert_one_line(all, compact);
    } else {
        assert!(compact, "{locale}: the wide foot is one line");
        assert_stacked(all, compact);
    }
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
