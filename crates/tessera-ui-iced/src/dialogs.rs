// SPDX-License-Identifier: GPL-3.0-or-later
//! The modal question and the sheet over the preferences window: the core's
//! `DialogsState` holds the open one, the iced factory realizes its tree into a mirror of its
//! own, and the painter draws that mirror in a window of its own.
//! The viewport follows the form dialog dimensions of the core.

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

pub(crate) const SIZE: (u32, u32) = {
    use tessera_ui::toolkit::{design_values::DesignValues, names::Measure};
    (
        DesignValues::metric(Measure::FormDialogWidth).expect("form width"),
        DesignValues::metric(Measure::FormDialogMinHeight).expect("form height"),
    )
};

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
    let mut items = surface_draw::plan(store, Surface::Preferences);
    for item in &mut items {
        if let Some(node) = tree.get(&item.id)
            && node.layout.scrolls
        {
            item.style.scrolls = true;
        }
    }
    items
}
