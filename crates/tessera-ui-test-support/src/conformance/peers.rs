// SPDX-License-Identifier: GPL-3.0-or-later
//! Peer conformance: what the native tree of a library shows must be what the neutral tree
//! declared. The library fills a [`PeerInventory`] from its real widget, AT-SPI, AX or UIA
//! tree; [`assert_peers_conform`] compares it with the tree, the library's own
//! [`Profile`] and the frames [`solve`] gives with the library's table.

use std::collections::{HashMap, HashSet};
use std::fmt::Debug;

use tessera_i18n::Localizer;

use crate::toolkit::component::{NodeKind, NodeState, Tree, TreeNode};
use crate::toolkit::drawn::DrawnValues;
use crate::toolkit::id::NodeId;
use crate::toolkit::layout::{
    Direction, Rect, Region, Size, TranslationTable, Viewport, direction_of, names_itself,
    solve_with_last_lines,
};
use crate::toolkit::profile::{Profile, RoleSite};

mod probe;
mod provided;
use probe::within;
pub use probe::{
    Realized, assert_names_follow_tree, assert_probe_follows, assert_tolerance_ratchet,
    draws_drawn_values, node_draws_drawn_values, realized_from_inventory, unchanged_by_probe,
};
pub use provided::{
    CONFORMANCE_COLOR, ProvidedNode, assert_provider_repeats_no_core_value,
    broken_configuration_tree, contributed_page_tree, control_and_rule_form_tree,
    integration_page_tree, layout_suggestion_page_tree,
};

/// What a native object reports about the node it realizes.
#[derive(Clone, Debug)]
pub struct PeerFacts<R> {
    /// The native component role the library reports.
    pub role: R,
    /// The name an assistive technology reads, as the library handed it over.
    pub accessible_name: String,
    /// Where the object sits, in logical pixels, in the surface's coordinates.
    pub rect: Rect,
    /// The value the widget shows: a switch or the "Here" mark on or off, a fold open or
    /// closed, an entry's text, a number. [`NodeState::None`] for a node with none.
    /// A number with a knob shows its value, range, draft and step. A box-only number
    /// ([`TreeNode::box_only`]) has no knob, so it shows no step: the library reports
    /// `step: 0`. Its box shows one text, the value or the draft in its place
    /// ([`NumberState::shown_text`](crate::toolkit::component::NumberState::shown_text)):
    /// the library reports a text that is not the value in the range as the draft.
    pub state: NodeState,
    /// The index of the option a choice shows as chosen.
    pub selected: Option<usize>,
    /// Whether the widget accepts input.
    pub enabled: bool,
}

/// The native tree of one library, read back after it realized a tree.
pub trait PeerInventory {
    /// The reason this provider cannot yet draw this exact node. Empty by default.
    fn known_gap(&self, _id: &NodeId) -> Option<&'static str> {
        None
    }

    /// How the library names a native component; [`Profile::Role`] of its profile.
    type Role;

    /// The object realizing `id`, or `None` when there is none.
    fn peer(&self, id: &NodeId) -> Option<PeerFacts<Self::Role>>;
    /// The room the tree was realized in.
    fn viewport(&self) -> Viewport;
    /// The way text and controls run. The core resolves it from the negotiated locale, so a
    /// library mirrors natively what this says; one that laid the surface out in another
    /// direction reports that one.
    fn direction(&self) -> Direction {
        direction_of(&self.localizer())
    }
    /// What the library draws with, as the realization gave it: a card is padded and
    /// margined by it.
    fn drawn(&self) -> &DrawnValues;
    /// The intrinsic size the toolkit measures (E3): the same `measure` the library gave
    /// when it realized the tree.
    fn measure(&self, node: &TreeNode, width: u32) -> Size;
    /// How far a position may drift from the solved one: the rounding of the E3 measures.
    fn tolerance(&self) -> u32;
    /// Whether the library realized `inner` inside the peer of its sibling `outer`, composing
    /// the two into one native component (a unit joined to the line of its number): their
    /// frames overlap and keep no order by construction.
    fn nests(&self, _outer: &NodeId, _inner: &NodeId) -> bool {
        false
    }
    /// The size of the last line of `node`'s text wrapped at `width`, as the library's text
    /// engine breaks it; `None` when the library reports no lines, so no inline phrase runs on.
    fn last_line(&self, _node: &TreeNode, _width: u32) -> Option<Size> {
        None
    }
    /// The localizer of the realization, to read the expected accessible names.
    fn localizer(&self) -> Localizer;
}

fn expected_peers(
    tree: &Tree,
    table: &impl TranslationTable,
    inventory: &impl PeerInventory,
) -> impl Iterator<Item = (NodeId, Option<Rect>)> {
    let frames = solve_with_last_lines(
        tree,
        table,
        inventory.viewport(),
        inventory.direction(),
        inventory.drawn(),
        |node, width| inventory.measure(node, width),
        &|node, width| inventory.last_line(node, width),
    );
    // The parts of a node the library realizes as one control (the segments of a segmented
    // control) have no frame: their peers are checked like any other, but not their place.
    let parts: Vec<(NodeId, Option<Rect>)> = frames
        .iter()
        .filter_map(|frame| tree.get(&frame.id))
        .filter(|node| table.one_control(node.look))
        .flat_map(|node| node.children.iter().map(|child| (child.id.clone(), None)))
        .collect();
    let placed = frames.into_iter().map(|frame| (frame.id, Some(frame.rect)));
    placed.chain(parts)
}

fn absence(id: &NodeId, drawn: bool, reason: Option<&str>) -> Option<String> {
    match (drawn, reason.filter(|text| !text.trim().is_empty())) {
        (true, Some(reason)) => Some(format!("{id:?}: listed gap is drawn ({reason})")),
        (false, None) => Some(format!("{id:?}: no native peer")),
        _ => None,
    }
}

/// Checks coverage on a swept window whose toolkit places its own controls.
pub fn drawn_violations(
    tree: &Tree,
    table: &impl TranslationTable,
    inventory: &impl PeerInventory,
) -> Vec<String> {
    expected_peers(tree, table, inventory)
        .filter_map(|(id, _)| absence(&id, inventory.peer(&id).is_some(), inventory.known_gap(&id)))
        .collect()
}

/// Every way `inventory` differs from what `tree` declares; empty when it conforms.
/// A node the compact form hides has no frame and needs no peer. Every other node needs one,
/// so a library that leaves out a row, a fold, the "Here" mark, an empty-list text or a
/// follow switch is reported here, once for all libraries.
/// A surface that opens on demand (a node in [`Region::Overlay`] and what is under it) has its
/// peer, role, name and values held, but no place until a session shows it. A node
/// [`Profile::placed_by_system`] names (the tray menu, the desktop notification) has its peer,
/// role, name and values held too, but the operating system, not the library, places it: no
/// frame and no position are compared.
pub fn peer_violations<P>(
    tree: &Tree,
    table: &impl TranslationTable,
    inventory: &impl PeerInventory<Role = P::Role>,
) -> Vec<String>
where
    P: Profile,
    P::Role: Debug + PartialEq,
{
    let localizer = inventory.localizer();
    let tolerance = inventory.tolerance();
    let mut violations = Vec::new();
    let mut on_demand = HashSet::new();
    collect_on_demand(tree.root(), false, &mut on_demand);
    let parents: HashMap<&NodeId, NodeKind> = tree
        .nodes()
        .flat_map(|node| {
            node.children
                .iter()
                .map(move |child| (&child.id, node.kind))
        })
        .collect();
    for (id, rect) in expected_peers(tree, table, inventory) {
        let Some(node) = tree.get(&id) else {
            continue;
        };
        let peer = inventory.peer(&id);
        violations.extend(absence(&id, peer.is_some(), inventory.known_gap(&id)));
        let Some(peer) = peer else {
            continue;
        };
        let site = RoleSite::of_tree(node, parents.get(&node.id).copied());
        let role = P::role_at(&site);
        if peer.role != role {
            violations.push(format!(
                "{id:?}: role is {:?}, the profile says {role:?}",
                peer.role
            ));
        }
        let name = node
            .accessible_name
            .as_ref()
            .or(node.text.as_ref().filter(|_| names_itself(node.kind)));
        if let Some(name) = name {
            let expected = name.resolve(&localizer);
            if peer.accessible_name != expected {
                violations.push(format!(
                    "{id:?}: accessible name is {:?}, expected {expected:?}",
                    peer.accessible_name
                ));
            }
        }
        if !shows(node, &peer.state) {
            violations.push(format!(
                "{id:?}: shows {:?}, the tree declares {:?}",
                peer.state, node.state
            ));
        }
        if peer.selected != node.selected {
            violations.push(format!(
                "{id:?}: chosen option is {:?}, the tree declares {:?}",
                peer.selected, node.selected
            ));
        }
        if peer.enabled != node.enabled {
            violations.push(format!(
                "{id:?}: enabled is {}, the tree declares {}",
                peer.enabled, node.enabled
            ));
        }
        // The operating system places a system-placed node, so the library set no frame for
        // it and there is no frame to compare; nor is there one for the part of a control.
        if let Some(rect) = rect
            && !P::placed_by_system(&site)
            && !on_demand.contains(&id)
            && !within(peer.rect, rect, tolerance)
        {
            violations.push(format!(
                "{id:?}: placed at {:?}, the resolver says {rect:?} (tolerance {tolerance})",
                peer.rect
            ));
        }
    }
    check_tool_row_descriptions(tree, inventory, &mut violations);
    violations
}

fn check_tool_row_descriptions(
    tree: &Tree,
    inventory: &impl PeerInventory,
    violations: &mut Vec<String>,
) {
    for node in tree.nodes() {
        if node.kind == NodeKind::Group && node.id.to_string().contains(".tool-row.") {
            let chip = node.children.iter().find(|c| c.kind == NodeKind::Chip);
            let note = node.children.iter().find(|c| c.kind == NodeKind::Note);
            if let (Some(c), Some(n)) = (chip, note) {
                if !c.described_by.contains(&n.id) {
                    violations.push(format!(
                        "{:?}: tool-row chip {:?} is not described_by note {:?}",
                        node.id, c.id, n.id
                    ));
                }
                if inventory.peer(&n.id).is_none() {
                    violations.push(format!(
                        "{:?}: tool-row description note {:?} has no native peer",
                        node.id, n.id
                    ));
                }
            }
        }
    }
}

/// Fills `out` with the nodes that have no place until a session opens them: a node that
/// declares itself [`Region::Overlay`] (the search popup, a dialog, a sheet, a toast), and
/// everything under it. `over` says an ancestor is one.
fn collect_on_demand<'a>(node: &'a TreeNode, over: bool, out: &mut HashSet<&'a NodeId>) {
    let over = over || node.layout.region == Region::Overlay;
    if over {
        out.insert(&node.id);
    }
    for child in &node.children {
        collect_on_demand(child, over, out);
    }
}

/// Whether `shown` is what the component `node` declares shows: [`TreeNode::state`]. A
/// box-only number has no knob to move by a step, so it shows step 0, and its box shows one
/// text: the value, or the draft in its place. Beside a draft the box shows no value, so the
/// value is not compared then.
fn shows(node: &TreeNode, shown: &NodeState) -> bool {
    match (&node.state, shown) {
        (NodeState::Number(declared), NodeState::Number(shown)) if node.box_only => {
            (shown.low, shown.high, shown.step, shown.shown_text())
                == (declared.low, declared.high, 0, declared.shown_text())
        }
        (declared, shown) => declared == shown,
    }
}

/// Panics, naming every node that has no native peer, the wrong role, the wrong accessible
/// name, the wrong value (a fold's openness, a switch, the "Here" mark), the wrong chosen
/// option or enabled state, or a position outside the resolver's within the E3 tolerance
/// (never for a node [`Profile::placed_by_system`] names: the system places it).
pub fn assert_peers_conform<P>(
    tree: &Tree,
    table: &impl TranslationTable,
    inventory: &impl PeerInventory<Role = P::Role>,
) where
    P: Profile,
    P::Role: Debug + PartialEq,
{
    let violations = peer_violations::<P>(tree, table, inventory);
    assert!(
        violations.is_empty(),
        "native peers do not conform:\n{}",
        violations.join("\n")
    );
}

/// Conformance guard: the preferences window must never be maximizable or
/// fullscreenable, must only resize vertically, and must lock its width to
/// `WindowSpec::PREFERENCES.fit(work_area).width`.
pub fn assert_preferences_window_policy(
    policy: crate::preferences::PreferencesWindowPolicy,
    work_area: crate::toolkit::layout::Size,
) {
    let expected = crate::preferences::PreferencesWindowPolicy::for_work_area(work_area);
    assert!(
        !policy.maximizable,
        "preferences window must not be maximizable"
    );
    assert!(
        !policy.fullscreenable,
        "preferences window must not be fullscreenable"
    );
    assert_eq!(
        policy.resize,
        crate::toolkit::layout::Resize::Vertical,
        "preferences window must only resize vertically"
    );
    assert_eq!(
        policy.fixed_width, expected.fixed_width,
        "preferences window width must be locked to WindowSpec::fit(work_area).width"
    );
}

#[cfg(test)]
mod preferences_window_policy_tests {
    use super::assert_preferences_window_policy;
    use crate::preferences::PreferencesWindowPolicy;
    use crate::toolkit::layout::{Resize, Size, WindowSpec};

    #[test]
    fn canonical_policy_passes_conformance() {
        let work_area = Size {
            width: 1920,
            height: 1080,
        };
        let policy = PreferencesWindowPolicy::for_work_area(work_area);
        assert!(!policy.maximizable);
        assert!(!policy.fullscreenable);
        assert_eq!(policy.resize, Resize::Vertical);
        assert_eq!(policy.fixed_width, WindowSpec::PREFERENCES.width());
        assert_preferences_window_policy(policy, work_area);
    }

    #[test]
    #[should_panic(expected = "preferences window must not be maximizable")]
    fn maximizable_window_fails_conformance() {
        let work_area = Size {
            width: 1920,
            height: 1080,
        };
        let mut policy = PreferencesWindowPolicy::for_work_area(work_area);
        policy.maximizable = true;
        assert_preferences_window_policy(policy, work_area);
    }

    #[test]
    #[should_panic(expected = "preferences window must only resize vertically")]
    fn free_width_resize_fails_conformance() {
        let work_area = Size {
            width: 1920,
            height: 1080,
        };
        let mut policy = PreferencesWindowPolicy::for_work_area(work_area);
        policy.resize = Resize::Both;
        assert_preferences_window_policy(policy, work_area);
    }
}
