// SPDX-License-Identifier: GPL-3.0-or-later
//! The modal question and the sheet over the preferences window: the core's
//! `DialogsState` holds the open one, the iced factory realizes its tree into a mirror of its
//! own, and the painter draws that mirror in a window of its own.
//! shortcut: the window has the width of a form dialog; read the width of the solved root when a
//! sheet needs more.

use tessera_i18n::Localizer;
use tessera_ui::preferences::pages::dialogs::{DIALOG_HEAD_KEY, FOOTER_KEY, insert_dialog_heading};
use tessera_ui::toolkit::component::{Level, NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::Surface;
use tessera_ui::toolkit::layout::{
    self, ANSWERS_KEY, Direction, Size, TranslationTable as _, Viewport, container_hints,
};
use tessera_ui::toolkit::names::Color;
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

/// Gives the dialog its neutral chrome and lays out the answer line at the available width.
fn with_lines(tree: &Tree, width: u32, localizer: &Localizer, drawn: &DrawnValues) -> Tree {
    let mut root = tree.root().clone();
    if !insert_dialog_heading(&mut root, drawn) {
        return tree.clone();
    }
    layout::answer_lines(&mut root, width, &IcedTable, drawn, |node, room| {
        crate::preferences::measure(node, room, localizer).width
    });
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
    width: Option<u32>,
    most: u32,
) -> Painted {
    let width = width.unwrap_or(SIZE.0);
    let tree = &with_lines(tree, width, localizer, drawn);
    let viewport = |height| Viewport {
        size: Size { width, height },
        compact: false,
    };
    let least = SIZE.1.min(most);
    let measure = |node: &TreeNode, width: u32| {
        if node.kind == NodeKind::Button && node.id.key(ANSWERS_KEY).is_some() {
            let pad = iced::widget::button::DEFAULT_PADDING;
            let inline = (pad.left + pad.right) as u32;
            let room = width.saturating_sub(inline).max(1);
            let mut size = crate::preferences::measure(node, room, localizer);
            size.width = size.width.min(width);
            size.height += (pad.top + pad.bottom) as u32;
            size
        } else {
            crate::preferences::measure(node, width, localizer)
        }
    };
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
    let gap = container_hints(tree.root(), false, drawn)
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
    surface_draw::set_order(&mut items, tree);
    for item in &mut items {
        if !matches!(item.widget, surface_draw::Widget::Button(_)) {
            continue;
        }
        let line = if let Some(key) = item.id.key(ANSWERS_KEY) {
            item.style.wrap_answer = true;
            if tree.root().level == Level::Failure && item.style.fill.is_some() {
                item.style.fill = Some(Color::Danger);
            }
            root.keyed(ANSWERS_KEY, key)
        } else {
            root.child(DIALOG_HEAD_KEY)
        };
        if let Some(declared) = item.id.moved(&line, root) {
            item.id = declared;
        }
    }
    (items, (width, height))
}
