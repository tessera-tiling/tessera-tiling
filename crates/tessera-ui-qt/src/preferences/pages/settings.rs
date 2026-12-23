// SPDX-License-Identifier: GPL-3.0-or-later
//! The Settings page as the Qt window reads it: where a node is, its JSON and its actions.

use crate::peers::json::{drawn_of, node_json};
use crate::preferences::app::QtApp;
use serde_json::{Map, Value, json};
use tessera_i18n::Localizer;
use tessera_ui::preferences::edit::action_of;
use tessera_ui::preferences::pages::driver::{Follow, PreferencesPage};
use tessera_ui::toolkit::component::{NodeKind, Tree};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::view_model::McpSectionState;

/// The node of the page, its editor or the open question that `id` names.
pub(crate) fn find(app: &QtApp, id: &str) -> Option<NodeId> {
    let controller = app.controller();
    find_in(
        &controller.finished_page()?,
        controller
            .question()
            .or_else(|| controller.page().and_then(editor_dialog)),
        id,
    )
}

fn editor_dialog(page: &dyn PreferencesPage) -> Option<&Tree> {
    page.dialog()
}

pub(crate) fn editor_json(app: &QtApp, page: &dyn PreferencesPage) -> Option<Value> {
    node_json(&app.dialog_factory(), editor_dialog(page)?.root())
}

fn find_in(page: &Tree, dialog: Option<&Tree>, id: &str) -> Option<NodeId> {
    let named = |tree: &Tree| {
        tree.nodes()
            .find(|node| node.id.to_string() == id)
            .map(|node| node.id.clone())
    };
    named(page).or_else(|| dialog.and_then(named))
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
        "editor": editor_json(app, page),
        "focus": app.heard().focus,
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

#[test]
fn contributed_page_sheet() {
    tessera_ui_test_support::test_support::extension::assert_page_sheet(|page| {
        let sheet = page.dialog()?.root();
        find_in(
            page.tree(),
            editor_dialog(page),
            &sheet.id.child("close").to_string(),
        )?;
        Some(sheet.clone())
    });
}
