// SPDX-License-Identifier: GPL-3.0-or-later
//! The iced draw pass: `layout::solve` supplies the placement frames (mirrored inside `solve`
//! for RTL, since iced does not mirror), and the realizer places each node's peer at its frame in
//! the mirror. The `view()` reads only the mirror, never a widget.

use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::{self, Direction, Size, TranslationTable, Viewport};
use tessera_ui::toolkit::realize::{Placement, RealizeError, Realizer};

use crate::factory::IcedFactory;

/// Resolve a colour through the painter's active theme.
#[doc(hidden)]
pub fn role(color: tessera_ui::toolkit::names::Color, dark: bool) -> iced::Color {
    crate::surface_draw::role(color, dark)
}

/// Inspect the button style computed from the realized frame and the active theme.
#[doc(hidden)]
pub fn button_style_at(
    store: &crate::MirrorStore,
    id: &tessera_ui::toolkit::id::NodeId,
    dark: bool,
) -> Option<iced::widget::button::Style> {
    use crate::surface_draw::{button_style, plan, theme};
    let item = plan(store, id.surface())
        .into_iter()
        .find(|item| item.id == *id)?;
    Some(button_style(
        &item.style,
        &theme(dark),
        iced::widget::button::Status::Active,
        dark,
    ))
}

/// One draw pass: solve the tree's frames (RTL-mirrored inside `layout::solve`) and realize the
/// nodes into the mirror at those frames. Reads only the mirror afterward.
#[allow(clippy::too_many_arguments)] // draw parts are distinct; a struct would only rename them
pub fn draw(
    realizer: &mut Realizer<IcedFactory>,
    tree: &Tree,
    table: &impl TranslationTable,
    viewport: Viewport,
    direction: Direction,
    drawn: &DrawnValues,
    localizer: &Localizer,
    measure: impl Fn(&TreeNode, u32) -> Size,
) -> Result<(), RealizeError> {
    let frames = layout::solve(tree, table, viewport, direction, drawn, measure);
    realizer.realize(tree, drawn, localizer, Placement::Frames(&frames))
}

/// The single notice and its leading glyph in the current paint pass.
#[doc(hidden)]
pub fn notice_parts(
    store: &crate::MirrorStore,
    id: &tessera_ui::toolkit::id::NodeId,
) -> (String, tessera_ui::toolkit::names::Color, String) {
    use crate::surface_draw::{Widget, plan};
    let items = plan(store, id.surface());
    let one = |key: &tessera_ui::toolkit::id::NodeId| {
        let mut found = items.iter().filter(|item| item.id == *key);
        let item = found.next().expect("painted part");
        assert!(found.next().is_none(), "duplicate {key}");
        item
    };
    let icon = one(&id.child("icon"));
    let mark = match &icon.widget {
        Widget::Label(mark) => mark.clone(),
        Widget::Symbol(_) => {
            tessera_ui::toolkit::emphasis::notice_icon(store.get(id).and_then(|node| node.symbol))
                .0
                .to_owned()
        }
        _ => panic!("notice symbol"),
    };
    (
        mark,
        icon.style.ink.expect("notice ink"),
        one(id).semantics.name.clone(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_ui::toolkit::component::NodeKind;
    use tessera_ui::toolkit::factory::Position;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui_tables::iced::IcedTable;

    use crate::mirror::MirrorStore;

    const VIEWPORT: Viewport = Viewport {
        size: Size {
            width: 800,
            height: 600,
        },
        compact: false,
    };

    fn measure(_: &TreeNode, width: u32) -> Size {
        Size {
            width: width.min(120),
            height: 20,
        }
    }

    fn english() -> Localizer {
        Localizer::with_locale("en")
    }

    /// A preferences window with two pages; `page_a` also has a row under it.
    fn tree_with_pages() -> (Tree, NodeId, NodeId, NodeId) {
        let window = NodeId::root(Surface::Preferences).child("window");
        let page_a = window.child("page_a");
        let page_b = window.child("page_b");
        let row = page_a.child("row");
        let root = TreeNode::new(window, NodeKind::Window)
            .with_child(
                TreeNode::new(page_a.clone(), NodeKind::Page)
                    .with_child(TreeNode::new(row.clone(), NodeKind::ListRow)),
            )
            .with_child(TreeNode::new(page_b.clone(), NodeKind::Page));
        (
            Tree::new(root).expect("the ids are unique and nested"),
            page_a,
            page_b,
            row,
        )
    }

    #[test]
    fn realizer_drives_the_mirror() {
        let store = MirrorStore::default();
        let mut realizer = Realizer::new(IcedFactory::new(store.clone()));
        let (tree, page_a, _page_b, row) = tree_with_pages();
        draw(
            &mut realizer,
            &tree,
            &IcedTable,
            VIEWPORT,
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            &english(),
            measure,
        )
        .expect("the tree draws");
        assert_eq!(store.len(), 4, "one mirror entry per node");
        assert!(store.get(&row).is_some(), "the row is in the mirror");

        // Removing `page_a` drops its whole subtree (`page_a` + `row`).
        let window = NodeId::root(Surface::Preferences).child("window");
        let page_b = window.child("page_b");
        let smaller = Tree::new(
            TreeNode::new(window, NodeKind::Window)
                .with_child(TreeNode::new(page_b.clone(), NodeKind::Page)),
        )
        .expect("the ids are unique and nested");
        draw(
            &mut realizer,
            &smaller,
            &IcedTable,
            VIEWPORT,
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            &english(),
            measure,
        )
        .expect("the smaller tree draws");
        assert_eq!(store.len(), 2, "the removed page's subtree is gone");
        assert!(
            store.get(&page_a).is_none() && store.get(&row).is_none(),
            "the removed page and its row are gone"
        );
        assert!(store.get(&page_b).is_some(), "the kept page stays");
    }

    #[test]
    fn frames_come_from_solve() {
        // The view frames are the solve frames, in LTR and in RTL.
        for direction in [Direction::Ltr, Direction::Rtl] {
            let store = MirrorStore::default();
            let mut realizer = Realizer::new(IcedFactory::new(store.clone()));
            let (tree, ..) = tree_with_pages();
            let frames = layout::solve(
                &tree,
                &IcedTable,
                VIEWPORT,
                direction,
                &DrawnValues::DEFAULT,
                measure,
            );
            draw(
                &mut realizer,
                &tree,
                &IcedTable,
                VIEWPORT,
                direction,
                &DrawnValues::DEFAULT,
                &english(),
                measure,
            )
            .expect("the tree draws");
            for frame in &frames {
                let node = store.get(&frame.id).expect("a realized node");
                assert_eq!(
                    node.position,
                    Position::Frame(frame.rect),
                    "the view frame is the solve frame"
                );
            }
        }

        // iced does not mirror, so solve mirrors the x for RTL: the window's right edge reflects
        // its left edge about the viewport width.
        let (tree, ..) = tree_with_pages();
        let window = NodeId::root(Surface::Preferences).child("window");
        let ltr = layout::solve(
            &tree,
            &IcedTable,
            VIEWPORT,
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            measure,
        );
        let rtl = layout::solve(
            &tree,
            &IcedTable,
            VIEWPORT,
            Direction::Rtl,
            &DrawnValues::DEFAULT,
            measure,
        );
        let ltr_w = ltr
            .iter()
            .find(|f| f.id == window)
            .expect("the window frame");
        let rtl_w = rtl
            .iter()
            .find(|f| f.id == window)
            .expect("the window frame");
        assert_eq!(
            rtl_w.rect.x + rtl_w.rect.width,
            VIEWPORT.size.width - ltr_w.rect.x,
            "RTL mirrors x across the viewport"
        );
    }
}
