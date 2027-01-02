// SPDX-License-Identifier: GPL-3.0-or-later
//! The secondary surfaces of the Preferences window declared once as trees: the restore and
//! consent questions (cancel before confirm, a destructive one at `Level::Failure`) and the
//! sheet that adds a layout to the cycle. The trees hold no size, no colour and no literal text.

use std::fmt::Write as _;

use tessera_core::layout::LayoutId;
use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::integration::{
    IntegrationAction, IntegrationKind, IntegrationState, IntegrationStatus,
};
use tessera_ui::preferences::pages::dialogs::{
    add_to_cycle, consent, default_button, dialog, question_id, reset_layouts, sheet_id, window_id,
};
use tessera_ui::toolkit::component::{Level, NodeKind, TextArg, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{
    Align, Anchor, Direction, Frame, LayoutSpec, Rect, Size, Viewport, dialog_size, solve,
};
use tessera_ui::toolkit::names::{Measure, Spacing};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_test_support::test_support::{Call, RecordingFactory};

const REGULAR: Size = Size {
    width: 700,
    height: 500,
};
const COMPACT: Size = Size {
    width: 360,
    height: 500,
};
const THUMBNAIL: Size = Size {
    width: 86,
    height: 54,
};
const LINE: Size = Size {
    width: 160,
    height: 20,
};

use tessera_ui_test_support::test_support::TestTable as Table;

const LOCATION: &str = "fixture-extension";

fn status(state: IntegrationState) -> IntegrationStatus {
    IntegrationStatus {
        kind: IntegrationKind::new(
            tessera_i18n::ids::UI_INTEGRATION_GNOME_TITLE,
            tessera_i18n::ids::UI_INTEGRATION_GNOME_DESCRIPTION,
            tessera_i18n::ids::UI_SECTION_INTEGRATION,
        ),
        state,
        location: LOCATION.to_owned(),
    }
}

fn tree(node: TreeNode) -> Tree {
    Tree::new(node).expect("a dialog is a tree")
}

fn reset() -> Tree {
    tree(reset_layouts(&window_id()))
}

fn install() -> Tree {
    tree(consent(
        &window_id(),
        IntegrationAction::Install,
        &status(IntegrationState::Absent),
    ))
}

fn remove() -> Tree {
    tree(consent(
        &window_id(),
        IntegrationAction::Remove,
        &status(IntegrationState::Installed),
    ))
}

fn add(outside: &[LayoutId]) -> Tree {
    tree(add_to_cycle(&window_id(), outside, &DrawnValues::DEFAULT))
}

fn two_outside() -> Tree {
    add(&[LayoutId::Grid, LayoutId::Bsp])
}

fn none_outside() -> Tree {
    add(&[])
}

fn all() -> Vec<(&'static str, Tree)> {
    vec![
        ("reset", reset()),
        ("consent install", install()),
        ("consent remove", remove()),
        ("add, two outside", two_outside()),
        ("add, none outside", none_outside()),
    ]
}

fn outline(node: &TreeNode, depth: usize, out: &mut String) {
    write!(
        out,
        "{}{} {:?} {:?} {:?} enabled={}",
        "  ".repeat(depth),
        node.id,
        node.kind,
        node.role,
        node.level,
        node.enabled,
    )
    .unwrap();
    if let Some(text) = &node.text {
        write!(out, " {}", text.id).unwrap();
        for (name, value) in &text.args {
            match value {
                TextArg::Count(count) => write!(out, " {name}={count}"),
                TextArg::Data(_) if *name == "path" => write!(out, " {name}=<core-provided>"),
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
    let layout = node.layout;
    if let Some(anchor) = layout.anchor {
        write!(out, " anchor={anchor:?}").unwrap();
    }
    if let Some(align) = layout.buttons {
        write!(out, " buttons={align:?}").unwrap();
    }
    if let Some(measure) = layout.wrap_at {
        write!(out, " wrap_at={measure:?}").unwrap();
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

fn frames_of(tree: &Tree, size: Size, compact: bool) -> Vec<Frame> {
    let viewport = Viewport { size, compact };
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

fn framed(trees: &[(&str, Tree)], size: Size, compact: bool) -> String {
    let mut out = String::new();
    for (name, tree) in trees {
        writeln!(out, "# {name}").unwrap();
        for frame in frames_of(tree, size, compact) {
            let Rect {
                x,
                y,
                width,
                height,
            } = frame.rect;
            writeln!(out, "{} {x},{y} {width}x{height}", frame.id).unwrap();
        }
    }
    out
}

#[test]
fn the_dialogs_match_the_golden() {
    insta::assert_snapshot!("dialogs", outlined(&all()));
}

#[test]
fn consent_dialog_uses_the_location_from_integration_status() {
    let status = status(IntegrationState::Absent);
    let dialog = tree(consent(&window_id(), IntegrationAction::Install, &status));
    assert_eq!(
        dialog.root().children[0].text.as_ref().unwrap().args,
        vec![("path", TextArg::Data(status.location))],
    );
}

#[test]
fn the_dialogs_have_frames_in_the_regular_form() {
    insta::assert_snapshot!("dialogs_frames", framed(&all(), REGULAR, false));
}

#[test]
fn the_dialogs_have_frames_in_the_compact_form() {
    insta::assert_snapshot!("dialogs_frames_compact", framed(&all(), COMPACT, true));
}

#[test]
fn a_question_lists_the_body_then_cancel_then_confirm() {
    for tree in [reset(), install(), remove()] {
        let root = tree.root();
        assert_eq!(root.kind, NodeKind::Question);
        let names: Vec<String> = root
            .children
            .iter()
            .map(|child| child.id.to_string().rsplit('/').next().unwrap().to_owned())
            .collect();
        assert_eq!(names, ["body", "cancel", "confirm"]);
        assert_eq!(
            root.children
                .iter()
                .map(|child| child.kind)
                .collect::<Vec<_>>(),
            [NodeKind::Note, NodeKind::Button, NodeKind::Button]
        );
    }
}

#[test]
fn a_question_names_its_spaces_and_the_buttons_sit_close() {
    for tree in [reset(), install(), remove()] {
        let root = tree.root();
        assert_eq!(root.layout.pad, Some(Spacing::Page));
        assert_eq!(root.layout.gap, Some(Spacing::Related));
        let leads: Vec<_> = root
            .children
            .iter()
            .map(|child| child.layout.lead)
            .collect();
        assert_eq!(leads, [None, None, Some(Spacing::Related)]);
    }
}

#[test]
fn a_question_declares_its_buttons_on_one_line_at_the_end_and_its_body_wrap() {
    for tree in [reset(), install(), remove()] {
        let root = tree.root();
        assert_eq!(root.layout.buttons, Some(Align::End));
        assert_eq!(root.children[0].kind, NodeKind::Note);
    }
    // The reset body wraps at the sheet width (`reset_question_wraps_to_the_sheet_width`).
    for tree in [install(), remove()] {
        assert_eq!(
            tree.root().children[0].layout.wrap_at,
            Some(Measure::DescriptionChars)
        );
    }
}

#[test]
fn every_secondary_surface_declares_its_place_at_the_centre_of_its_owner_window() {
    for tree in [reset(), install(), remove(), two_outside(), none_outside()] {
        assert_eq!(tree.root().layout.anchor, Some(Anchor::Center));
    }
    let form = dialog(
        &window_id(),
        "form",
        TextRef::new(tessera_i18n::ids::UI_BUTTON_CLOSE),
        LayoutSpec::of(NodeKind::Dialog),
        [],
    );
    assert_eq!(form.layout.anchor, Some(Anchor::Center));
}

#[test]
fn only_the_question_has_a_button_row() {
    for tree in [two_outside(), none_outside()] {
        assert_eq!(tree.root().layout.buttons, None);
    }
}

#[test]
fn only_the_removal_is_destructive() {
    assert_eq!(reset().root().level, Level::Info);
    assert_eq!(install().root().level, Level::Info);
    assert_eq!(remove().root().level, Level::Failure);
}

#[test]
fn a_sheet_has_the_close_button_first_and_a_size_constant() {
    let sheet = two_outside();
    let root = sheet.root();
    assert_eq!(root.kind, NodeKind::Sheet);
    assert_eq!(root.id, sheet_id(&window_id(), "add-to-cycle"));
    assert_eq!(root.children[0].id, root.id.child("close"));
    assert_eq!(root.children[0].kind, NodeKind::Button);
    // A height of zero: the sheet takes its content's height.
    assert_eq!(
        dialog_size(&root.layout, &Table),
        Size {
            width: 640,
            height: 0
        }
    );
}

fn cards_of(node: &TreeNode) -> Vec<&TreeNode> {
    if node.kind == NodeKind::Card {
        return vec![node];
    }
    node.children.iter().flat_map(cards_of).collect()
}

#[test]
fn the_add_sheet_has_one_card_per_layout_outside_the_cycle() {
    let sheet = two_outside();
    let catalog = sheet
        .root()
        .children
        .iter()
        .find(|node| node.id == sheet.root().id.child("catalog"))
        .expect("the catalog of the families");
    assert!(
        catalog
            .children
            .iter()
            .all(|family| family.kind == NodeKind::Group && family.children[1].layout.wrap),
        "each family is a heading over a grid whose cards wrap onto lines"
    );
    let cards = cards_of(catalog);
    assert_eq!(cards.len(), 2);
    assert!(
        cards.iter().all(|card| card.children.len() == 2
            && card.children[0].preview.is_some()
            && card.children[1].kind == NodeKind::Info),
        "each card is the picture of the layout over its name, and nothing else"
    );
    let none = none_outside();
    assert!(
        none.root()
            .children
            .iter()
            .all(|n| n.kind != NodeKind::Card)
    );
    assert_eq!(
        none.root().children[1].text.as_ref().unwrap().id,
        "ui-layouts-all-in-cycle"
    );
}

#[test]
fn gallery_footer_reports_available_and_total_layouts() {
    let gallery = add_to_cycle(
        &window_id(),
        &[LayoutId::Grid, LayoutId::Bsp],
        &DrawnValues::DEFAULT,
    );
    let footer = gallery
        .children
        .iter()
        .find(|node| node.id == gallery.id.child("count"))
        .expect("gallery count");
    let text = footer.text.as_ref().expect("localized count");
    assert_eq!(
        text.args,
        vec![
            ("available", TextArg::Count(2)),
            ("total", TextArg::Count(LayoutId::ALL.len() as i64)),
        ]
    );
    for locale in shipped_locales() {
        let shown = text.resolve(&Localizer::with_locale(locale));
        assert!(
            shown.contains('2') && shown.contains(&LayoutId::ALL.len().to_string()),
            "{locale}: {shown}"
        );
    }
}

#[test]
fn gallery_cards_share_equal_columns_even_with_different_content_widths() {
    let tree = add(&LayoutId::ALL[..5]);
    let frames = solve(
        &tree,
        &Table,
        Viewport {
            size: Size {
                width: 1500,
                height: 1000,
            },
            compact: false,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |node, limit| Size {
            width: if node.id.to_string().contains(LayoutId::ALL[0].key()) {
                500
            } else {
                100
            }
            .min(limit),
            height: 30,
        },
    );
    let catalog = &tree.root().children[1];
    let rect_of = |card: &TreeNode| {
        frames
            .iter()
            .find(|frame| frame.id == card.id)
            .unwrap()
            .rect
    };
    let mut compared = 0;
    for family in &catalog.children {
        let cards: Vec<_> = cards_of(family).into_iter().map(rect_of).collect();
        if cards.len() < 2 {
            continue;
        }
        compared += 1;
        let first_line: Vec<_> = cards.iter().filter(|rect| rect.y == cards[0].y).collect();
        assert!(first_line.iter().all(|rect| rect.width == cards[0].width));
    }
    assert!(compared > 0, "some family holds several cards");
}

#[test]
fn the_questions_sit_under_the_window_with_a_key() {
    assert_eq!(
        reset().root().id,
        question_id(&window_id(), "reset-layouts")
    );
    assert_eq!(install().root().id, question_id(&window_id(), "consent"));
}

#[test]
fn every_text_with_its_arguments_resolves_in_every_catalog() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for (name, tree) in all() {
            for node in tree.nodes() {
                let Some(text) = &node.text else { continue };
                let shown = text.resolve(&localizer);
                assert!(
                    !shown.is_empty() && shown != text.id,
                    "{locale} {name}: {} reads {shown:?}",
                    text.id
                );
                if text.args.iter().any(|(arg, _)| *arg == "path") {
                    assert!(
                        shown.contains(LOCATION),
                        "{locale} {name}: {} lost its path: {shown:?}",
                        text.id
                    );
                }
            }
        }
    }
}

#[test]
fn the_dialogs_realize_one_peer_per_node_and_call_question_and_sheet_once() {
    for (name, tree) in all() {
        let mut realizer = Realizer::new(RecordingFactory::default());
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &Localizer::with_locale("en"),
                Placement::Containers,
            )
            .expect("the dialog realizes with container placement");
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
        assert_eq!(created, declared, "{name}");
        let secondary = created
            .iter()
            .filter(|(_, kind)| matches!(kind, NodeKind::Question | NodeKind::Sheet))
            .count();
        assert_eq!(secondary, 1, "{name}");
    }
}

fn find<'a>(node: &'a TreeNode, id: &NodeId) -> Option<&'a TreeNode> {
    if &node.id == id {
        return Some(node);
    }
    node.children.iter().find_map(|child| find(child, id))
}

#[test]
fn reset_question_wraps_to_the_sheet_width() {
    let question = reset_layouts(&window_id());
    assert_eq!(question.children[0].layout.wrap_at, None);
}
#[test]
fn gallery_declares_a_wide_sheet_with_its_close_button_beside_the_title() {
    let gallery = add_to_cycle(&window_id(), &[LayoutId::Grid], &DrawnValues::DEFAULT);
    assert_eq!(
        gallery.layout.size,
        tessera_ui::toolkit::layout::SizeRule::Metric(Measure::GalleryDialogWidth)
    );
    assert!(gallery.layout.buttons_beside);
    assert_eq!(gallery.layout.min_height, None);
    assert!(gallery.layout.scrolls);
    let card = cards_of(&gallery.children[1])[0];
    assert_eq!(
        card.layout.size,
        tessera_ui::toolkit::layout::SizeRule::AtLeast(Measure::GalleryCardMinWidth)
    );
    assert!(card.layout.flush);
    assert_eq!(card.look, tessera_ui::toolkit::component::Look::CatalogCard);
}

#[test]
fn the_core_tree_declares_the_default_button_of_every_surface() {
    let window = window_id();
    let localizer = std::rc::Rc::new(Localizer::with_locale("en"));
    let model = tessera_ui::preferences::PreferencesModel::new(&localizer);
    let rules = tessera_ui::preferences::RulesState::new(
        model,
        localizer,
        std::rc::Rc::new(|| tessera_ui::preferences::OpenWindows::Listed(Vec::new())),
        None,
    );
    let editor = tessera_ui::preferences::pages::rule_editor::dialog(
        &window,
        &Default::default(),
        &rules,
        &Default::default(),
    );
    let surfaces = [
        reset_layouts(&window),
        consent(
            &window,
            IntegrationAction::Install,
            &status(IntegrationState::Absent),
        ),
        consent(
            &window,
            IntegrationAction::Remove,
            &status(IntegrationState::Installed),
        ),
        add_to_cycle(&window, &[LayoutId::Grid], &DrawnValues::DEFAULT),
        editor,
    ];
    for surface in &surfaces {
        let id = default_button(surface).expect("a surface declares its default");
        let button = find(surface, &id).expect("the default is a node of the surface");
        assert_eq!(button.kind, NodeKind::Button);
    }
    assert_eq!(
        default_button(&surfaces[0]),
        Some(surfaces[0].id.child("cancel"))
    );
    assert_eq!(
        default_button(&surfaces[4]),
        Some(surfaces[4].id.child("footer").child("save"))
    );
}

#[test]
fn gallery_close_is_an_accessible_icon() {
    use tessera_ui::toolkit::component::Symbol;
    let gallery = add_to_cycle(&window_id(), &[LayoutId::Grid], &DrawnValues::DEFAULT);
    let close = &gallery.children[0];
    assert_eq!(close.symbol, Some(Symbol::Clear));
    assert!(close.text.is_none());
    assert_eq!(
        close.accessible_name,
        Some(TextRef::new(tessera_i18n::ids::UI_BUTTON_CLOSE))
    );
}

#[test]
fn a_dialog_and_a_question_of_one_key_have_distinct_ids() {
    let window = window_id();
    assert_ne!(
        tessera_ui::preferences::pages::dialogs::dialog_id(&window, "k"),
        tessera_ui::preferences::pages::dialogs::question_id(&window, "k")
    );
}

#[test]
fn the_gallery_grid_takes_its_column_cap_from_the_design_values() {
    use tessera_ui::preferences::pages::dialogs::CATALOG_KEY;
    use tessera_ui::toolkit::design_values::DesignValues;
    let sheet = add_to_cycle(&window_id(), &[LayoutId::Grid], &DrawnValues::DEFAULT);
    let catalog = sheet
        .children
        .iter()
        .find(|node| node.id == sheet.id.child(CATALOG_KEY))
        .expect("the catalog");
    let grid = &catalog.children[0].children[1];
    assert_eq!(
        grid.layout.grid,
        Some((Measure::GalleryCardMinWidth, DesignValues::GALLERY_COLUMNS))
    );
}

#[test]
fn a_family_of_two_cards_keeps_four_tracks_at_the_wide_sheet() {
    let tree = add(&LayoutId::ALL[..2]);
    let frames = solve(
        &tree,
        &Table,
        Viewport {
            size: Size {
                width: 1120,
                height: 1000,
            },
            compact: false,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, limit| Size {
            width: 100.min(limit),
            height: 30,
        },
    );
    let widths: Vec<u32> = tree.root().children[1]
        .children
        .iter()
        .flat_map(cards_of)
        .map(|card| frames.iter().find(|f| f.id == card.id).unwrap().rect.width)
        .collect();
    assert_eq!(widths.len(), 2);
    assert!(widths[0] < 400, "two cards of four tracks, got {widths:?}");
}

#[test]
fn another_external_question_can_open_only_when_both_slots_are_free() {
    use tessera_ui::preferences::pages::dialogs::external_question_may_open;
    assert!(external_question_may_open(false, false));
    assert!(!external_question_may_open(true, false));
    assert!(!external_question_may_open(false, true));
    assert!(!external_question_may_open(true, true));
}

#[test]
fn question_focus_uses_scroll_then_the_first_available_answer() {
    use tessera_ui::preferences::pages::dialogs::{question_focus, reset_layouts, window_id};
    let question = reset_layouts(&window_id());
    let cancel = question.id.child("cancel");
    assert_eq!(
        question_focus(
            Some("scroll"),
            Some(&cancel),
            &question.id,
            Some("default"),
            |_| Some("cancel")
        ),
        Some("scroll")
    );
    assert_eq!(
        question_focus(None, Some(&cancel), &question.id, Some("default"), |id| (id
            == &cancel)
            .then_some("cancel")),
        Some("cancel")
    );
    assert_eq!(
        question_focus(None, None, &question.id, Some("default"), |id| (id
            == &cancel)
            .then_some("cancel")),
        Some("cancel")
    );
    assert_eq!(
        question_focus(None, Some(&cancel), &question.id, Some("default"), |_| None),
        Some("default")
    );
}
