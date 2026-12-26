// SPDX-License-Identifier: GPL-3.0-or-later
//! A table may answer a measure with `u32::MAX` ("no cap"). Used as a minimum height, that
//! value must give an oversized frame the layout invariants report, not an overflow panic.

use tessera_ui::toolkit::component::{NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{
    Axis, Direction, LayoutSpec, Size, TranslationTable, Viewport, solve,
};
use tessera_ui::toolkit::names::{ControlSize, Measure, Spacing, Text};
use tessera_ui_test_support::test_support::TestTable;

/// The reference table, with the open paragraph cap GTK and AppKit declare.
struct Open(TestTable);

impl TranslationTable for Open {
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
            Measure::ParagraphMaxWidth => u32::MAX,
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

#[test]
fn an_unbounded_minimum_height_gives_an_oversized_frame_without_panicking() {
    let window = NodeId::root(Surface::Preferences).child("window");
    let page_id = window.child("content");
    let group_id = page_id.child("group");
    let tall = group_id.child("tall");
    let rows = [
        TreeNode::new(tall.clone(), NodeKind::Note)
            .with_text(TextRef::new(tessera_i18n::ids::UI_AREAS_AREA))
            .with_layout(LayoutSpec {
                min_height: Some(Measure::ParagraphMaxWidth),
                ..LayoutSpec::of(NodeKind::Note)
            }),
        TreeNode::new(group_id.child("next"), NodeKind::Note)
            .with_text(TextRef::new(tessera_i18n::ids::UI_AREAS_SEARCH)),
    ];
    let group = TreeNode::new(group_id, NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Vertical,
            gap: Some(Spacing::Related),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(rows);
    let root = TreeNode::new(window, NodeKind::Window)
        .with_child(TreeNode::new(page_id, NodeKind::Page).with_child(group));
    let tree = Tree::new(root).expect("the ids are unique and nested");
    let viewport = Viewport {
        size: Size {
            width: 900,
            height: 600,
        },
        compact: false,
    };

    let frames = solve(
        &tree,
        &Open(TestTable),
        viewport,
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |_, limit| Size {
            width: 100.min(limit),
            height: 20,
        },
    );

    let frame = frames
        .iter()
        .find(|frame| frame.id == tall)
        .expect("the tall row has a frame");
    assert!(
        frame.rect.height > viewport.size.height,
        "the row is taller than the viewport, which Containment reports: {frame:?}"
    );
}
