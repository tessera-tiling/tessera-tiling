// SPDX-License-Identifier: GPL-3.0-or-later
//! The Settings page as the Qt window reads it: where a node is, its JSON and its actions.

use crate::peers::json::{drawn_of, node_json};
use crate::preferences::app::QtApp;
use serde_json::{Map, Value, json};
use tessera_i18n::Localizer;
use tessera_ui::preferences::edit::action_of;
use tessera_ui::preferences::pages::driver::Follow;
use tessera_ui::toolkit::component::{NodeKind, Tree};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::view_model::McpSectionState;

/// The node of the page or of the open question that `id` names.
pub(crate) fn find(app: &QtApp, id: &str) -> Option<NodeId> {
    let controller = app.controller();
    let named = |tree: &Tree| {
        tree.nodes()
            .find(|node| node.id.to_string() == id)
            .map(|node| node.id.clone())
    };
    controller
        .finished_page()
        .and_then(|tree| named(&tree))
        .or_else(|| controller.page()?.dialog().and_then(named))
        .or_else(|| controller.question().and_then(named))
}

/// The trees as QML draws them, with what a node does not carry: the strokes of a Mouse
/// picture and the tiles of a layout, by the key of the node that asks for them.
pub(crate) fn json(app: &QtApp) -> Option<Value> {
    let controller = app.controller();
    let page = controller.page()?;
    let tree = controller.finished_page()?;
    let factory = app.factory();
    let localizer = app.localizer();
    let mcp = McpSectionState::of(&app.model().general);
    Some(json!({
        "tree": node_json(&factory, tree.root()),
        "dialog": app.question_json(),
        "sheet": page.dialog().and_then(|tree| node_json(&app.dialog_factory(), tree.root())),
        "drawn": drawn_of(&factory),
        "actions": actions(&tree, &localizer),
        "mcp": { "on": mcp.on, "title": localizer.text(mcp.title), "detail": localizer.text(mcp.detail), "symbol": format!("{:?}", mcp.symbol).to_lowercase() },
        "result": app.integration_result().map(|(text, failed)| json!({ "text": text, "failed": failed })),
        "busy": app.integration_busy(),
        "follows": page.follows() != Follow::Nothing,
    }))
}

/// What the button of each action row says, by the control id of the row: the tree's text is
/// the row's title, and a button says what it does.
pub(crate) fn actions(tree: &Tree, localizer: &Localizer) -> Map<String, Value> {
    let mut said = Map::new();
    for node in tree.nodes().filter(|node| node.kind == NodeKind::ListRow) {
        let Some(row) = node.id.key("row") else {
            continue;
        };
        if let Some((text, _)) = action_of(row) {
            said.insert(row.to_owned(), Value::from(localizer.text(text)));
        }
    }
    said
}
