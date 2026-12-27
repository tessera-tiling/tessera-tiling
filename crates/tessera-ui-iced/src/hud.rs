// SPDX-License-Identifier: GPL-3.0-or-later
//! The iced HUD surface carries the placement handed over by the session.

use std::time::Duration;

use tessera_core::geometry::Rect;
use tessera_ui::hud::{HudPlacement, HudSurface};
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::peers::Peer;

use crate::mirror::{IcedPeer, MirrorStore};

/// The HUD surface peer: a mirror-backed node that also satisfies [`HudSurface`].
pub struct IcedHud {
    record: IcedPeer,
    placement: HudPlacement,
}

impl IcedHud {
    pub(crate) fn new(node: &ResolvedNode, store: &MirrorStore) -> Self {
        Self {
            record: IcedPeer::new(node, store),
            placement: HudPlacement::Surface,
        }
    }

    /// The peer with `placement` instead of the default `Surface`.
    #[must_use]
    pub fn with_placement(mut self, placement: HudPlacement) -> Self {
        self.placement = placement;
        self
    }
}

impl Peer for IcedHud {
    fn update(&mut self, node: &ResolvedNode) {
        self.record.update(node);
    }
    fn move_to(&mut self, index: usize) {
        self.record.move_to(index);
    }
    fn remove(&mut self) {
        self.record.remove();
    }
}

impl HudSurface for IcedHud {
    // shortcut: Task 4 Step 6 — the iced HUD is an in-window overlay, not a
    // compositing surface; the placement is honest, the window lands then.
    fn show(&self, _tree: &Tree) {}
    fn destroy(&self) {}
    fn set_timeout(&self, _timeout: Duration) {}
    fn placement(&self) -> HudPlacement {
        self.placement
    }
    fn place_within(&self, _area: Rect) {}
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::*;
    use tessera_i18n::Localizer;
    use tessera_ui::hud::UNOPENED_WINDOW;
    use tessera_ui::toolkit::component::{NodeKind, TreeNode};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::factory::{Position, ResolvedNode};
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::Rect as LayoutRect;

    fn resolved() -> ResolvedNode {
        let node = TreeNode::new(
            NodeId::root(Surface::Preferences).child("hud"),
            NodeKind::Hud,
        );
        ResolvedNode::of(
            &node,
            None,
            0,
            Position::Frame(LayoutRect {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            }),
            &Localizer::with_locale("en"),
            Rc::new(DrawnValues::DEFAULT),
        )
    }

    /// The peer defaults to `Surface` and carries an explicit placement.
    #[test]
    fn hud_peer_carries_its_placement() {
        let store = MirrorStore::new();
        let node = resolved();
        let hud = IcedHud::new(&node, &store);
        assert_eq!(hud.placement(), HudPlacement::Surface);
        let windowed = IcedHud::new(&node, &store)
            .with_placement(HudPlacement::WindowManager(UNOPENED_WINDOW));
        assert_eq!(
            windowed.placement(),
            HudPlacement::WindowManager(UNOPENED_WINDOW)
        );
        assert!(store.get(&node.id).is_some(), "the HUD node is mirrored");
    }
}
