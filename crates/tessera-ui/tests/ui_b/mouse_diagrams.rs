// SPDX-License-Identifier: GPL-3.0-or-later
//! Each Mouse option carries a small diagram showing what it does. The diagram
//! is neutral data (shapes on a 72 x 48 grid plus the catalog id of
//! its text description), so every provider draws the same picture with its own toolkit.

use std::collections::HashSet;

use tessera_i18n::{Localizer, shipped_locales};
use tessera_ui::preferences::diagram::{RowDiagram, Shape};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::mouse;
use tessera_ui::preferences::sections::describe_mouse_controls_for;
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Direction, Size, Viewport, solve};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::{PreferencesDraft, UiModel};

const DIAGRAM_WIDTH: i16 = DrawnValues::DEFAULT.diagram.width;
const DIAGRAM_HEIGHT: i16 = DrawnValues::DEFAULT.diagram.height;

/// The diagram of every Mouse option, the same set in every locale.
const MOUSE_DIAGRAMS: [RowDiagram; 4] = [
    RowDiagram::PointerFollowsFocus,
    RowDiagram::FocusFollowsPointer,
    RowDiagram::SwapOnDrag,
    RowDiagram::ResizeOnDrag,
];

#[test]
fn every_mouse_option_has_its_own_diagram() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let groups = describe_mouse_controls_for(&localizer, true);
        let controls: Vec<_> = groups.iter().flat_map(|group| &group.controls).collect();
        let mut seen = HashSet::new();
        for control in &controls {
            assert!(
                !control.diagram.shapes().is_empty(),
                "{}: no shapes",
                control.key.id()
            );
            seen.insert(control.diagram);
        }
        assert_eq!(
            seen,
            MOUSE_DIAGRAMS.into_iter().collect::<HashSet<_>>(),
            "{locale}"
        );
        assert_eq!(
            seen.len(),
            controls.len(),
            "{locale}: one diagram per option"
        );
    }
}

#[test]
fn the_shapes_stay_inside_the_grid() {
    for diagram in [
        RowDiagram::PointerFollowsFocus,
        RowDiagram::FocusFollowsPointer,
        RowDiagram::SwapOnDrag,
        RowDiagram::ResizeOnDrag,
    ] {
        for shape in diagram.shapes() {
            let points: Vec<(i16, i16)> = match shape {
                Shape::Frame { x, y, w, h, .. } => vec![(*x, *y), (x + w, y + h)],
                Shape::Line(points) | Shape::Closed(points) => points.to_vec(),
            };
            for (x, y) in points {
                assert!(
                    (0..=DIAGRAM_WIDTH).contains(&x) && (0..=DIAGRAM_HEIGHT).contains(&y),
                    "{diagram:?}: ({x}, {y}) is outside the grid"
                );
            }
        }
    }
}

/// The neutral page rows (the ones AppKit, Win32 and Qt build through the shared factory) carry
/// the same diagram the GTK Mouse tab draws for the same option: the control behind each
/// `describe_mouse_controls_for` key names the diagram of that key, and no other row names one.
#[test]
fn the_neutral_mouse_rows_name_the_diagram_of_the_gtk_options() {
    let localizer = Localizer::with_locale("en");
    let mut named = HashSet::new();
    for control in describe_mouse_controls_for(&localizer, true)
        .iter()
        .flat_map(|group| &group.controls)
    {
        let id = control.key.id();
        assert_eq!(
            RowDiagram::for_control(id),
            Some(control.diagram),
            "{} ({id}) does not name its diagram",
            control.key.id()
        );
        named.insert(control.diagram);
    }
    assert_eq!(named, MOUSE_DIAGRAMS.into_iter().collect::<HashSet<_>>());
    assert_eq!(RowDiagram::for_control("tiling.outer-margins"), None);
    assert_eq!(RowDiagram::for_control("application.autostart"), None);
}

struct Plain;

impl Profile for Plain {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = NodeKind;
    const FEW_OPTIONS: usize = usize::MAX;

    fn role(kind: NodeKind) -> NodeKind {
        kind
    }

    fn sidebar_role() -> NodeKind {
        NodeKind::Sidebar
    }
}

use tessera_ui_test_support::test_support::TestTable as Table;

/// A library that measures a picture by the width it is offered (as a toolkit does for an
/// image with no request of its own) must not make the picture take the line: the core sizes it
/// from its grid.
fn measure(node: &TreeNode, width: u32) -> Size {
    if node.kind == NodeKind::Diagram {
        return Size {
            width,
            height: width * 9 / 16,
        };
    }
    Size {
        width: width.min(300),
        height: 20,
    }
}

#[test]
fn a_row_diagram_keeps_its_grid_size_and_leaves_room_for_the_text() {
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let localizer = Localizer::with_locale("en");
    let model = UiModel::for_locale("en");
    let page = PreferencesDraft::from_model(model.clone())
        .pages(&localizer)
        .into_iter()
        .find(|page| page.section == SectionId::Mouse)
        .expect("the Mouse section is offered");
    let root = mouse::page::<Plain>(&content, &page, &model.preferences).expect("the page builds");
    let tree = Tree::new(root).expect("the tree is well formed");
    for (width, compact) in [(1120, false), (430, true)] {
        let frames = solve(
            &tree,
            &Table,
            Viewport {
                size: Size { width, height: 900 },
                compact,
            },
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            measure,
        );
        let mut pictures = 0;
        for node in tree.nodes() {
            let Some(frame) = frames.iter().find(|frame| frame.id == node.id) else {
                continue;
            };
            if node.kind == NodeKind::Diagram {
                pictures += 1;
                assert_eq!(
                    (frame.rect.width, frame.rect.height),
                    (DIAGRAM_WIDTH as u32, DIAGRAM_HEIGHT as u32),
                    "{width}: {:?}",
                    node.id
                );
            } else if node.text.is_some() {
                assert!(frame.rect.width > 0, "{width}: {:?} has no width", node.id);
            }
        }
        assert_eq!(
            pictures > 0,
            !compact,
            "{width}: the wide form shows the pictures"
        );
    }
}
