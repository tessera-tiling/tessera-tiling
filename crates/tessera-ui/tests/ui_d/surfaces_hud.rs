// SPDX-License-Identifier: GPL-3.0-or-later
//! The HUD declared once as a tree, from the notice it announces: the preview of the layout
//! (only a layout card has one), then the title and, when there is one, the detail line, each a
//! catalog text with its arguments; the root carries the line a screen reader speaks. The tree
//! holds no size and no colour; those are `DrawnValues.hud`.

use std::fmt::Write as _;
use tessera_core::layout::LayoutId;
use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::hud::texts;
use tessera_ui::hud::{HudMessage, HudNotice};
use tessera_ui::preview::tiles::hud_tiles;
use tessera_ui::toolkit::component::{NodeKind, Role, TextArg, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::hud::{HudParts, hud};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Direction, Frame, Rect, Size, Viewport, solve};
use tessera_ui::toolkit::names::DrawnText;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_test_support::test_support::{Call, RecordingFactory};

const VIEWPORT: Size = Size {
    width: 360,
    height: 120,
};
const THUMBNAIL: Size = Size {
    width: 86,
    height: 54,
};
const LINE: Size = Size {
    width: 160,
    height: tessera_ui::toolkit::design_values::DesignValues::text(
        tessera_ui::toolkit::names::Text::Body,
    ),
};
const TIGHT: u32 = tessera_ui::toolkit::design_values::DesignValues::spacing(
    tessera_ui::toolkit::names::Spacing::Tight,
);

use tessera_ui_test_support::test_support::TestTable as Table;

fn english() -> Localizer {
    Localizer::with_locale("en")
}

/// The layout card of a grid layout on `DP-1` with three windows.
fn card(localizer: &Localizer) -> HudNotice {
    HudNotice::layout_card(LayoutId::Grid, Some("DP-1"), Some(3), localizer)
}

fn node<'a>(tree: &'a Tree, id: &str) -> &'a TreeNode {
    tree.nodes()
        .find(|node| node.id.to_string() == id)
        .unwrap_or_else(|| panic!("{id} is in the tree"))
}

fn outline(node: &TreeNode, depth: usize, out: &mut String) {
    write!(
        out,
        "{}{} {:?} {:?}",
        "  ".repeat(depth),
        node.id,
        node.kind,
        node.role
    )
    .unwrap();
    if let Some(text) = &node.text {
        write!(out, " {}", text.id).unwrap();
        for (name, value) in &text.args {
            match value {
                TextArg::Count(count) => write!(out, " {name}={count}"),
                TextArg::Data(data) => write!(out, " {name}={data:?}"),
                TextArg::Shortcut(data) => write!(out, " {name}={data:?}"),
                TextArg::Text(inner) => write!(out, " {name}=<{}>", inner.id),
                TextArg::Lines(lines) => write!(
                    out,
                    " {name}=<{}>",
                    lines
                        .iter()
                        .map(|line| line.id.clone())
                        .collect::<Vec<_>>()
                        .join("|")
                ),
            }
            .unwrap();
        }
    }
    out.push('\n');
    for child in &node.children {
        outline(child, depth + 1, out);
    }
}

fn outlined(trees: &[(&str, Tree)]) -> String {
    let mut out = String::new();
    for (name, tree) in trees {
        writeln!(out, "# {name}").unwrap();
        outline(tree.root(), 0, &mut out);
    }
    out
}

fn frames_of(tree: &Tree, compact: bool) -> Vec<Frame> {
    let viewport = Viewport {
        size: VIEWPORT,
        compact,
    };
    solve(
        tree,
        &Table,
        viewport,
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |node, limit| {
            let size = if node.kind == NodeKind::Preview {
                THUMBNAIL
            } else {
                LINE
            };
            Size {
                width: size.width.min(limit),
                height: size.height,
            }
        },
    )
}

fn framed(frames: &[Frame]) -> String {
    let mut out = String::new();
    for frame in frames {
        writeln!(out, "{}", frame.id).unwrap();
    }
    out
}

fn rect_of(frames: &[Frame], id: &str) -> Rect {
    frames
        .iter()
        .find(|frame| frame.id.to_string() == id)
        .unwrap_or_else(|| panic!("{id} has a frame"))
        .rect
}

#[test]
fn the_hud_golden_covers_a_card_with_its_detail_without_one_and_without_a_count() {
    let en = english();
    let named = hud(&card(&en));
    let place_only = hud(&HudNotice::layout_card(
        LayoutId::Bsp,
        Some("Work"),
        None,
        &en,
    ));
    let count_only = hud(&HudNotice::layout_card(LayoutId::Bsp, None, Some(5), &en));
    let bare = hud(&HudNotice::layout_card(LayoutId::Tall, None, None, &en));
    let message = hud(&HudNotice::new(
        HudMessage::GeometryRejected {
            layout: LayoutId::Grid,
        },
        &en,
    ));
    insta::assert_snapshot!(
        "hud",
        outlined(&[
            ("card", named),
            ("place only", place_only),
            ("count only", count_only),
            ("bare", bare),
            ("message naming a layout", message),
        ])
    );
}

#[test]
fn a_plain_notice_has_its_own_golden() {
    let plain = hud(&HudNotice::from("Could not save the rule".to_owned()));
    let permission = hud(&HudNotice::new(HudMessage::PermissionRevoked, &english()));
    insta::assert_snapshot!(
        "hud_plain",
        outlined(&[("error", plain), ("permission", permission)])
    );
}

#[test]
fn the_hud_has_the_same_frames_in_the_compact_form() {
    let tree = hud(&card(&english()));
    let wide = frames_of(&tree, false);
    let compact = frames_of(&tree, true);
    assert_eq!(compact, wide);
    insta::assert_snapshot!("hud_compact", framed(&compact));
}

#[test]
fn the_card_texts_are_the_ids_of_the_hud_messages() {
    let tree = hud(&card(&english()));
    assert_eq!(
        node_text_id(&tree, "hud/hud"),
        "hud-spoken",
        "the root says who speaks, then the announcement"
    );
    let TextArg::Text(said) = &node(&tree, "hud/hud").text.as_ref().unwrap().args[0].1 else {
        panic!("the announcement is a text of its own");
    };
    assert_eq!(
        said.id,
        HudMessage::LayoutChangedIn {
            layout: LayoutId::Grid,
            detail: ""
        }
        .message()
        .as_str()
    );
    assert_eq!(node_text_id(&tree, "hud/hud/lines/title"), "ui-layout-grid");
    assert_eq!(
        node_text_id(&tree, "hud/hud/lines/detail"),
        HudMessage::CardDetail {
            place: "",
            windows: ""
        }
        .message()
        .as_str()
    );
}

fn node_text_id(tree: &Tree, id: &str) -> String {
    node(tree, id)
        .text
        .as_ref()
        .expect("the node has text")
        .id
        .clone()
}

/// The place a card names is the user's own data; a count is a catalog message with a number.
#[test]
fn the_place_is_the_users_own_data_and_the_count_a_number() {
    let tree = hud(&card(&english()));
    let detail = node(&tree, "hud/hud/lines/detail").text.as_ref().unwrap();
    assert_eq!(
        detail.args,
        [
            ("place", TextArg::Data("DP-1".to_owned())),
            (
                "windows",
                TextArg::Text(
                    tessera_ui::toolkit::component::TextRef::new(
                        HudMessage::WindowCount(0).message()
                    )
                    .arg("count", TextArg::Count(3))
                )
            ),
        ]
    );
}

/// A text that is already a finished string rides in the tree as the data of one catalog
/// message that is only that data; no other id echoes its argument.
#[test]
fn a_finished_string_is_carried_verbatim_by_the_echo_message() {
    let tree = hud(&HudNotice::from("Could not save the rule".to_owned()));
    let title = node(&tree, "hud/hud/lines/title").text.as_ref().unwrap();
    let TextArg::Text(said) = &node(&tree, "hud/hud").text.as_ref().unwrap().args[0].1 else {
        panic!("the announcement is a text of its own");
    };
    for (id, text) in [("hud/hud", said), ("hud/hud/lines/title", title)] {
        assert_eq!(text.id, "ui-verbatim", "{id}");
        assert_eq!(
            text.args,
            [("value", TextArg::Data("Could not save the rule".to_owned()))],
            "{id}"
        );
    }
}

#[test]
fn a_blank_place_is_no_detail_line() {
    let tree = hud(&HudNotice::layout_card(
        LayoutId::Grid,
        Some("  "),
        None,
        &english(),
    ));
    // The second line is the word "layout", never the blank place.
    let detail = tree
        .nodes()
        .find(|n| n.id.to_string() == "hud/hud/lines/detail")
        .expect("a card always has a second line");
    assert_eq!(
        detail.text.as_ref().map(|text| text.resolve(&english())),
        Some(english().text("hud-card-detail-layout"))
    );
}

#[test]
fn only_a_notice_that_names_a_layout_has_a_thumbnail() {
    let en = english();
    for (notice, thumbnail) in [
        (card(&en), true),
        (
            HudNotice::new(
                HudMessage::GeometryRejected {
                    layout: LayoutId::Bsp,
                },
                &en,
            ),
            true,
        ),
        (HudNotice::new(HudMessage::ScopeChanged("Mail"), &en), false),
        (HudNotice::from("failed".to_owned()), false),
    ] {
        let tree = hud(&notice);
        assert_eq!(
            tree.nodes().any(|n| n.kind == NodeKind::Preview),
            thumbnail,
            "{notice:?}"
        );
    }
}

#[test]
fn the_thumbnail_is_keyed_by_the_layout_it_draws_so_a_new_layout_is_a_new_node() {
    let en = english();
    let grid = hud(&card(&en));
    let bsp = hud(&HudNotice::layout_card(
        LayoutId::Bsp,
        Some("DP-1"),
        Some(3),
        &en,
    ));
    let preview = |tree: &Tree| {
        let node = tree
            .root()
            .children
            .iter()
            .find(|node| node.kind == NodeKind::Preview)
            .expect("the HUD draws the thumbnail of the layout");
        (node.id.to_string(), node.text.as_ref().unwrap().id.clone())
    };
    assert_eq!(
        preview(&grid),
        (
            "hud/hud/preview:layout-grid".to_owned(),
            "ui-layout-grid".to_owned()
        )
    );
    assert_eq!(
        preview(&bsp),
        (
            "hud/hud/preview:layout-bsp".to_owned(),
            "ui-layout-bsp".to_owned()
        )
    );
}

#[test]
fn the_thumbnail_carries_the_miniature_of_the_layout_whatever_the_window_count() {
    let miniature = |layout, windows| {
        let tree = hud(&HudNotice::layout_card(layout, None, windows, &english()));
        let preview = (tree.root().children.iter())
            .find(|node| node.kind == NodeKind::Preview)
            .expect("the HUD draws the thumbnail of the layout");
        preview
            .miniature
            .clone()
            .expect("the thumbnail carries its miniature")
    };
    // Always the thumbnail's own four windows.
    let grid = miniature(LayoutId::Grid, Some(3));
    assert_eq!(grid.layout, LayoutId::Grid);
    assert_eq!(grid.tiled.len(), 4);
    assert!(grid.floating.is_empty());
    assert_eq!(
        grid.tiled
            .iter()
            .map(|piece| (piece.rect, piece.main))
            .collect::<Vec<_>>(),
        hud_tiles(LayoutId::Grid)
    );
    assert_eq!(miniature(LayoutId::Grid, Some(9)), grid);
    assert_eq!(miniature(LayoutId::Grid, None), grid);

    let bsp = miniature(LayoutId::Bsp, Some(5));
    assert_eq!(bsp.layout, LayoutId::Bsp);
    assert_ne!(bsp, grid);
}

#[test]
fn the_thumbnail_comes_first_and_the_lines_stack_beside_it() {
    let frames = frames_of(&hud(&card(&english())), false);

    let thumbnail = rect_of(&frames, "hud/hud/preview:layout-grid");
    let lines = rect_of(&frames, "hud/hud/lines");
    assert_eq!(thumbnail.x, 0);
    assert_eq!(lines.x, THUMBNAIL.width);
    assert_eq!(lines.width, LINE.width);

    let centre = |rect: Rect| 2 * rect.y + rect.height;
    assert_eq!(centre(thumbnail), VIEWPORT.height);
    // The two lines are 45 high: an odd height centres to within one pixel.
    assert!(centre(lines).abs_diff(VIEWPORT.height) <= 1);

    let step = LINE.height + TIGHT;
    let title = rect_of(&frames, "hud/hud/lines/title");
    let detail = rect_of(&frames, "hud/hud/lines/detail");
    assert_eq!(title.y, lines.y);
    assert_eq!(detail.y, title.y + step);
    assert_eq!(lines.height, 2 * LINE.height + TIGHT);
}

/// The root text, the title and the detail resolve through the realizer as the same strings the
/// notice renders itself, in every shipped language.
#[test]
fn every_text_with_its_arguments_reads_as_the_notice_text_in_every_catalog() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let notice = card(&localizer);
        let tree = hud(&notice);
        let mut realizer = Realizer::new(RecordingFactory::default());
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Containers,
            )
            .expect("the HUD realizes with container placement");
        let shown = |id: &str| {
            realizer
                .factory()
                .calls()
                .into_iter()
                .find_map(|call| match call {
                    Call::Create { id: made, text, .. } if made.to_string() == id => Some(text),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("{id} reached the factory"))
        };
        assert_eq!(shown("hud/hud"), Some(notice.text.clone()), "{locale}");
        assert_eq!(
            shown("hud/hud/lines/title"),
            notice.title.clone(),
            "{locale}"
        );
        assert_eq!(
            shown("hud/hud/lines/detail"),
            notice.detail.clone(),
            "{locale}"
        );
        assert_eq!(
            shown("hud/hud/preview:layout-grid"),
            Some(localizer.text("ui-layout-grid")),
            "{locale}"
        );
    }
}

#[test]
fn the_hud_realizes_one_peer_per_node() {
    let tree = hud(&card(&english()));
    let mut realizer = Realizer::new(RecordingFactory::default());
    realizer
        .realize(
            &tree,
            &DrawnValues::DEFAULT,
            &english(),
            Placement::Containers,
        )
        .expect("the HUD realizes with container placement");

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
    assert_eq!(tree.root().id, NodeId::root(Surface::Hud).child("hud"));
    assert_eq!(tree.root().kind, NodeKind::Hud);
}

/// The root alone announces: it is the one live region a screen reader speaks. The title and
/// the detail name the layout as labels, and the thumbnail is an image named by its layout.
#[test]
fn only_the_root_announces_and_the_lines_and_the_thumbnail_do_not() {
    let tree = hud(&card(&english()));
    let role = |id: &str| {
        tree.nodes()
            .find(|node| node.id.to_string() == id)
            .unwrap_or_else(|| panic!("{id} is in the tree"))
            .role
    };
    assert_eq!(role("hud/hud"), Role::Status);
    assert_eq!(role("hud/hud/lines/title"), Role::Label);
    assert_eq!(role("hud/hud/lines/detail"), Role::Label);
    assert_eq!(role("hud/hud/preview:layout-grid"), Role::Image);
}

/// The root of the tree reads as the summary of the notice, plain or card. A catalog text reads
/// in other words after a language switch, a finished string stays as it is, and neither asks
/// for a new tree.
#[test]
fn the_root_reads_as_the_summary_and_a_language_switch_needs_no_new_tree() {
    let en = english();
    let pt = Localizer::with_locale("pt-BR");
    for (notice, translated) in [
        (card(&en), true),
        (HudNotice::new(HudMessage::PermissionRevoked, &en), true),
        (HudNotice::from("Finished text".to_owned()), false),
    ] {
        let tree = hud(&notice);
        let before = tree.clone();
        let root = |localizer: &Localizer| {
            texts(&tree, localizer)
                .next()
                .map(|(node, text)| (node.id.to_string(), text))
                .expect("the root carries text")
        };
        assert_eq!(root(&en), ("hud/hud".to_owned(), notice.text.clone()));
        assert_eq!(root(&pt).1 != notice.text, translated);
        assert_eq!(tree, before);
    }
}

/// A surface that paints the card itself reaches the title, the detail and the thumbnail
/// through `HudParts`, each with the type or the miniature it paints.
#[test]
fn the_parts_a_surface_paints_are_the_title_the_detail_and_the_thumbnail() {
    let en = english();
    let tree = hud(&card(&en));
    let parts = HudParts::of(&tree).expect("a HUD tree has parts");
    assert_eq!(parts.title.drawn_text, Some(DrawnText::HudTitle));
    assert_eq!(
        parts.detail.expect("a card has a detail").drawn_text,
        Some(DrawnText::HudDetail)
    );
    let miniature = parts
        .thumbnail
        .and_then(|node| node.miniature.as_ref())
        .expect("a layout card has a miniature");
    assert_eq!(miniature.layout, LayoutId::Grid);

    let plain = hud(&HudNotice::from("failed".to_owned()));
    let parts = HudParts::of(&plain).expect("a plain notice has parts");
    assert_eq!(parts.title.drawn_text, Some(DrawnText::HudTitle));
    assert!(parts.detail.is_none() && parts.thumbnail.is_none());
}

#[test]
fn a_tree_that_is_no_hud_has_no_parts() {
    let menu = tessera_ui::toolkit::tray::tray_menu(&tessera_ui::tray::TrayMenuModel::new(
        true,
        LayoutId::Grid,
        [LayoutId::Grid],
    ));
    assert!(HudParts::of(&menu).is_none());
}
/// The window-count HUD text is localized in every shipped locale.
#[test]
fn window_count_hud_text_is_localized_in_every_locale() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let text = tessera_ui::hud::hud_text(HudMessage::WindowCount(3), &localizer);
        assert!(
            text.contains('3'),
            "the {locale} count text must carry the count: {text}"
        );
        assert!(
            !text.trim().is_empty(),
            "the {locale} count text must not be empty"
        );
    }
}

/// The rendered window-count text is pinned verbatim, so a catalog change (including a plural
/// selector gained or lost) shows up as a diff. The count carries no bidi isolates.
/// `ru` takes the singular, paucal and genitive plural forms for 1, 3 and 5.
#[test]
fn window_count_hud_text_is_exact_in_en_pt_br_and_ru() {
    for (locale, expected) in [
        ("en", ["1 window", "3 windows", "5 windows"]),
        ("pt-BR", ["1 janela", "3 janelas", "5 janelas"]),
        ("ru", ["1 окно", "3 окна", "5 окон"]),
    ] {
        let localizer = Localizer::with_locale(locale);
        for (count, expected) in [1, 3, 5].into_iter().zip(expected) {
            assert_eq!(
                tessera_ui::hud::hud_text(HudMessage::WindowCount(count), &localizer),
                expected,
                "{locale} count {count}"
            );
        }
    }
}
