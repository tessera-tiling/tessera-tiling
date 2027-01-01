// SPDX-License-Identifier: GPL-3.0-or-later
//! The narrow form of the settings rows a page builds itself.

use super::is_settings_card;
use crate::toolkit::component::{NodeKind, Tree, TreeNode};
use crate::toolkit::drawn::DrawnValues;
use crate::toolkit::layout::{Axis, Compact};

/// `page` with its settings rows as the design of `drawn` lays them out in the narrow window.
/// Where the design stacks them ([`DrawnValues::form_rows_stack`]), the words of a row and the one
/// part beside them, a picture or a control, stand one under the other. A switch stays at the end
/// of its row, and so do several direct parts.
#[must_use]
pub fn stack_form_rows(page: Tree, drawn: &DrawnValues) -> Tree {
    fn visit(node: &mut TreeNode, drawn: &DrawnValues) {
        if is_settings_card(node) {
            for row in node.children.iter_mut().filter(|row| stacks(row)) {
                row.layout.compact = Compact::Stack;
                row.layout.line_gap = drawn.form_rows_stack;
            }
        }
        for child in &mut node.children {
            visit(child, drawn);
        }
    }
    if drawn.form_rows_stack.is_none() {
        return page;
    }
    let mut root = page.root().clone();
    visit(&mut root, drawn);
    Tree::of(root)
}

fn stacks(row: &TreeNode) -> bool {
    let copy = row.id.child("copy");
    let (words, beside): (Vec<_>, Vec<_>) = row.children.iter().partition(|part| part.id == copy);
    row.layout.axis == Axis::Horizontal
        && words.iter().any(|words| !words.children.is_empty())
        && matches!(beside[..], [part] if part.kind != NodeKind::Switch)
}

#[cfg(test)]
mod tests {
    use super::super::{card_at, form_row};
    use super::*;
    use crate::provider::Design;
    use crate::toolkit::component::Look;
    use crate::toolkit::id::{NodeId, Surface};
    use crate::toolkit::layout::{LayoutSpec, container_form};
    use crate::toolkit::names::Spacing;

    fn card() -> NodeId {
        NodeId::root(Surface::Preferences).child("card")
    }

    /// A row with a title and `kinds` after it.
    fn row(kinds: &[NodeKind]) -> TreeNode {
        let id = card().child("row");
        let title = TreeNode::new(id.child("copy").child("title"), NodeKind::Info);
        let parts = kinds
            .iter()
            .enumerate()
            .map(|(index, kind)| TreeNode::new(id.keyed("part", index.to_string()), *kind));
        form_row(id.clone(), [title], parts)
    }

    /// A row that opens with a picture, as the features of the Activate page do.
    fn pictured() -> TreeNode {
        let mut row = row(&[]);
        let picture = TreeNode::new(row.id.child("glyph"), NodeKind::Diagram);
        row.children.insert(0, picture);
        row.layout.gap = Some(Spacing::IconTileGap);
        row
    }

    fn laid_out(card: TreeNode, design: Design) -> LayoutSpec {
        let drawn = DrawnValues::for_design(design);
        let page = stack_form_rows(Tree::of(card), &drawn);
        page.root().children[0].layout
    }

    /// `body[data-platform=kde] .list.form>.row { flex-direction: column; row-gap: 4px }` in the
    /// narrow window, where 4 px is the small spacing of Plasma; no other system has the rule.
    #[test]
    fn only_kde_puts_the_part_beside_the_words_under_them_in_the_narrow_window() {
        for design in Design::ALL {
            let drawn = DrawnValues::for_design(*design);
            for row in [row(&[NodeKind::Button]), pictured()] {
                let declared = row.layout;
                let layout = laid_out(card_at(card(), vec![row]), *design);
                let form = |compact| container_form(&layout, Look::FormRow, compact, &drawn);
                let wide = form(false);
                assert_eq!((wide.axis, wide.gap), (Axis::Horizontal, declared.gap));
                if *design == Design::Kde {
                    let narrow = form(true);
                    assert_eq!(narrow.axis, Axis::Vertical);
                    assert_eq!(narrow.gap, Some(Spacing::Help));
                } else {
                    assert_eq!(layout, declared, "{design:?}");
                }
            }
        }
    }

    #[test]
    fn a_switch_several_controls_and_a_row_without_words_keep_their_line() {
        let mut wordless = row(&[NodeKind::Button]);
        wordless.children[0].children.clear();
        for row in [
            row(&[NodeKind::Switch]),
            row(&[NodeKind::TextField, NodeKind::Button]),
            row(&[]),
            wordless,
        ] {
            let declared = row.layout;
            let layout = laid_out(card_at(card(), vec![row]), Design::Kde);
            assert_eq!(layout, declared);
        }
    }

    #[test]
    fn a_list_on_a_card_keeps_its_rows() {
        for look in [Look::RowList, Look::Boxed] {
            let row = row(&[NodeKind::Button]);
            let declared = row.layout;
            let list = card_at(card(), vec![row]).with_look(look);
            assert_eq!(laid_out(list, Design::Kde), declared, "{look:?}");
        }
    }
}
