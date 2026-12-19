// SPDX-License-Identifier: GPL-3.0-or-later
//! The HUD surface double the HUD suites share: it records what the root tells it.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;
use tessera_core::geometry::Rect;
use tessera_ui::hud::{HudPlacement, HudSurface};
use tessera_ui::toolkit::component::Tree;

/// One call the root made on a surface.
#[derive(Clone, Debug, PartialEq)]
pub enum Told {
    PlacedWithin(Rect),
    Shown,
}

/// What the surface was told, in order.
pub type Log = Rc<RefCell<Vec<Told>>>;

/// The cards a surface showed, in order.
pub type Cards = Rc<RefCell<Vec<Tree>>>;

/// A surface of `placement` that appends every placement and card to its logs.
pub struct RecordingSurface {
    placement: HudPlacement,
    log: Log,
    cards: Cards,
}

impl RecordingSurface {
    pub fn new(placement: HudPlacement) -> (Self, Log, Cards) {
        let (log, cards) = (Log::default(), Cards::default());
        let surface = Self {
            placement,
            log: Rc::clone(&log),
            cards: Rc::clone(&cards),
        };
        (surface, log, cards)
    }
}

impl HudSurface for RecordingSurface {
    fn show(&self, tree: &Tree) {
        self.log.borrow_mut().push(Told::Shown);
        self.cards.borrow_mut().push(tree.clone());
    }
    fn destroy(&self) {}
    fn set_timeout(&self, _timeout: Duration) {}
    fn placement(&self) -> HudPlacement {
        self.placement
    }
    fn place_within(&self, area: Rect) {
        self.log.borrow_mut().push(Told::PlacedWithin(area));
    }
}
