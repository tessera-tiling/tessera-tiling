// SPDX-License-Identifier: GPL-3.0-or-later
//! The Settings page as the Qt window reads it: where a node is, its JSON and its actions.

use crate::peers::json::{drawn_json, node_json};
use crate::preferences::app::QtApp;
use serde_json::{Map, Value, json};
use tessera_i18n::Localizer;
use tessera_ui::preferences::edit::action_of;
use tessera_ui::preferences::pages::driver::{Follow, PreferencesPage, active_sheet};
use tessera_ui::toolkit::component::{NodeKind, Symbol, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::Rect;
use tessera_ui::view_model::McpSectionState;

/// The node of the page, its editor or the open question that `id` names.
pub(crate) fn find(app: &QtApp, id: &str) -> Option<NodeId> {
    let controller = app.controller();
    find_in(
        &controller.finished_page()?,
        active_sheet(controller.question(), controller.page()),
        id,
    )
}

pub(crate) fn editor_json(app: &QtApp, page: &dyn PreferencesPage) -> Option<Value> {
    node_json(
        &app.dialog_factory(),
        active_sheet(None, Some(page))?.root(),
    )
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
    let mcp_art = mcp_art(mcp.symbol, factory.picture_values(), &localizer);
    *factory.symbol_scope.borrow_mut() = mcp_art.clone();
    use tessera_ui::toolkit::component::settings::{
        first_settings_button, settings_block, settings_group_is_line,
    };
    let blocks: Map<String, Value> = tree
        .root()
        .children
        .iter()
        .map(|node| {
            let block = format!("{:?}", settings_block(node)).to_lowercase();
            (node.id.to_string(), block.into())
        })
        .collect();
    let grouping: Map<String, Value> = tree
        .nodes()
        .filter_map(|node| {
            let first = first_settings_button(node);
            let line = (node.kind == NodeKind::ListRow || !node.children.is_empty())
                && settings_group_is_line(
                    node,
                    factory
                        .record(&node.id)
                        .and_then(|part| part.text)
                        .is_some_and(|text| !text.is_empty()),
                );
            (line || first.is_some()).then(|| {
                (
                    node.id.to_string(),
                    json!({"line": line, "button": first.map(|child| child.id.to_string())}),
                )
            })
        })
        .collect();
    Some(json!({
        "tree": node_json(&factory, tree.root()),
        "blocks": blocks,
        "grouping": grouping,
        "dialog": app.question_json(),
        "editor": editor_json(app, page),
        "focus": app.heard().focus,
        "drawn": drawn_json(&factory.picture_values()),
        "actions": actions(&tree, &localizer),
        "mcp": { "on": mcp.on, "title": localizer.text(mcp.title), "weight": tessera_ui::preferences::pages::notices::TITLE_WEIGHT.css(), "detail": localizer.text(mcp.detail), "symbol": format!("{:?}", mcp.symbol).to_lowercase() },
        "mcpArt": mcp_art,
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
            active_sheet(None, Some(page)),
            &sheet.id.child("close").to_string(),
        )?;
        Some(sheet.clone())
    });
}

/// The raster of the MCP band's mark: the core states it outside the page tree.
fn mcp_art(
    symbol: Symbol,
    drawn: DrawnValues,
    localizer: &Localizer,
) -> Option<crate::symbols::SymbolArt> {
    let node = TreeNode::new(
        NodeId::root(Surface::Preferences).child("mcp-mark"),
        NodeKind::Info,
    )
    .with_symbol(symbol);
    crate::symbols::publish(&ResolvedNode::of(
        &node,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        }),
        localizer,
        std::rc::Rc::new(drawn),
    ))
}
