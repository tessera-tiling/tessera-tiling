// SPDX-License-Identifier: GPL-3.0-or-later
//! The About page as the Qt window reads it: whether it is shown and where a node of it is.

use crate::preferences::app::QtApp;
use tessera_ui::SectionId;
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::id::NodeId;

/// Whether the page of the controller is the About page.
pub(crate) fn shown(app: &QtApp) -> bool {
    app.controller()
        .page()
        .is_some_and(|page| page.section() == SectionId::About)
}

/// The node of the open question or of the About page that `id` names.
pub(crate) fn find(app: &QtApp, id: &str) -> Option<NodeId> {
    let controller = app.controller();
    let named = |tree: &Tree| {
        tree.nodes()
            .find(|node| node.id.to_string() == id)
            .map(|node| node.id.clone())
    };
    controller
        .question()
        .and_then(named)
        .or_else(|| controller.page().and_then(|page| named(page.tree())))
}
