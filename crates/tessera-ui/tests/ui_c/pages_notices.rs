// SPDX-License-Identifier: GPL-3.0-or-later
//! The notices of the Preferences window, declared once: a toast and a banner each carry an
//! explicit level, their text and an optional action; the failure band is a banner.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::preferences::pages::notices::{
    Failure, TOAST_ACTION_LIFETIME, TOAST_LIFETIME, banner, failure_band, lifetime, titled, toast,
};
use tessera_ui::toolkit::component::{Level, Look, NodeKind, Symbol, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Anchor, Axis, Direction, EdgeGap, Frame, Rect, Size, SizeRule, TranslationTable, Viewport,
    Weight, solve,
};
use tessera_ui::toolkit::names::{Color, Measure, Spacing, Text};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_test_support::test_support::{Call, RecordingFactory, TestTable as Table};

const WINDOW_WIDTH: u32 = 700;
const WINDOW_HEIGHT: u32 = 500;
const BUTTON: Size = Size {
    width: 96,
    height: 28,
};

fn window() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

fn content() -> NodeId {
    window().child("content")
}

fn text(id: tessera_i18n::Message) -> TextRef {
    TextRef::new(id)
}

fn two_lines() -> [TextRef; 2] {
    [
        text(tessera_i18n::ids::UI_FEEDBACK_NOT_SAVED),
        text(tessera_i18n::ids::UI_FEEDBACK_NOT_SAVED_DETAIL_HINT),
    ]
}

fn outline(node: &TreeNode, depth: usize, out: &mut String) {
    let text = node.text.as_ref().map_or("", |text| text.id.as_str());
    write!(
        out,
        "{}{} {:?} {:?} {:?} {text}",
        "  ".repeat(depth),
        node.id,
        node.kind,
        node.role,
        node.level
    )
    .unwrap();
    if let Some(anchor) = node.layout.anchor {
        write!(out, " anchor={anchor:?}").unwrap();
    }
    if let Some(lead) = node.layout.lead {
        write!(out, " lead={lead:?}").unwrap();
    }
    if node.layout.weight != Weight::Regular {
        write!(out, " weight={:?}", node.layout.weight).unwrap();
    }
    if node.look != Look::Plain {
        write!(out, " look={:?}", node.look).unwrap();
    }
    out.push('\n');
    for child in &node.children {
        outline(child, depth + 1, out);
    }
}

fn outlined(nodes: &[TreeNode]) -> String {
    let mut out = String::new();
    for node in nodes {
        outline(node, 0, &mut out);
    }
    out
}

/// A window with a content page that holds `in_page` and the overlays `on_window`.
fn tree_of(in_page: impl IntoIterator<Item = TreeNode>, on_window: Vec<TreeNode>) -> Tree {
    let page = TreeNode::new(content(), NodeKind::Page).with_children(in_page);
    let root = TreeNode::new(window(), NodeKind::Window)
        .with_child(page)
        .with_children(on_window);
    Tree::new(root).expect("the ids are unique and nested")
}

fn frames_of(tree: &Tree) -> Vec<Frame> {
    let viewport = Viewport {
        size: Size {
            width: WINDOW_WIDTH,
            height: WINDOW_HEIGHT,
        },
        compact: false,
    };
    solve(
        tree,
        &Table,
        viewport,
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |node, limit| {
            let (width, height) = if node.kind == NodeKind::Button {
                (BUTTON.width, BUTTON.height)
            } else {
                (160, Table.text(Text::Body))
            };
            Size {
                width: width.min(limit),
                height,
            }
        },
    )
}

fn rect_of(frames: &[Frame], id: &NodeId) -> Rect {
    frames
        .iter()
        .find(|frame| &frame.id == id)
        .unwrap_or_else(|| panic!("{id} has a frame"))
        .rect
}

#[test]
fn the_toast_golden_covers_both_levels_with_and_without_an_action() {
    let nodes = [
        toast(
            &window(),
            "tiling",
            Level::Info,
            text(tessera_i18n::ids::UI_TOAST_TILING_ON),
            None,
        ),
        toast(
            &window(),
            "undo",
            Level::Info,
            text(tessera_i18n::ids::UI_TOAST_TILING_OFF),
            Some(text(tessera_i18n::ids::UI_TOAST_UNDO)),
        ),
        toast(
            &window(),
            "not-saved",
            Level::Failure,
            text(tessera_i18n::ids::UI_FEEDBACK_NOT_SAVED_TOAST),
            Some(text(tessera_i18n::ids::UI_FEEDBACK_RETRY)),
        ),
    ];
    insta::assert_snapshot!("toast", outlined(&nodes));
}

#[test]
fn the_banner_golden_covers_both_levels_and_the_failure_band() {
    let failure = Failure {
        title: None,
        lines: two_lines().to_vec(),
        retry: text(tessera_i18n::ids::UI_FEEDBACK_RETRY),
    };
    let nodes = [
        banner(
            &content(),
            "info",
            Level::Info,
            [text(tessera_i18n::ids::UI_FEEDBACK_RETRY_SAVED)],
            None,
        ),
        banner(
            &content(),
            "failed",
            Level::Failure,
            two_lines(),
            Some(text(tessera_i18n::ids::UI_FEEDBACK_RETRY)),
        ),
        failure_band(&content(), &failure),
        failure_band(
            &content(),
            &Failure {
                title: Some(text(tessera_i18n::ids::UI_FEEDBACK_NOT_SAVED)),
                lines: vec![text(tessera_i18n::ids::UI_FEEDBACK_NOT_SAVED_DETAIL_HINT)],
                retry: text(tessera_i18n::ids::UI_FEEDBACK_RETRY),
            },
        ),
    ];
    insta::assert_snapshot!("banner", outlined(&nodes));
}

#[test]
fn a_node_is_information_unless_the_builder_says_failure() {
    let plain = TreeNode::new(content().child("note"), NodeKind::Note);

    assert_eq!(plain.level, Level::Info);
    assert_eq!(plain.with_level(Level::Failure).level, Level::Failure);
}

#[test]
fn the_failure_band_is_a_failure_banner_with_its_lines_in_a_text_and_the_retry_last() {
    let failure = Failure {
        title: None,
        lines: two_lines().to_vec(),
        retry: text(tessera_i18n::ids::UI_FEEDBACK_RETRY),
    };

    let band = failure_band(&content(), &failure);

    assert_eq!((band.kind, band.level), (NodeKind::Banner, Level::Failure));
    let kinds: Vec<NodeKind> = band.children.iter().map(|child| child.kind).collect();
    assert_eq!(kinds, [NodeKind::Group, NodeKind::Button]);
    assert_eq!(band.children[1].id, band.id.child("action"));
    let lines: Vec<NodeId> = band.children[0]
        .children
        .iter()
        .map(|line| line.id.clone())
        .collect();
    assert_eq!(
        lines,
        [
            band.id.child("text").keyed("line", "0"),
            band.id.child("text").keyed("line", "1"),
        ],
        "one note per line"
    );
}

#[test]
fn failure_details_fill_the_available_text_column() {
    let band = failure_band(
        &content(),
        &Failure {
            title: Some(text(tessera_i18n::ids::UI_FEEDBACK_NOT_SAVED)),
            lines: vec![text(tessera_i18n::ids::UI_FEEDBACK_NOT_SAVED_DETAIL_HINT)],
            retry: text(tessera_i18n::ids::UI_FEEDBACK_RETRY),
        },
    );
    assert_eq!(band.children[0].children[1].layout.size, SizeRule::Fill);
}

#[test]
fn a_banner_is_a_row_of_its_glyph_its_text_and_its_action_like_the_failure_band() {
    let banner = banner(
        &content(),
        "failed",
        Level::Failure,
        two_lines(),
        Some(text(tessera_i18n::ids::UI_FEEDBACK_RETRY)),
    );
    let band = failure_band(
        &content(),
        &Failure {
            title: None,
            lines: two_lines().to_vec(),
            retry: text(tessera_i18n::ids::UI_FEEDBACK_RETRY),
        },
    );

    // `.banner`: the glyph beside a column of lines that fills the row, then the action.
    assert_eq!(banner.symbol, Some(Symbol::Level(Level::Failure)));
    assert_eq!(banner.layout.axis, Axis::Horizontal);
    assert_eq!(
        (banner.layout.axis, banner.layout.align, banner.layout.gap),
        (band.layout.axis, band.layout.align, band.layout.gap)
    );
    let kinds: Vec<NodeKind> = banner.children.iter().map(|child| child.kind).collect();
    assert_eq!(kinds, [NodeKind::Group, NodeKind::Button]);
    assert_eq!(banner.children[0].layout, band.children[0].layout);
    assert_eq!(banner.children[0].layout.size, SizeRule::Fill);
    let lines: Vec<NodeId> = banner.children[0]
        .children
        .iter()
        .map(|line| line.id.clone())
        .collect();
    assert_eq!(
        lines,
        [
            banner.id.child("text").keyed("line", "0"),
            banner.id.child("text").keyed("line", "1"),
        ]
    );
}

#[test]
fn only_the_lines_under_the_title_of_a_band_are_muted() {
    let failure = Failure {
        title: Some(text(tessera_i18n::ids::UI_FEEDBACK_NOT_SAVED)),
        lines: two_lines().to_vec(),
        retry: text(tessera_i18n::ids::UI_FEEDBACK_RETRY),
    };

    let band = failure_band(&content(), &failure);
    assert_eq!(band.children[0].children[0].level, Level::Info);
    assert_eq!(band.children[0].children[0].layout.weight, Weight::Semibold);
    assert!(!band.children[1].prominent);

    // `.banner p` is muted; `.banner strong` is not.
    let inks: Vec<Option<Color>> = band.children[0]
        .children
        .iter()
        .map(|line| line.look.ink())
        .collect();
    assert_eq!(
        inks,
        [None, Some(Color::SecondaryText), Some(Color::SecondaryText)]
    );
    let plain = banner(&content(), "plain", Level::Failure, two_lines(), None);
    assert!(
        plain.children[0]
            .children
            .iter()
            .all(|line| line.look.ink().is_none())
    );
}

/// `.banner strong` is semibold with a detail under it or alone.
#[test]
fn the_title_of_a_band_is_semibold_with_or_without_details() {
    let [title, detail] = two_lines();
    for lines in [vec![title.clone()], vec![title, detail]] {
        let band = titled(banner(&content(), "titled", Level::Info, lines, None));
        let weights = band.children[0]
            .children
            .iter()
            .map(|line| line.layout.weight);
        let (first, rest): (Vec<_>, Vec<_>) = weights.enumerate().partition(|(at, _)| *at == 0);
        assert_eq!(first, [(0, Weight::Semibold)]);
        assert!(rest.iter().all(|(_, weight)| *weight == Weight::Regular));
    }
}

#[test]
fn a_notice_without_an_action_has_no_button() {
    let toast = toast(
        &window(),
        "plain",
        Level::Info,
        text(tessera_i18n::ids::UI_TOAST_TILING_ON),
        None,
    );
    let banner = banner(
        &content(),
        "plain",
        Level::Info,
        [text(tessera_i18n::ids::UI_FEEDBACK_RETRY_SAVED)],
        None,
    );

    assert!(toast.children.is_empty());
    assert!(
        banner
            .children
            .iter()
            .all(|child| child.kind != NodeKind::Button)
    );
}

#[test]
fn the_toast_floats_over_the_window_and_holds_its_text_and_action_in_a_row() {
    let toast = toast(
        &window(),
        "undo",
        Level::Info,
        text(tessera_i18n::ids::UI_TOAST_TILING_OFF),
        Some(text(tessera_i18n::ids::UI_TOAST_UNDO)),
    );
    let action = toast.children[0].id.clone();
    let tree = tree_of([], vec![toast.clone()]);

    let frames = frames_of(&tree);

    let toast = rect_of(&frames, &toast.id);
    let action = rect_of(&frames, &action);
    assert!(toast.width <= Table.metric(Measure::PopupMaxWidth));
    assert!(toast.x + toast.width <= WINDOW_WIDTH && toast.y + toast.height <= WINDOW_HEIGHT);
    assert!(
        action.x >= toast.x
            && action.x + action.width <= toast.x + toast.width
            && action.y >= toast.y
            && action.y + action.height <= toast.y + toast.height,
        "the action sits inside the toast: {action:?} in {toast:?}"
    );
}

#[test]
fn the_banner_keeps_its_text_and_its_retry_on_one_row_inside_the_content_page() {
    let band = failure_band(
        &content(),
        &Failure {
            title: None,
            lines: two_lines().to_vec(),
            retry: text(tessera_i18n::ids::UI_FEEDBACK_RETRY),
        },
    );
    let ids: Vec<NodeId> = band.children.iter().map(|child| child.id.clone()).collect();
    let tree = tree_of([band.clone()], Vec::new());

    let frames = frames_of(&tree);

    let page = rect_of(&frames, &content());
    let band = rect_of(&frames, &band.id);
    // The band is a failure strip: its margin is outside its frame.
    let margin = tessera_ui::toolkit::drawn::DrawnValues::DEFAULT
        .banner
        .margin;
    let page_pad = Table.spacing(Spacing::Page);
    assert_eq!(
        (band.x, band.width),
        (
            page.x + page_pad + margin,
            page.width - 2 * (page_pad + margin)
        ),
        "the band is as wide as the page inside its padding and its margin"
    );
    let parts: Vec<Rect> = ids.iter().map(|id| rect_of(&frames, id)).collect();
    assert!(
        parts[0].x + parts[0].width <= parts[1].x,
        "the retry stands at the end of the row, after the text: {parts:?}"
    );
    for part in &parts {
        assert!(part.y >= band.y && part.y + part.height <= band.y + band.height);
    }
}

#[test]
fn the_failure_band_declares_its_gap_from_what_is_above_it() {
    let band = failure_band(
        &content(),
        &Failure {
            title: None,
            lines: two_lines().to_vec(),
            retry: text(tessera_i18n::ids::UI_FEEDBACK_RETRY),
        },
    );
    assert_eq!(band.layout.lead, Some(Spacing::BAND_LEAD));
    assert_eq!(Spacing::BAND_LEAD, Spacing::Head);
    let above = TreeNode::new(content().child("description"), NodeKind::Note);
    let tree = tree_of([above.clone(), band.clone()], Vec::new());

    let frames = frames_of(&tree);

    let above = rect_of(&frames, &above.id);
    let band = rect_of(&frames, &band.id);
    let margin = DrawnValues::DEFAULT.banner.margin;
    assert_eq!(
        band.y - margin,
        above.y + above.height + Table.spacing(Spacing::Head),
        "the band stands a head gap under the line above it"
    );
}

#[test]
fn every_notice_text_is_in_every_shipped_catalog() {
    let band = failure_band(
        &content(),
        &Failure {
            title: None,
            lines: two_lines().to_vec(),
            retry: text(tessera_i18n::ids::UI_FEEDBACK_RETRY),
        },
    );
    let toast = toast(
        &window(),
        "undo",
        Level::Info,
        text(tessera_i18n::ids::UI_TOAST_TILING_OFF),
        Some(text(tessera_i18n::ids::UI_TOAST_UNDO)),
    );
    let tree = tree_of([band], vec![toast]);
    let ids: BTreeSet<&str> = tree
        .nodes()
        .filter_map(|node| node.text.as_ref())
        .map(|text| text.id.as_str())
        .collect();
    assert!(ids.contains("ui-feedback-retry") && ids.contains("ui-toast-undo"));

    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for id in &ids {
            let shown = localizer.text(id);
            assert!(
                !shown.is_empty() && shown != *id,
                "{locale} lacks {id}: {shown:?}"
            );
        }
    }
}

#[test]
fn the_notices_realize_one_peer_per_node() {
    let band = failure_band(
        &content(),
        &Failure {
            title: None,
            lines: two_lines().to_vec(),
            retry: text(tessera_i18n::ids::UI_FEEDBACK_RETRY),
        },
    );
    let toast = toast(
        &window(),
        "undo",
        Level::Info,
        text(tessera_i18n::ids::UI_TOAST_TILING_OFF),
        Some(text(tessera_i18n::ids::UI_TOAST_UNDO)),
    );
    let tree = tree_of([band], vec![toast]);
    let mut realizer = Realizer::new(RecordingFactory::default());

    realizer
        .realize(
            &tree,
            &DrawnValues::DEFAULT,
            &Localizer::with_locale("en"),
            Placement::Containers,
        )
        .expect("the notices realize with container placement");

    let created: Vec<(NodeId, NodeKind)> = realizer
        .factory()
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            Call::Create { id, kind, .. } => Some((id, kind)),
            _ => None,
        })
        .collect();
    let declared: Vec<(NodeId, NodeKind)> = tree
        .nodes()
        .map(|node| (node.id.clone(), node.kind))
        .collect();
    assert_eq!(created, declared);
}

#[test]
fn a_toast_uses_core_lifetime_for_each_action_state() {
    let plain = toast(
        &window(),
        "tiling",
        Level::Info,
        text(tessera_i18n::ids::UI_TOAST_TILING_ON),
        None,
    );
    let with_action = toast(
        &window(),
        "undo",
        Level::Info,
        text(tessera_i18n::ids::UI_TOAST_TILING_OFF),
        Some(text(tessera_i18n::ids::UI_TOAST_UNDO)),
    );
    assert_eq!(lifetime(&plain), TOAST_LIFETIME);
    assert_eq!(lifetime(&with_action), TOAST_ACTION_LIFETIME);
}

#[test]
fn a_toast_declares_its_place_at_the_bottom_centre_at_the_drawn_edge_gap() {
    for action in [None, Some(text(tessera_i18n::ids::UI_TOAST_UNDO))] {
        let toast = toast(
            &window(),
            "tiling",
            Level::Info,
            text(tessera_i18n::ids::UI_TOAST_TILING_ON),
            action,
        );
        let Some(Anchor::BottomCenter(gap)) = toast.layout.anchor else {
            panic!(
                "a toast sits at the bottom centre: {:?}",
                toast.layout.anchor
            );
        };
        assert_eq!(gap, EdgeGap::Toast);
        let mut drawn = DrawnValues::DEFAULT;
        assert_eq!(gap.distance(&drawn), drawn.toast.edge_gap);
        drawn.toast.edge_gap += 7;
        assert_eq!(
            gap.distance(&drawn),
            DrawnValues::DEFAULT.toast.edge_gap + 7
        );
    }
}

#[test]
fn a_banner_has_no_place_of_its_own() {
    let banner = banner(&content(), "plain", Level::Info, two_lines(), None);
    assert_eq!(banner.layout.anchor, None);
}

/// A failure band uses shared status-banner draw values.
#[test]
fn the_failure_band_is_a_status_banner_with_the_banner_gap() {
    let failure = Failure {
        title: None,
        lines: two_lines().to_vec(),
        retry: text(tessera_i18n::ids::UI_FEEDBACK_RETRY),
    };
    let band = failure_band(&content(), &failure);
    assert_eq!(band.look, Look::StatusBanner);
    let drawn = DrawnValues::DEFAULT;
    let boxed = drawn.look_box(Look::StatusBanner).expect("a box");
    assert_eq!(
        (boxed.padding_block, boxed.padding_inline),
        (drawn.banner.padding_block, drawn.banner.padding_inline)
    );
    assert_eq!(boxed.gap, Some(drawn.banner_icon_gap));
}

#[test]
fn notices_distinguish_states_from_requests_without_an_accent_button_or_bar() {
    for (level, look) in [
        (Level::Warning, Look::StatusBanner),
        (Level::Failure, Look::StatusBanner),
        (Level::Info, Look::StatusLine),
        (Level::Success, Look::StatusLine),
    ] {
        let node = banner(&content(), "notice", level, two_lines(), None);
        assert_eq!(node.look, look);
        assert_eq!(node.layout.bar, None);
        assert_eq!(node.symbol, Some(Symbol::Level(level)));
        if look == Look::StatusLine {
            assert_eq!(node.layout.pad, None);
            assert!(DrawnValues::DEFAULT.look_box(look).is_none());
        }
    }
}

#[test]
fn notice_ground_and_outline_follow_the_design() {
    use tessera_ui::provider::Design;
    for (design, fill, outline) in [
        (Design::MacOs, 0, 0),
        (Design::Gnome, 0, 0),
        (Design::Kde, 12, 70),
        (Design::Windows, 9, 0),
        (Design::Xfce, 18, 0),
    ] {
        let drawn = DrawnValues::for_design(design);
        assert_eq!(drawn.notice_fill_percent, fill);
        assert_eq!(drawn.notice_outline_percent, outline);
        assert_eq!(drawn.banner.border_width, 1);
        assert_eq!(drawn.banner.radius, drawn.card.radius);
    }
}

#[test]
fn a_save_alert_speaks_once_per_changed_failure() {
    use tessera_ui::toolkit::component::Live;

    let mut realizer = Realizer::new(RecordingFactory::default());
    let localizer = Localizer::with_locale("en");
    let mut draw = |tree: &Tree| {
        realizer
            .realize(
                tree,
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Containers,
            )
            .expect("the page realizes");
        realizer.factory().take_told()
    };
    assert!(draw(&tree_of([], vec![])).is_empty());
    for reason in ["Disk full", "Read only"] {
        let band = failure_band(
            &content(),
            &Failure {
                title: Some(TextRef::verbatim("Save failed".to_owned())),
                lines: vec![TextRef::verbatim(reason.to_owned())],
                retry: text(tessera_i18n::ids::UI_FEEDBACK_RETRY),
            },
        );
        let id = band.id.clone();
        let page = tree_of([band], vec![]);
        let heard = draw(&page);
        assert_eq!(heard.len(), 1, "{heard:?}");
        let (source, words, live) = &heard[0];
        assert_eq!(source, &id);
        assert_eq!(*live, Live::Assertive);
        for part in ["Save failed", reason] {
            assert_eq!(words.matches(part).count(), 1, "{words}");
        }
        assert!(draw(&page).is_empty(), "refresh repeated {reason}");
    }
}
