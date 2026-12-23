// SPDX-License-Identifier: GPL-3.0-or-later
//! The modal question and the sheet over the preferences window: the core's
//! `DialogsState` holds the open one, the iced factory realizes its tree into a mirror of its
//! own, and the painter draws that mirror in a window of its own.
//! shortcut: the window has the width of a form dialog; read the width of the solved root when a
//! sheet needs more.

use tessera_i18n::Localizer;
use tessera_ui::preferences::pages::dialogs::{CLOSE_KEY, FOOTER_KEY};
use tessera_ui::toolkit::component::{HeadingLevel, NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::Surface;
use tessera_ui::toolkit::layout::{
    self, Align, Axis, Direction, LayoutSpec, Size, SizeRule, TranslationTable as _, Viewport,
    child_form, container_hints,
};
use tessera_ui::toolkit::names::Spacing;
use tessera_ui::toolkit::realize::Realizer;
use tessera_ui_tables::iced::IcedTable;

use crate::factory::IcedFactory;
use crate::mirror::MirrorStore;
use crate::surface_draw::{self, Item};
use crate::view;

/// The width of the dialog window, and the least height it opens with over a window as tall.
const SIZE: (u32, u32) = {
    use tessera_ui::toolkit::{design_values::DesignValues, names::Measure};
    (
        DesignValues::metric(Measure::FormDialogWidth).expect("form width"),
        DesignValues::metric(Measure::FormDialogMinHeight).expect("form height"),
    )
};

/// What the painter draws in the dialog window, and the size the window opens with.
pub(crate) type Painted = (Vec<Item>, (u32, u32));

/// The key of the line that leads a dialog: its title, then its close button.
const HEAD_KEY: &str = "head";

/// `tree` with its title, the text of its root, on a line above its parts. The close button ends
/// that line. The line and the parts keep the title gap the root declares.
fn with_head(tree: &Tree) -> Tree {
    let mut root = tree.root().clone();
    let Some(title) = root.text.clone() else {
        return tree.clone();
    };
    let id = root.id.child(HEAD_KEY);
    let close = root.id.child(CLOSE_KEY);
    let close = root
        .children
        .iter()
        .position(|child| child.id == close)
        .map(|at| {
            let mut close = root.children.remove(at);
            // A tree holds a child under the id of its parent; the drawn item takes its own back.
            close.id = id.child(CLOSE_KEY);
            close
        });
    if let Some(first) = root.children.first_mut() {
        let title_gap = container_hints(tree.root(), false, &DrawnValues::DEFAULT).title_gap;
        first.layout = LayoutSpec {
            lead: child_form(&first.layout, false).lead.or(title_gap),
            ..first.layout
        };
    }
    let title = TreeNode::new(id.child("title"), NodeKind::Info)
        .with_text(title)
        .with_heading(HeadingLevel::Two)
        .with_layout(LayoutSpec {
            size: SizeRule::Fill,
            ..LayoutSpec::of(NodeKind::Info)
        });
    let head = TreeNode::new(id, NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::Related),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(title)
        .with_children(close);
    root.children.insert(0, head);
    Tree::new(root).unwrap_or_else(|_| tree.clone())
}

/// Places `tree` in the dialog window, which grows with the tree up to `most`, the height of the
/// window it opens over. Past that the form scrolls above the footer.
pub(crate) fn paint_tree(
    realizer: &mut Realizer<IcedFactory>,
    store: &MirrorStore,
    tree: &Tree,
    drawn: &DrawnValues,
    localizer: &Localizer,
    most: u32,
) -> Painted {
    let tree = &with_head(tree);
    let viewport = |height| Viewport {
        size: Size {
            width: SIZE.0,
            height,
        },
        compact: false,
    };
    let least = SIZE.1.min(most);
    let measure = |node: &TreeNode, width| crate::preferences::measure(node, width, localizer);
    let frames = layout::solve(
        tree,
        &IcedTable,
        viewport(least),
        Direction::Ltr,
        drawn,
        measure,
    );
    let root = &tree.root().id;
    let footer = root.child(FOOTER_KEY);
    let form = frames
        .iter()
        .filter(|frame| frame.id != *root && frame.id != footer && !frame.id.is_under(&footer))
        .map(|frame| frame.rect.y + frame.rect.height)
        .max()
        .unwrap_or(0);
    let gap = tree
        .root()
        .layout
        .gap
        .map_or(0, |gap| IcedTable.spacing(gap));
    let height = frames
        .iter()
        .find(|frame| frame.id == footer)
        .map_or(least, |footer| {
            (least + (form + gap).saturating_sub(footer.rect.y)).min(most)
        });
    let realized = view::draw(
        realizer,
        tree,
        &IcedTable,
        viewport(height),
        Direction::Ltr,
        drawn,
        localizer,
        measure,
    );
    debug_assert!(realized.is_ok(), "the dialog realizes: {realized:?}");
    let mut items = surface_draw::plan(store, Surface::Preferences);
    for item in &mut items {
        if let Some(node) = tree.get(&item.id)
            && node.layout.scrolls
        {
            item.style.scrolls = true;
        }
    }
    let close = root.child(HEAD_KEY).child(CLOSE_KEY);
    if let Some(item) = items.iter_mut().find(|item| item.id == close) {
        item.id = root.child(CLOSE_KEY);
    }
    (items, (SIZE.0, height))
}
