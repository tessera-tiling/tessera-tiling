// SPDX-License-Identifier: GPL-3.0-or-later
//! The prototype parity node dump (`node-dump.v1`): one swept page as its provider realized
//! it, keyed by [`NodeId`] so the Preferences prototype's own dump joins it node by node.
//! Written beside the sweep's invariant check only when `TESSERA_NODE_DUMP_DIR` names a
//! directory; the sweep's verdicts never depend on it.

use std::collections::HashMap;
use std::path::PathBuf;

use serde_json::{Value, json};

use crate::toolkit::component::{NodeKind, Tree, TreeNode};
use crate::toolkit::drawn::DrawnValues;
use crate::toolkit::id::{NodeId, Surface};
use crate::toolkit::names::ColorScheme;

use super::super::{PeerInventory, node_draws_drawn_values};
use super::{SessionState, SweptPage};

/// The variable naming the directory the dumps go to.
const DUMP_DIR: &str = "TESSERA_NODE_DUMP_DIR";

/// Writes the [`node_dump`] of `page` to `<TESSERA_NODE_DUMP_DIR>/<platform>/<page>-<width>-<light|dark>.json`,
/// with the state (`-populated`, `-populated-empty-area`, `-populated-monitors`, `-bases-open`) before
/// `.json`; does nothing when the
/// variable is unset. `tree` is the tree the provider realized (the
/// swept tree, or the one its window shows for the swept section).
pub fn dump_swept_page(
    platform: &str,
    page: &SweptPage,
    tree: &Tree,
    inventory: &impl PeerInventory,
) {
    let Some(dir) = std::env::var_os(DUMP_DIR) else {
        return;
    };
    let dir = PathBuf::from(dir).join(platform);
    std::fs::create_dir_all(&dir).expect("the node dump directory is writable");
    let file = dir.join(format!(
        "{}-{}-{}{}.json",
        page.section.id(),
        page.viewport.size.width,
        scheme_name(page.scheme),
        match page.state {
            SessionState::BrokenConfiguration => "-broken-configuration",
            SessionState::StoppedUnsaved => "-stopped-unsaved",
            SessionState::Fresh => "",
            SessionState::Populated => "-populated",
            SessionState::PopulatedEmptyArea => "-populated-empty-area",
            SessionState::PopulatedMonitors => "-populated-monitors",
            SessionState::MissingIntegration => "-integration",
            SessionState::ShortcutsBasesOpen => "-bases-open",
            SessionState::SaveFailed => "-save-failed",
            SessionState::LayoutSuggestion => "-suggestion",
            SessionState::SwapOffer => "-swap-offer",
            SessionState::RuleEditor => "-rule-editor",
            SessionState::ShortcutCollision => "-collision",
            SessionState::ControlsOff => "-controls-off",
        }
    ));
    let text = serde_json::to_string_pretty(&node_dump(platform, page, tree, inventory))
        .expect("a node dump serializes");
    std::fs::write(file, text).expect("the node dump is written");
}

/// The `node-dump.v1` of the page subtree of `tree`: every node with its parent, sibling index,
/// kind, visibility, rect relative to the page's own frame (so window chrome and scrolling
/// cancel out), resolved text and, for a node that draws from [`DrawnValues`], those values.
/// A node with no peer or a zero-size frame is not visible.
pub fn node_dump(
    platform: &str,
    page: &SweptPage,
    tree: &Tree,
    inventory: &impl PeerInventory,
) -> Value {
    let page_id = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
        .keyed("page", page.section.id());
    let localizer = inventory.localizer();
    let mut parents: HashMap<&NodeId, (&NodeId, usize)> = HashMap::new();
    for node in tree.nodes() {
        for (index, child) in node.children.iter().enumerate() {
            parents.insert(&child.id, (&node.id, index));
        }
    }
    let origin = inventory
        .peer(&page_id)
        .map_or((0, 0), |peer| (peer.rect.x, peer.rect.y));
    let mut subtree = Vec::new();
    let mut pending: Vec<&TreeNode> = tree.get(&page_id).into_iter().collect();
    while let Some(node) = pending.pop() {
        subtree.push(node);
        pending.extend(node.children.iter().rev());
    }
    let nodes: Vec<Value> = subtree
        .into_iter()
        .map(|node| {
            let rect = inventory.peer(&node.id).map(|peer| peer.rect);
            let visible = rect.is_some_and(|rect| rect.width > 0 && rect.height > 0);
            let (parent, index) = parents
                .get(&node.id)
                .map_or((Value::Null, 0), |(parent, index)| {
                    (json!(parent.to_string()), *index)
                });
            json!({
                "id": node.id.to_string(),
                "parent": parent,
                "index": index,
                "kind": format!("{:?}", node.kind),
                "visible": visible,
                "rect": rect.map(|rect| json!({
                    "x": i64::from(rect.x) - i64::from(origin.0),
                    "y": i64::from(rect.y) - i64::from(origin.1),
                    "w": rect.width,
                    "h": rect.height,
                })),
                "text": node.text.as_ref().map(|text| text.resolve(&localizer)),
                "drawn": drawn(node, inventory.drawn(), page.scheme),
            })
        })
        .collect();
    json!({
        "schema": "node-dump.v1",
        "platform": platform,
        "page": page.section.id(),
        "width": page.viewport.size.width,
        "scheme": scheme_name(page.scheme),
        "nodes": nodes,
    })
}

const fn scheme_name(scheme: ColorScheme) -> &'static str {
    match scheme {
        ColorScheme::Light => "light",
        ColorScheme::Dark => "dark",
    }
}

/// The drawn values a node of an application-drawn kind carries: its fill role, border width,
/// corner radius and padding (block, inline). `null` for a native control.
fn drawn(node: &TreeNode, values: &DrawnValues, scheme: ColorScheme) -> Value {
    if !node_draws_drawn_values(node) {
        return Value::Null;
    }
    let (fill, border, radius, padding) = match node.kind {
        NodeKind::Card => {
            let card = values.card;
            let fill = match scheme {
                ColorScheme::Light => card.fill.light,
                ColorScheme::Dark => card.fill.dark,
            };
            (
                Some(format!("{fill:?}")),
                Some(card.border_width),
                Some(card.radius),
                Some([card.padding_block, card.padding_inline]),
            )
        }
        NodeKind::Chip => {
            let chip = values.chip;
            (
                None,
                Some(chip.border_width),
                Some(chip.radius),
                Some([chip.padding_block, chip.padding_inline]),
            )
        }
        NodeKind::Toast => {
            let toast = values.toast;
            (
                None,
                None,
                Some(toast.pill_radius),
                Some([toast.padding_block, toast.padding_start]),
            )
        }
        _ => (None, None, None, None),
    };
    json!({ "fill": fill, "border": border, "radius": radius, "padding": padding })
}
