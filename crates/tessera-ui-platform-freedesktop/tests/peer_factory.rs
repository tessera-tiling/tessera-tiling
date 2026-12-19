// SPDX-License-Identifier: GPL-3.0-or-later
//! The freedesktop tray's peer inventory and the probe that a change to the tray's
//! structure or to `DrawnValues` reaches what it publishes. The inventory is built
//! from the real SNI tray model this crate publishes: the menu items, the tooltip the icon
//! carries and the icon title, all read from the tree the library declares for the model the app
//! runs.

// The StatusNotifierItem tray exists only where the freedesktop stack does.
#![cfg(target_os = "linux")]

use std::collections::HashMap;

use tessera_i18n::Localizer;
use tessera_ui::thumbnail::layout_thumbnail;
use tessera_ui::toolkit::component::{NodeKind, NodeState, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{Rect, Size, TranslationTable, Viewport};
use tessera_ui::toolkit::names::{ControlSize, Measure, Spacing, Text};
use tessera_ui::toolkit::profile::{Profile, RoleSite};
use tessera_ui::toolkit::tray::{tooltip_text, tray_items, tray_menu};
use tessera_ui::tray::{TrayAction, TrayMenuModel};
use tessera_ui_test_support::conformance::{
    PeerFacts, PeerInventory, assert_names_follow_tree, assert_peers_conform,
};
use tessera_ui_test_support::test_support::{assert_probe_changes_output, poisoned};

/// The kind of native component the freedesktop tray publishes for a node of the tray tree.
#[derive(Clone, Debug, Eq, PartialEq)]
enum SniRole {
    /// The status notifier item as a whole, whose icon carries the tooltip.
    Item,
    /// One entry of the menu it publishes: the label a panel shows, the line that divides two
    /// groups of entries, or the submenu that groups them.
    MenuEntry,
}

/// The table this tray's own rows measure with: the same fixed values every provider's table
/// gives the names, so the resolver frames the tray tree the same way here.
struct Table;

impl TranslationTable for Table {
    fn spacing(&self, _: Spacing) -> u32 {
        8
    }
    fn control_size(&self, _: ControlSize) -> u32 {
        24
    }
    fn text(&self, _: Text) -> u32 {
        16
    }
    fn metric(&self, _: Measure) -> u32 {
        100
    }

    fn rule_row_step(&self) -> u32 {
        self.metric(tessera_ui::toolkit::names::Measure::RuleRowMinHeight)
            + self.metric(tessera_ui::toolkit::names::Measure::Hairline)
    }
    fn one_control(&self, _look: tessera_ui::toolkit::component::Look) -> bool {
        false
    }
    fn row_cards(&self) -> bool {
        false
    }
    fn page_head_in_list(&self) -> bool {
        true
    }
    fn shell_frame(&self, role: tessera_ui::toolkit::layout::ShellFrame) -> u32 {
        match role {
            tessera_ui::toolkit::layout::ShellFrame::PageBlock => 22,
            tessera_ui::toolkit::layout::ShellFrame::TreeGap => {
                self.spacing(tessera_ui::toolkit::names::Spacing::Tight)
            }
            tessera_ui::toolkit::layout::ShellFrame::SelectorMargin
            | tessera_ui::toolkit::layout::ShellFrame::SelectorHeight => 0,
        }
    }
}

/// The freedesktop profile: the tray publishes one status notifier item with a menu of entries.
struct Sni;

impl Profile for Sni {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = SniRole;

    fn role(kind: NodeKind) -> Self::Role {
        match kind {
            NodeKind::TrayMenu => SniRole::Item,
            NodeKind::MenuItem => SniRole::MenuEntry,
            _ => panic!("the tray tree holds only tray nodes"),
        }
    }

    /// The panel draws the item's menu and every entry in it wherever it wants them: this tray
    /// sets no frame for them.
    fn placed_by_system(site: &RoleSite) -> bool {
        matches!(site.kind, NodeKind::TrayMenu | NodeKind::MenuItem)
    }

    fn sidebar_role() -> Self::Role {
        SniRole::MenuEntry
    }
}

const VIEWPORT: Viewport = Viewport {
    size: Size {
        width: 800,
        height: 600,
    },
    compact: false,
};

/// The room the tray's rows are measured in: one line of text per row, whatever the row holds.
fn measure(_: &TreeNode, width: u32) -> Size {
    Size { width, height: 24 }
}

/// The native tree the published item shows, one peer per node of the tray tree, with the
/// tooltip the icon carries as the name of the item itself.
struct Inventory {
    peers: HashMap<NodeId, PeerFacts<SniRole>>,
}

impl PeerInventory for Inventory {
    type Role = SniRole;

    fn peer(&self, id: &NodeId) -> Option<PeerFacts<Self::Role>> {
        self.peers.get(id).cloned()
    }

    fn viewport(&self) -> Viewport {
        VIEWPORT
    }

    fn drawn(&self) -> &DrawnValues {
        &DrawnValues::DEFAULT
    }

    fn measure(&self, node: &TreeNode, width: u32) -> Size {
        measure(node, width)
    }

    fn tolerance(&self) -> u32 {
        0
    }

    fn localizer(&self) -> Localizer {
        Localizer::with_locale("en")
    }
}

/// The tray tree the library publishes for `model`, as the app runs it.
fn model() -> TrayMenuModel {
    TrayMenuModel::new(
        true,
        tessera_core::layout::LayoutId::Tall,
        vec![
            tessera_core::layout::LayoutId::Tall,
            tessera_core::layout::LayoutId::Wide,
        ],
    )
}

fn tree() -> Tree {
    tray_menu(&model())
}

/// The peers the published tray shows for the nodes of `tree`: the menu entries it publishes,
/// the tooltip the icon carries and the icon title, walked in the order a panel reads them.
/// The panel places the menu and its entries, so they carry no frame of their own.
fn peers_of(tree: &Tree) -> Inventory {
    let localizer = Localizer::with_locale("en");
    let items = tray_items(tree, &localizer);
    let no_frame = Rect {
        x: 0,
        y: 0,
        width: 0,
        height: 0,
    };
    let mut peers = HashMap::new();
    peers.insert(
        tree.root().id.clone(),
        PeerFacts {
            role: SniRole::Item,
            accessible_name: tooltip_text(tree, &localizer),
            rect: no_frame,
            state: NodeState::None,
            selected: None,
            enabled: true,
        },
    );
    for (node, item) in tree.root().children.iter().zip(&items) {
        peers.insert(
            node.id.clone(),
            PeerFacts {
                role: SniRole::MenuEntry,
                accessible_name: item.label.clone(),
                rect: no_frame,
                state: if item.checked {
                    NodeState::Checked(true)
                } else if item.submenu.is_empty() && node.state != NodeState::None {
                    node.state.clone()
                } else {
                    NodeState::None
                },
                selected: None,
                enabled: item.enabled,
            },
        );
        for (child, sub) in node.children.iter().zip(&item.submenu) {
            peers.insert(
                child.id.clone(),
                PeerFacts {
                    role: SniRole::MenuEntry,
                    accessible_name: sub.label.clone(),
                    rect: no_frame,
                    state: if sub.checked {
                        NodeState::Checked(true)
                    } else if sub.submenu.is_empty() && child.state != NodeState::None {
                        child.state.clone()
                    } else {
                        NodeState::None
                    },
                    selected: None,
                    enabled: sub.enabled,
                },
            );
        }
    }
    Inventory { peers }
}

#[test]
fn the_tray_the_library_publishes_conforms_to_the_tree_it_declared() {
    let tree = tree();
    assert_peers_conform::<Sni>(&tree, &Table, &peers_of(&tree));
    let poisoned = poisoned(&tree);
    assert_names_follow_tree(
        "tessera-ui-platform-freedesktop",
        &poisoned,
        &peers_of(&poisoned),
    );
}

/// What the tray publishes for `tree` with `drawn`: every menu entry a panel would read, at
/// whatever depth the menu nests it, with the thumbnail of each layout choice beside it, which
/// is the one thing `DrawnValues` feeds.
fn realized(tree: &Tree, drawn: &DrawnValues) -> Vec<(NodeId, Vec<String>)> {
    let localizer = Localizer::with_locale("en");
    let items = tray_items(tree, &localizer);
    let mut out = vec![(tree.root().id.clone(), vec![tooltip_text(tree, &localizer)])];
    for (node, item) in tree.root().children.iter().zip(&items) {
        walk_item(node, item, drawn, &mut out);
    }
    out
}

fn walk_item(
    node: &TreeNode,
    item: &tessera_ui::tray::TrayMenuItem,
    drawn: &DrawnValues,
    out: &mut Vec<(NodeId, Vec<String>)>,
) {
    let thumb = item
        .layout
        .and_then(|layout| layout_thumbnail(layout, drawn))
        .map(|thumbnail| {
            // The size alone can stay the same; the pixels carry the drawn colours.
            format!("{:x?}", thumbnail.rgba)
        })
        .unwrap_or_default();
    out.push((node.id.clone(), vec![item.label.clone(), thumb]));
    for (child, sub) in node.children.iter().zip(&item.submenu) {
        walk_item(child, sub, drawn, out);
    }
}

#[test]
fn a_change_to_the_tray_structure_or_the_drawn_values_reaches_what_it_publishes() {
    let tree = tree();
    // A different structure: the status line of the tree is its first child, so another model
    // words it and the tooltip differently without touching a drawn value.
    let other = tray_menu(&TrayMenuModel::new(
        false,
        tessera_core::layout::LayoutId::Wide,
        vec![tessera_core::layout::LayoutId::Tall],
    ));

    let base = realized(&tree, &DrawnValues::DEFAULT);
    let wide = base
        .iter()
        .find(|(id, _)| format!("{id:?}").contains("layout-wide"))
        .expect("the wide choice is published");
    assert!(
        wide.1.len() > 1 && wide.1[1].len() > 100,
        "the wide choice publishes its thumbnail: {:?}",
        wide.1
    );
    let unchanged: Vec<NodeId> = realized(&tree, &DrawnValues::DEFAULT)
        .into_iter()
        .filter(|(id, _)| {
            // Only the layout choices draw a thumbnail from `DrawnValues`; every other entry
            // publishes the same thing whatever the drawn values are.
            tree.get(id).is_none_or(|node| {
                !matches!(
                    node.action,
                    Some(TrayAction::SelectLayout(
                        tessera_core::layout::LayoutId::Tall | tessera_core::layout::LayoutId::Wide
                    ))
                )
            })
        })
        .map(|(id, _)| id)
        .collect();

    assert_probe_changes_output(realized, &tree, &other, &unchanged);
}
