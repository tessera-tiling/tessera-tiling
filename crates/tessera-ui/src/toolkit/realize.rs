// SPDX-License-Identifier: GPL-3.0-or-later
//! Turns a tree into peers and keeps them in step with the next tree. A peer is made once per
//! node id; a changed tree updates, moves and removes the peers that exist, because building
//! the surface again would lose focus, scroll and the text in edit.

use std::collections::HashMap;
use std::rc::Rc;

use tessera_i18n::Localizer;

use super::component::{NodeKind, Tree, TreeNode};
use super::diff::{Patch, diff};
use super::drawn::DrawnValues;
use super::factory::{
    Ground, Position, ResolvedNode, ToolkitFactory, described_text, unwritten_reason,
};
use super::id::NodeId;
use super::layout::{
    Direction, Frame, LayoutSpec, Rect, Size, SizeRule, TranslationTable, Viewport, body_shown,
    container_hints, placed_layout, shown, solve, value_box_width,
};
use super::peers::Peer;
use crate::preferences::navigation::SectionId;
use crate::preferences::pages::shell::page_head_id;
mod surface;

#[cfg(test)]
mod selected_fill_tests;
#[cfg(test)]
mod surface_tests;

pub struct ChoiceDisplay<'a> {
    pub placeholder: Option<&'a str>,
    pub selected: usize,
}

impl<'a> ChoiceDisplay<'a> {
    pub const fn new(title: &'a str, selected: Option<usize>) -> Self {
        match selected {
            Some(selected) => Self {
                placeholder: None,
                selected,
            },
            None => Self {
                placeholder: Some(title),
                selected: 0,
            },
        }
    }

    pub fn offset(&self) -> usize {
        usize::from(self.placeholder.is_some())
    }

    pub const fn edit(index: usize, offset: usize) -> Option<usize> {
        index.checked_sub(offset)
    }
}

pub const DISCLOSURE_ICON: &str = "go-next-symbolic";
pub const DISCLOSURE_GAP: i32 = 6;
pub const DISCLOSURE_POINTS: [(f64, f64); 3] = [(9.0, 5.0), (16.0, 12.0), (9.0, 19.0)];

pub fn direct_dialog_close(node: &ResolvedNode) -> bool {
    node.parent.as_ref().is_some_and(|parent| {
        node.id == parent.child(crate::preferences::pages::dialogs::CLOSE_KEY)
    })
}

pub fn action_row_title(title: &str, button: Option<&str>) -> Option<bool> {
    (!title.is_empty()).then(|| title != button.unwrap_or_default())
}

pub const fn captionless(row_captions: bool, parent: Option<NodeKind>) -> bool {
    row_captions || matches!(parent, Some(NodeKind::Card))
}

pub const fn gtk_choice_minimum(
    captionless: bool,
    selected: Option<usize>,
) -> (bool, i32, Option<i32>) {
    if selected.is_none() {
        (false, -1, Some(130))
    } else if captionless {
        (false, -1, None)
    } else {
        (true, super::layout::VALUE_TEXT_MIN_CHARS, None)
    }
}

pub fn card_heading(
    node: &ResolvedNode,
    axis: super::layout::Axis,
    parent: Option<NodeKind>,
) -> Option<&str> {
    (node.heading.is_some()
        && axis == super::layout::Axis::Horizontal
        && parent == Some(NodeKind::Card))
    .then(|| node.text.as_deref().filter(|text| !text.is_empty()))
    .flatten()
}

pub fn button_wraps(text: &str) -> bool {
    text.chars().nth(24).is_some()
}

pub fn application_monogram(node: &ResolvedNode, text: &str) -> Option<String> {
    use super::component::Symbol;
    (node.kind == NodeKind::Diagram
        && node.diagram.is_none()
        && matches!(node.symbol, Some(Symbol::Application(_))))
    .then(|| {
        text.chars()
            .next()
            .map(char::to_uppercase)
            .map_or_else(String::new, String::from_iter)
    })
}

pub fn winui_menu_choice(id: &NodeId) -> bool {
    *id == crate::preferences::pages::nav::selector_id()
}

pub fn placeholder_width(placeholder: &str) -> i32 {
    i32::try_from(placeholder.chars().count()).unwrap_or(-1)
}

pub fn clipped_choice_width(cap: Option<f64>, widest: f64) -> Option<f64> {
    cap.filter(|cap| widest > *cap)
}

pub fn winui_group_shows_title(node: &TreeNode) -> bool {
    use super::component::Look;
    node.text.is_some()
        && (node.kind == NodeKind::Page
            || matches!(node.look, Look::Headed | Look::FormHeading)
            || node.kind == NodeKind::Group
                && (node.heading.is_some()
                    || node
                        .children
                        .iter()
                        .any(|child| child.kind == NodeKind::Radio)))
}

#[test]
fn no_selection_displays_the_title_without_editing_the_choice() {
    let vacant = ChoiceDisplay::new("Move to…", None);
    assert_eq!(vacant.placeholder, Some("Move to…"));
    assert_eq!(vacant.selected, 0);
    assert_eq!(ChoiceDisplay::edit(0, vacant.offset()), None);
    assert_eq!(ChoiceDisplay::edit(1, vacant.offset()), Some(0));

    let chosen = ChoiceDisplay::new("Move to…", Some(1));
    assert_eq!(chosen.placeholder, None);
    assert_eq!(chosen.selected, 1);
    assert_eq!(ChoiceDisplay::edit(0, chosen.offset()), Some(0));
}

/// How the nodes of a realization get their [`Position`].
#[derive(Clone, Copy, Debug)]
pub enum Placement<'a> {
    /// The library's container places the nodes: each gets the hint of its container, in the
    /// wide form or, after [`Realizer::set_compact`], the compact form; a node the form hides
    /// gets no peer. Without a container the compact form comes from [`Placement::Frames`].
    Containers,
    /// The library has no container: each node gets its frame from the layout resolver.
    Frames(&'a [Frame]),
}

/// Why a tree could not be realized. Nothing was created or changed.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum RealizeError {
    /// [`Placement::Frames`] has no frame for the node.
    #[error("{0}")]
    MissingFrame(NodeId),
}

/// The peers of one surface, by node id.
pub struct Realizer<F: ToolkitFactory> {
    factory: F,
    /// Whether [`Placement::Containers`] places the nodes in the compact form.
    compact: bool,
    /// The subtrees [`Placement::Containers`] places in the compact form whatever the form of
    /// the rest: a table whose columns do not fit ([`crate::toolkit::layout::columns_fit`]).
    compact_under: Vec<NodeId>,
    /// The nodes of the last realization, in tree order.
    nodes: Vec<ResolvedNode>,
    peers: HashMap<NodeId, Box<dyn Peer>>,
}

impl<F: ToolkitFactory> Realizer<F> {
    pub fn new(factory: F) -> Self {
        Self {
            factory,
            compact: false,
            compact_under: Vec::new(),
            nodes: Vec::new(),
            peers: HashMap::new(),
        }
    }

    /// Sets the form [`Placement::Containers`] realizes (the wide form until set). The next
    /// [`Realizer::realize`] places the nodes in it.
    pub const fn set_compact(&mut self, compact: bool) {
        self.compact = compact;
    }

    /// Sets the subtrees [`Placement::Containers`] realizes in the compact form while the rest
    /// takes the form of [`Realizer::set_compact`] (none until set): a library measured a table
    /// whose columns do not fit. The next [`Realizer::realize`] places them in it.
    pub fn set_compact_under(&mut self, roots: Vec<NodeId>) {
        self.compact_under = roots;
    }

    /// Asks the core which tables of `tree` take the compact form in a page `width` wide, with
    /// the sizes `measure` gives natively, and keeps the answer for the next
    /// [`Realizer::realize`] ([`Realizer::set_compact_under`]). Says whether the answer changed,
    /// so the library realizes the tree again only then. A library asks again when the width
    /// of its page, the language or the tree changes.
    pub fn fold_tables(
        &mut self,
        tree: &Tree,
        table: &impl TranslationTable,
        width: u32,
        drawn: &DrawnValues,
        measure: impl Fn(&TreeNode, u32) -> Size,
    ) -> bool {
        let viewport = Viewport {
            size: Size {
                width,
                height: u32::MAX / 2,
            },
            compact: self.compact,
        };
        let frames = solve(tree, table, viewport, Direction::Ltr, drawn, measure);
        let framed: std::collections::HashSet<&NodeId> =
            frames.iter().map(|frame| &frame.id).collect();
        let folded: Vec<NodeId> = folded_tables(tree, |id| framed.contains(id))
            .into_iter()
            .cloned()
            .collect();
        let changed = folded != self.compact_under;
        self.compact_under = folded;
        changed
    }

    pub const fn factory(&self) -> &F {
        &self.factory
    }
    /// Mutably accesses the factory of the peers.
    pub fn factory_mut(&mut self) -> &mut F {
        &mut self.factory
    }

    /// Brings the peers to `tree`: one factory call per new node, in tree order, each followed
    /// by [`Peer::update`] with the same node, and an update, a move or a removal for the nodes
    /// that were there. A tree equal to the last
    /// one, in the same language and with the same drawn values, calls nothing.
    ///
    /// Non-HUD pictures take the accent in force. A HUD keeps the notice palette supplied
    /// by its surface, including the contrast adjustment for the layout card.
    ///
    /// Then each live node whose spoken text is new or changed asks its peer to announce it,
    /// once. The first realization tells nothing: the reader meets the surface as it is.
    pub fn realize(
        &mut self,
        tree: &Tree,
        drawn: &DrawnValues,
        localizer: &Localizer,
        placement: Placement<'_>,
    ) -> Result<(), RealizeError> {
        let drawn = if tree.root().id.surface() == crate::toolkit::id::Surface::Hud {
            *drawn
        } else {
            drawn.with_accent_in_force()
        };
        let drawn = match self.nodes.first() {
            Some(node) if *node.drawn == drawn => Rc::clone(&node.drawn),
            _ => Rc::new(drawn),
        };
        let nodes = resolve(
            tree,
            &drawn,
            localizer,
            placement,
            self.compact,
            &self.compact_under,
        )?;
        let patches = diff(&self.nodes, &nodes);
        let told: Vec<_> = if self.nodes.is_empty() {
            Vec::new()
        } else {
            nodes
                .iter()
                .filter_map(|node| {
                    let live = node.live?;
                    let text = spoken(&nodes, &node.id)?;
                    (spoken(&self.nodes, &node.id).as_ref() != Some(&text))
                        .then(|| (node.id.clone(), text, live))
                })
                .collect()
        };
        self.apply(&patches, &nodes);
        if !patches.is_empty() {
            self.factory.realized(tree);
        }
        for (id, text, live) in told {
            self.peer(&id).announce(&text, live);
        }
        self.nodes = nodes;
        Ok(())
    }

    /// Shows the node `id` of the last tree on its peer again: the session refused a value the
    /// user entered in that control, so it goes back to the value the tree holds.
    pub fn refresh(&mut self, id: &NodeId) {
        if let (Some(node), Some(peer)) = (
            self.nodes.iter().find(|node| node.id == *id),
            self.peers.get_mut(id),
        ) {
            peer.update(node);
        }
    }

    fn apply(&mut self, patches: &[Patch], nodes: &[ResolvedNode]) {
        let by_id: HashMap<&NodeId, &ResolvedNode> =
            nodes.iter().map(|node| (&node.id, node)).collect();
        for patch in patches {
            match patch {
                Patch::Remove(id) => {
                    if let Some(mut peer) = self.peers.remove(id) {
                        peer.remove();
                    }
                }
                Patch::Create(id) => {
                    let mut peer = create(&mut self.factory, by_id[id]);
                    // The factory builds; `update` is the one writer of node values, so a
                    // created peer and a patched one cannot drift apart.
                    peer.update(by_id[id]);
                    self.peers.insert(id.clone(), peer);
                }
                Patch::Update(id) => self.peer(id).update(by_id[id]),
                Patch::Move { id, index } => self.peer(id).move_to(*index),
            }
        }
    }

    fn peer(&mut self, id: &NodeId) -> &mut dyn Peer {
        self.peers
            .get_mut(id)
            .expect("a patch only names a node whose peer was created")
            .as_mut()
    }
}

/// What a screen reader hears of the node `id` among `nodes`: the texts of the node and of
/// the nodes under it, in tree order; a node that draws no text says its accessible name (a
/// count that is told and not drawn). `None` when the node is not there or says nothing.
fn spoken(nodes: &[ResolvedNode], id: &NodeId) -> Option<String> {
    let texts: Vec<&str> = nodes
        .iter()
        .filter(|node| node.id.is_under(id))
        .filter_map(|node| node.text.as_deref())
        .filter(|text| !text.trim().is_empty())
        .collect();
    if texts.is_empty() {
        return nodes
            .iter()
            .find(|node| node.id == *id)?
            .accessible_name
            .clone()
            .filter(|name| !name.trim().is_empty());
    }
    Some(texts.join(" "))
}

/// The tables of `tree` the solver laid out in the compact form while the form around them is
/// wide: it framed a node under them that only the compact form shows.
fn folded_tables(tree: &Tree, framed: impl Fn(&NodeId) -> bool) -> Vec<&NodeId> {
    tree.nodes()
        .filter(|node| node.kind == NodeKind::Table)
        .filter(|table| {
            tree.nodes()
                .any(|node| node.id.is_under(&table.id) && !shown(node, false) && framed(&node.id))
        })
        .map(|table| &table.id)
        .collect()
}

/// Resolves a tree for an adapter without creating toolkit peers.
pub fn resolve_tree(
    tree: &Tree,
    drawn: &DrawnValues,
    localizer: &Localizer,
    placement: Placement<'_>,
    compact: bool,
) -> Result<Vec<ResolvedNode>, RealizeError> {
    resolve(tree, &Rc::new(*drawn), localizer, placement, compact, &[])
}
/// Every node of `tree` in tree order, with its text resolved and its place worked out.
fn resolve(
    tree: &Tree,
    drawn: &Rc<DrawnValues>,
    localizer: &Localizer,
    placement: Placement<'_>,
    compact: bool,
    compact_under: &[NodeId],
) -> Result<Vec<ResolvedNode>, RealizeError> {
    let frames: HashMap<&NodeId, Rect> = match placement {
        Placement::Containers => HashMap::new(),
        Placement::Frames(frames) => frames.iter().map(|frame| (&frame.id, frame.rect)).collect(),
    };
    // With frames, a table the solver laid out in the compact form framed a node only that
    // form shows.
    let folded: Vec<&NodeId> = match placement {
        Placement::Containers => compact_under.iter().collect(),
        Placement::Frames(_) => folded_tables(tree, |id| frames.contains_key(id)),
    };
    let compact_at = |id: &NodeId| compact || folded.iter().any(|root| id.is_under(root));
    // The form shows a node or it does not: a hidden node has no peer and no place, nor does
    // anything under it. Frames carry the form: the solver framed what its form shows.
    let shows = |node: &TreeNode| match placement {
        Placement::Containers => shown(node, compact_at(&node.id)),
        Placement::Frames(_) => {
            frames.contains_key(&node.id) || shown(node, false) == shown(node, true)
        }
    };
    let mut resolved = Vec::new();
    let mut pending = vec![(
        tree.root(),
        None,
        0,
        (
            super::names::ColorSpec::role(super::names::Color::WindowBackground),
            Vec::new(),
        ),
    )];
    let mut parents: HashMap<&NodeId, &NodeId> = HashMap::new();
    while let Some((node, parent, index, inherited_surface)) = pending.pop() {
        let compact = compact_at(&node.id);
        let position = match placement {
            Placement::Containers => Position::Container(container_hints(node, compact, drawn)),
            Placement::Frames(_) => Position::Frame(
                *frames
                    .get(&node.id)
                    .ok_or_else(|| RealizeError::MissingFrame(node.id.clone()))?,
            ),
        };
        let mut resolved_node = ResolvedNode::of(
            node,
            parent.map(|p: &NodeId| p.clone()),
            index,
            position,
            localizer,
            Rc::clone(drawn),
        );
        resolved_node.description = described_text(tree, node, localizer);
        resolved_node.own_description |= unwritten_reason(tree.root(), node).is_some();
        resolved_node.compact = compact;
        if let Some(parent) = parent {
            parents.insert(&node.id, parent);
            if let Some(above) = tree.get(parent)
                && let Some(at) = above.children.iter().position(|child| child.id == node.id)
            {
                let placed = placed_layout(above, at, compact);
                // The plain number box of a row keeps its box width in either form: the
                // compact column would read that width along its own axis and drop it.
                resolved_node.layout = match value_box_width(node.kind, &node.layout) {
                    Some(width) => LayoutSpec {
                        size: SizeRule::Metric(width),
                        ..placed
                    },
                    None => placed,
                };
            }
            resolved_node.page_title = is_page_title(node, parent, &parents);
            resolved_node.row_captions = matches!(
                node.kind,
                NodeKind::Switch
                    | NodeKind::Number
                    | NodeKind::Choice
                    | NodeKind::Color
                    | NodeKind::Entry
            ) && tree
                .get(parent)
                .is_some_and(|above| above.kind == NodeKind::ListRow);
            if node.kind == NodeKind::Radio {
                // An option that holds the radio and its help line is not the group: the node
                // above the option is.
                resolved_node.radio_group = if parent.key("option").is_some() {
                    parents.get(parent).copied()
                } else {
                    Some(parent)
                }
                .cloned();
            }
        }
        resolved_node.ground = ground_of(tree, node, &parents);
        let (surface_color, surface_tints) =
            surface::painted_surface(node, drawn, inherited_surface);
        resolved_node.surface_color = surface_color;
        resolved_node.surface_tints.clone_from(&surface_tints);
        resolved.push(resolved_node);
        let body = body_shown(node);
        let children: Vec<&TreeNode> = node
            .children
            .iter()
            .filter(|child| body && shows(child))
            .collect();
        pending.extend(
            children
                .into_iter()
                .enumerate()
                .rev()
                .map(|(place, child)| {
                    (
                        child,
                        Some(&node.id),
                        place,
                        (surface_color, surface_tints.clone()),
                    )
                }),
        );
    }
    Ok(resolved)
}

/// The surface under `node`'s text: tinted when its look or any look above it tints.
fn ground_of(tree: &Tree, node: &TreeNode, parents: &HashMap<&NodeId, &NodeId>) -> Ground {
    let mut at = Some(&node.id);
    while let Some(id) = at {
        if tree.get(id).is_some_and(|node| node.look.tints()) {
            return Ground::Tinted;
        }
        at = parents.get(id).copied();
    }
    Ground::Plain
}

/// Whether `node` is the title that opens the page of a section: the `title` of the head of a
/// node the page ids name (`content/page:<section>`), which hangs from the page of the window
/// or is the root of its own tree. The title of a card sits under the card, not under the page.
fn is_page_title(node: &TreeNode, parent: &NodeId, parents: &HashMap<&NodeId, &NodeId>) -> bool {
    node.kind == NodeKind::Info
        && node.id == parent.child("title")
        && parents.get(parent).is_some_and(|page| {
            *parent == page_head_id(page)
                && page
                    .key("page")
                    .and_then(SectionId::from_id)
                    .is_some_and(|section| {
                        parents
                            .get(page)
                            .is_none_or(|above| **page == above.keyed("page", section.id()))
                    })
        })
}

/// The factory method of the node's kind; exhaustive, so a new kind is a compile error here.
fn create<F: ToolkitFactory>(factory: &mut F, node: &ResolvedNode) -> Box<dyn Peer> {
    match node.kind {
        NodeKind::Window => Box::new(factory.window(node)),
        NodeKind::Header => Box::new(factory.header(node)),
        NodeKind::Footer => Box::new(factory.footer(node)),
        NodeKind::Sidebar => Box::new(factory.sidebar(node)),
        NodeKind::NavItem => Box::new(factory.nav_item(node)),
        NodeKind::Search => Box::new(factory.search(node)),
        NodeKind::Page => Box::new(factory.page(node)),
        NodeKind::Group => Box::new(factory.group(node)),
        NodeKind::Fold => Box::new(factory.fold(node)),
        NodeKind::Card => Box::new(factory.card(node)),
        NodeKind::List => Box::new(factory.list(node)),
        NodeKind::ListRow => Box::new(factory.list_row(node)),
        NodeKind::Chip => Box::new(factory.chip(node)),
        NodeKind::Diagram => Box::new(factory.diagram(node)),
        NodeKind::Preview => Box::new(factory.preview(node)),
        NodeKind::Switch => Box::new(factory.switch(node)),
        NodeKind::Choice => Box::new(factory.choice(node)),
        NodeKind::Radio => Box::new(factory.radio(node)),
        NodeKind::Entry => Box::new(factory.entry(node)),
        NodeKind::Number => Box::new(factory.number(node)),
        NodeKind::Color => Box::new(factory.color(node)),
        NodeKind::Button => Box::new(factory.button(node)),
        NodeKind::MenuButton => Box::new(factory.menu_button(node)),
        NodeKind::Link => Box::new(factory.link(node)),
        NodeKind::Note => Box::new(factory.note(node)),
        NodeKind::FieldButton => Box::new(factory.field_button(node)),
        NodeKind::Feedback => Box::new(factory.feedback(node)),
        NodeKind::Info => Box::new(factory.info(node)),
        NodeKind::Banner => Box::new(factory.banner(node)),
        NodeKind::Table => Box::new(factory.table(node)),
        NodeKind::Dialog => Box::new(factory.dialog(node)),
        NodeKind::Question => Box::new(factory.question(node)),
        NodeKind::Sheet => Box::new(factory.sheet(node)),
        NodeKind::Toast => Box::new(factory.toast(node)),
        NodeKind::SecondarySurface => Box::new(factory.secondary_surface(node)),
        NodeKind::Hud => Box::new(factory.hud(node)),
        NodeKind::TrayMenu => Box::new(factory.tray_menu(node)),
        NodeKind::MenuItem => Box::new(factory.menu_item(node)),
        NodeKind::Notification => Box::new(factory.notification(node)),
        NodeKind::ShortcutRecorder => Box::new(factory.shortcut_recorder(node)),
        NodeKind::AreaBoard => Box::new(factory.area_board(node)),
        NodeKind::SearchPopup => Box::new(factory.search_popup(node)),
        NodeKind::TextField => Box::new(factory.text_field(node)),
        NodeKind::Separator => Box::new(factory.separator(node)),
    }
}
