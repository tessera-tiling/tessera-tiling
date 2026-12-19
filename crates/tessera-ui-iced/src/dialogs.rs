// SPDX-License-Identifier: GPL-3.0-or-later
//! The modal question and the sheet over the preferences window: the core's
//! `DialogsState` holds the open one, the iced factory realizes its tree into a mirror of its
//! own, and the painter draws that mirror in a window of its own.
//! shortcut: the window is a fixed 520 x 420 px; size it from the solved root frame when a
//! sheet (the add-to-cycle catalog) needs more.

use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::Surface;
use tessera_ui::toolkit::layout::{Direction, Size, Viewport};
use tessera_ui::toolkit::realize::Realizer;
use tessera_ui_tables::iced::IcedTable;

use crate::factory::IcedFactory;
use crate::mirror::MirrorStore;
use crate::surface_draw::{self, Item};
use crate::view;

pub(crate) const SIZE: (u32, u32) = (520, 420);

/// Places `tree` in the dialog window and returns what the painter draws.
pub(crate) fn paint_tree(
    realizer: &mut Realizer<IcedFactory>,
    store: &MirrorStore,
    tree: &Tree,
    drawn: &DrawnValues,
    localizer: &Localizer,
) -> Vec<Item> {
    let viewport = Viewport {
        size: Size {
            width: SIZE.0,
            height: SIZE.1,
        },
        compact: false,
    };
    let realized = view::draw(
        realizer,
        tree,
        &IcedTable,
        viewport,
        Direction::Ltr,
        drawn,
        localizer,
        |node, width| crate::preferences::measure(node, width, localizer),
    );
    debug_assert!(realized.is_ok(), "the dialog realizes: {realized:?}");
    surface_draw::plan(store, Surface::Preferences)
}
