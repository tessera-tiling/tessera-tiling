// SPDX-License-Identifier: GPL-3.0-or-later
//! The card of the notice, shown in the panel the surface owns.

use std::rc::Rc;

use objc2_app_kit::NSStackView;
use tessera_ui::toolkit::component::NodeKind;
use tessera_ui::toolkit::factory::ResolvedNode;

use super::factory::AppKitFactory;
use crate::hud::HudWindow;

impl AppKitFactory {
    /// The card of the notice: the stack of the node, in the panel the surface shows.
    pub(super) fn realize_hud(&mut self, node: &ResolvedNode) -> HudWindow {
        let peer = self.container(node, NodeKind::Hud);
        // The native object of the node is the panel the surface owns, not its stack: the
        // record says so, like the other surfaces of this crate that own their window.
        if let Some(record) = self.scene.borrow_mut().made.last_mut() {
            record.object = None;
            record.ax_role = None;
        }
        let stack = self
            .view_of(&node.id)
            .and_then(|view| view.downcast::<NSStackView>().ok())
            .expect("a container is a stack");
        let localizer = self.localizer.clone().unwrap_or_else(|| {
            Rc::new(tessera_i18n::Localizer::with_locale(
                tessera_i18n::FALLBACK_LOCALE,
            ))
        });
        HudWindow::new(self.mtm, localizer, stack, &node.drawn.hud, Box::new(peer))
    }
}
