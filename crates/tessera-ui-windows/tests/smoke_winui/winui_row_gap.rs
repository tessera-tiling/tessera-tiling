// SPDX-License-Identifier: GPL-3.0-or-later
//! Live WinUI container gaps. Off Windows these cases are UNRUN.

use tessera_ui::Design;
use tessera_ui::toolkit::component::{Look, NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::{Axis, LayoutSpec, TranslationTable, container_hints};
use tessera_ui::toolkit::names::Spacing;
use tessera_ui_windows::WinUiTranslation;

use crate::common::uia::{dip, live_window};
use crate::winui_row_lines::{close, open_page, page, placed, settled};

#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn every_container_draws_the_gap_its_core_look_declares() {
    let _live = live_window();
    let table = WinUiTranslation::default();
    let drawn = DrawnValues::for_design(Design::Windows);
    for look in [
        Look::Plain,
        Look::Tester,
        Look::VerdictLines,
        Look::MatrixRow,
        Look::Detail,
        Look::Knobs,
        Look::Actions,
        Look::StatusBanner,
    ] {
        for axis in [Axis::Horizontal, Axis::Vertical] {
            let id = page().child("gap");
            let ids = [id.child("first"), id.child("second")];
            let row = TreeNode::new(id, NodeKind::Group)
                .with_look(look)
                .with_layout(LayoutSpec {
                    axis,
                    gap: Some(Spacing::Page),
                    ..LayoutSpec::of(NodeKind::Group)
                })
                .with_children(ids.iter().map(|id| {
                    TreeNode::new(id.clone(), NodeKind::Info).with_text(TextRef::verbatim("Text"))
                }));
            let hint = container_hints(&row, false, &drawn);
            let expected = hint
                .drawn_gap
                .unwrap_or_else(|| hint.gap.map_or(0, |name| table.spacing(name)));
            let tree = Tree::of(TreeNode::new(page(), NodeKind::Page).with_child(row));
            let (_owner, window) = open_page("en", tree);
            let [first, second] = settled(window, "the two parts of a container", |seen| {
                placed(seen, &ids)
            });
            let actual = match axis {
                Axis::Horizontal => second.left - first.right,
                Axis::Vertical => second.top - first.bottom,
            };
            let gap = dip(window, actual);
            assert!(
                (gap - f64::from(expected)).abs() <= 1.0,
                "the container ignores its core gap: {look:?} {axis:?}, expected {expected}, got {gap}"
            );
            close(window);
        }
    }
}

#[test]
#[ignore = "needs a Windows desktop session: run with --ignored"]
fn actions_keep_six_inline_and_four_between_wrapped_lines() {
    let _live = live_window();
    let id = page().child("actions");
    let ids: [_; 24] = std::array::from_fn(|index| id.keyed("action", index.to_string()));
    let row = TreeNode::new(id, NodeKind::Group)
        .with_look(Look::Actions)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            gap: Some(Spacing::Tight),
            wrap: true,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(ids.iter().map(|id| {
            TreeNode::new(id.clone(), NodeKind::Button).with_text(TextRef::verbatim("Action"))
        }));
    let tree = Tree::of(TreeNode::new(page(), NodeKind::Page).with_child(row));
    let (_owner, window) = open_page("en", tree);
    let boxes = settled(window, "the wrapped action buttons", |seen| {
        placed(seen, &ids)
    });
    let (mut inline, mut broken) = (false, false);
    for pair in boxes.windows(2) {
        let (distance, expected) = if pair[0].top == pair[1].top {
            inline = true;
            (pair[1].left - pair[0].right, 6.0)
        } else {
            broken = true;
            (pair[1].top - pair[0].bottom, 4.0)
        };
        let gap = dip(window, distance);
        assert!(
            (gap - expected).abs() <= 1.0,
            "actions share one gap across both axes: expected {expected}, got {gap}"
        );
    }
    assert!(
        inline && broken,
        "the action fixture must exercise both axes"
    );
    close(window);
}
