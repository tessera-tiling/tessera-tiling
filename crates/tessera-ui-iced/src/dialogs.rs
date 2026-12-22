// SPDX-License-Identifier: GPL-3.0-or-later
//! The modal question and the sheet over the preferences window: the core's
//! `DialogsState` holds the open one, the iced factory realizes its tree into a mirror of its
//! own, and the painter draws that mirror in a window of its own.
//! shortcut: the window is always 520 px wide; read the width of the solved root when a sheet
//! needs more.

use tessera_i18n::Localizer;
use tessera_ui::preferences::pages::dialogs::FOOTER_KEY;
use tessera_ui::toolkit::component::{Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::Surface;
use tessera_ui::toolkit::layout::{self, Direction, Size, TranslationTable as _, Viewport};
use tessera_ui::toolkit::realize::Realizer;
use tessera_ui_tables::iced::IcedTable;

use crate::factory::IcedFactory;
use crate::mirror::MirrorStore;
use crate::surface_draw::{self, Item};
use crate::view;

/// The width of the dialog window, and the least height it opens with.
const SIZE: (u32, u32) = (520, 420);

/// What the painter draws in the dialog window, and the size the window opens with.
pub(crate) type Painted = (Vec<Item>, (u32, u32));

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
    let viewport = |height| Viewport {
        size: Size {
            width: SIZE.0,
            height,
        },
        compact: false,
    };
    let measure = |node: &TreeNode, width| crate::preferences::measure(node, width, localizer);
    let frames = layout::solve(
        tree,
        &IcedTable,
        viewport(SIZE.1),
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
        .map_or(SIZE.1, |footer| {
            (SIZE.1 + (form + gap).saturating_sub(footer.rect.y)).min(most.max(SIZE.1))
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
    (
        surface_draw::plan(store, Surface::Preferences),
        (SIZE.0, height),
    )
}
