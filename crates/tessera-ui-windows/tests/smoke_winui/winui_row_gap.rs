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
