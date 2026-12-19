// SPDX-License-Identifier: GPL-3.0-or-later
//! [`IcedFactory`] — the iced renderer's [`ToolkitFactory`].
//!
//! Task 2.3 (FACTORY): every realized node becomes an [`IcedPeer`] (or one of the
//! three service peers [`IcedHud`]/[`IcedTray`]/[`IcedNotifier`]) that mirrors the
//! node into the [`MirrorStore`], so the iced view (Task 2.4) draws every live node
//! from one map. The node methods are one-liners — the peer is just the node's id +
//! the mirror — and the behavior methods (`present`/`close`/`is_open`/…) are
//! `shortcut:` no-ops that Task 4 (surfaces) and Task 6 (a11y semantics) fill in.
//!
//! The three service peers satisfy the `HudSurface`/`NativeTrayBackend`/
//! `NativeNotificationBackend` bounds by delegating to the platform backends
//! ([`crate::hud`] for the HUD surface, [`crate::services`] for the tray and
//! the notifier). They are trait-required, not dead code.

use tessera_ui::hud::HudPlacement;
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::factory::{ResolvedNode, ResponsiveFactory, ToolkitFactory};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::peers::{
    BoardPeer, CardPeer, DiagramPeer, DialogPeer, ListPeer, SearchPeer, ShortcutRecorderPeer,
    ToastPeer, WindowPeer,
};

use crate::hud::IcedHud;
use crate::mirror::{IcedPeer, MirrorStore};
use crate::services::{IcedNotifier, IcedTray};

// ---- behavior peers. Every tree-node peer type is `IcedPeer`, so it gains each
// per-kind behavior method. All are `shortcut:` no-ops until Task 4 (surfaces:
// present/close/dismiss) and Task 6 (a11y: announce/focus/scroll_to/cancel) wire
// them to real widgets.

impl WindowPeer for IcedPeer {
    // shortcut: Task 4 — drive the iced window; no-op until the surface lands.
    fn present(&mut self) {}
    fn close(&mut self) {}
}

impl ListPeer for IcedPeer {
    // shortcut: Task 6 — scroll_to is a live-region scroll; no-op until then.
    fn scroll_to(&mut self, _row: &NodeId) {}
}

impl CardPeer for IcedPeer {}
impl BoardPeer for IcedPeer {}
impl DiagramPeer for IcedPeer {}

impl DialogPeer for IcedPeer {
    // shortcut: Task 4 — dialog present/close; `is_open` stays false until then.
    fn present(&mut self) {}
    fn close(&mut self) {}
    fn is_open(&self) -> bool {
        false
    }
}

impl ToastPeer for IcedPeer {
    // shortcut: Task 4 — dismiss the toast widget; no-op until then.
    fn dismiss(&mut self) {}
}

impl ShortcutRecorderPeer for IcedPeer {
    // shortcut: Task 6 — cancel the recording on Escape (a11y); no-op until then.
    fn cancel(&mut self) {}
}

impl SearchPeer for IcedPeer {
    // shortcut: Task 6 — focus the search field (a11y); no-op until then.
    fn focus(&mut self) {}
}

// ---- service peers. The factory's Hud/Tray/Notifier bounds need a type that is
// BOTH the service backend AND a `Peer` (so the realizer can update/move/remove
// the node). They live in [`crate::hud`] and [`crate::services`]: each wraps an
// [`IcedPeer`] — mirror-backed, so every node lands in the mirror — and delegates
// its service trait to the platform backend.

/// The iced [`ToolkitFactory`]: each node method mirrors the node into
/// [`IcedFactory::store`] and returns its peer. The ten tree-node peer types are
/// all [`IcedPeer`]; the three service nodes (`hud`/`tray_menu`/`notification`)
/// return their service peer.
pub struct IcedFactory {
    store: MirrorStore,
    hud_placement: HudPlacement,
}

impl IcedFactory {
    /// A factory that writes into `store`. The view keeps its own handle to read
    /// the mirror back (Task 2.4).
    #[must_use]
    pub fn new(store: MirrorStore) -> Self {
        Self {
            store,
            hud_placement: HudPlacement::Surface,
        }
    }

    /// The factory whose HUD peers carry `placement` (Task 4 Step 2): the
    /// composition root sets what [`crate::hud::placement_for`] resolves.
    #[must_use]
    pub fn with_hud_placement(mut self, placement: HudPlacement) -> Self {
        self.hud_placement = placement;
        self
    }
}

impl ToolkitFactory for IcedFactory {
    type Control = IcedPeer;
    type Window = IcedPeer;
    type List = IcedPeer;
    type Card = IcedPeer;
    type Board = IcedPeer;
    type Dialog = IcedPeer;
    type Toast = IcedPeer;
    type ShortcutRecorder = IcedPeer;
    type Search = IcedPeer;
    type Diagram = IcedPeer;
    type Hud = IcedHud;
    type Tray = IcedTray;
    type Notifier = IcedNotifier;

    fn window(&mut self, node: &ResolvedNode) -> Self::Window {
        IcedPeer::new(node, &self.store)
    }
    fn search(&mut self, node: &ResolvedNode) -> Self::Search {
        IcedPeer::new(node, &self.store)
    }
    fn search_popup(&mut self, node: &ResolvedNode) -> Self::Search {
        IcedPeer::new(node, &self.store)
    }
    fn card(&mut self, node: &ResolvedNode) -> Self::Card {
        IcedPeer::new(node, &self.store)
    }
    fn list(&mut self, node: &ResolvedNode) -> Self::List {
        IcedPeer::new(node, &self.store)
    }
    fn diagram(&mut self, node: &ResolvedNode) -> Self::Diagram {
        IcedPeer::new(node, &self.store)
    }
    fn preview(&mut self, node: &ResolvedNode) -> Self::Diagram {
        IcedPeer::new(node, &self.store)
    }
    fn dialog(&mut self, node: &ResolvedNode) -> Self::Dialog {
        IcedPeer::new(node, &self.store)
    }
    fn question(&mut self, node: &ResolvedNode) -> Self::Dialog {
        IcedPeer::new(node, &self.store)
    }
    fn sheet(&mut self, node: &ResolvedNode) -> Self::Dialog {
        IcedPeer::new(node, &self.store)
    }
    fn secondary_surface(&mut self, node: &ResolvedNode) -> Self::Dialog {
        IcedPeer::new(node, &self.store)
    }
    fn toast(&mut self, node: &ResolvedNode) -> Self::Toast {
        IcedPeer::new(node, &self.store)
    }
    fn shortcut_recorder(&mut self, node: &ResolvedNode) -> Self::ShortcutRecorder {
        IcedPeer::new(node, &self.store)
    }
    fn area_board(&mut self, node: &ResolvedNode) -> Self::Board {
        IcedPeer::new(node, &self.store)
    }
    fn hud(&mut self, node: &ResolvedNode) -> Self::Hud {
        IcedHud::new(node, &self.store).with_placement(self.hud_placement)
    }
    fn tray_menu(&mut self, node: &ResolvedNode) -> Self::Tray {
        IcedTray::new(node, &self.store)
    }
    fn notification(&mut self, node: &ResolvedNode) -> Self::Notifier {
        IcedNotifier::new(node, &self.store)
    }

    // ---- remaining nodes are plain controls, all `IcedPeer`.
    fn header(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
    fn footer(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
    fn sidebar(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
    fn nav_item(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
    fn page(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
    fn group(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
    fn fold(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
    fn list_row(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
    fn chip(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
    fn switch(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
    fn choice(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
    fn radio(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
    fn entry(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
    fn number(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
    fn color(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
    fn button(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
    fn menu_button(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
    fn menu_item(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
    fn link(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
    fn note(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
    fn field_button(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
    fn text_field(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
    fn separator(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
    fn banner(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
    fn feedback(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
    fn info(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
    fn table(&mut self, node: &ResolvedNode) -> Self::Control {
        IcedPeer::new(node, &self.store)
    }
}

impl ResponsiveFactory for IcedFactory {
    // shortcut: Task 2.4 — the view reads density/miniatures from the mirror; these
    // no-op until it does.
    fn set_compact(&self, _compact: bool) {}
    fn show_miniatures(&self, _tree: &Tree) {}
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use tessera_i18n::Localizer;
    use tessera_ui::toolkit::component::{NodeKind, TreeNode};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::factory::{Position, ResolvedNode, ToolkitFactory};
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::Rect;

    use super::IcedFactory;
    use crate::mirror::MirrorStore;

    fn resolved(name: &'static str, index: usize) -> ResolvedNode {
        let node = TreeNode::new(
            NodeId::root(Surface::Preferences).child(name),
            NodeKind::Button,
        );
        ResolvedNode::of(
            &node,
            None,
            index,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 1,
                height: 1,
            }),
            &Localizer::with_locale("en"),
            Rc::new(DrawnValues::DEFAULT),
        )
    }

    /// Every one of the 42 node methods must mirror its node, so the view can draw
    /// every live node from the store. `NodeId::child` takes `&'static str`, so the
    /// names are leaked (a test-only, bounded leak).
    #[test]
    fn every_node_method_mirrors_its_node() {
        let store = MirrorStore::new();
        let mut factory = IcedFactory::new(store.clone());

        let nodes: Vec<ResolvedNode> = (0..42)
            .map(|i| resolved(Box::leak(format!("n{i}").into_boxed_str()), i))
            .collect();
        let mut it = nodes.iter();

        factory.window(it.next().unwrap());
        factory.search(it.next().unwrap());
        factory.search_popup(it.next().unwrap());
        factory.card(it.next().unwrap());
        factory.list(it.next().unwrap());
        factory.diagram(it.next().unwrap());
        factory.preview(it.next().unwrap());
        factory.dialog(it.next().unwrap());
        factory.question(it.next().unwrap());
        factory.sheet(it.next().unwrap());
        factory.secondary_surface(it.next().unwrap());
        factory.toast(it.next().unwrap());
        factory.shortcut_recorder(it.next().unwrap());
        factory.area_board(it.next().unwrap());
        factory.hud(it.next().unwrap());
        factory.tray_menu(it.next().unwrap());
        factory.notification(it.next().unwrap());
        factory.header(it.next().unwrap());
        factory.footer(it.next().unwrap());
        factory.sidebar(it.next().unwrap());
        factory.nav_item(it.next().unwrap());
        factory.page(it.next().unwrap());
        factory.group(it.next().unwrap());
        factory.fold(it.next().unwrap());
        factory.list_row(it.next().unwrap());
        factory.chip(it.next().unwrap());
        factory.switch(it.next().unwrap());
        factory.choice(it.next().unwrap());
        factory.radio(it.next().unwrap());
        factory.entry(it.next().unwrap());
        factory.number(it.next().unwrap());
        factory.button(it.next().unwrap());
        factory.menu_button(it.next().unwrap());
        factory.menu_item(it.next().unwrap());
        factory.link(it.next().unwrap());
        factory.note(it.next().unwrap());
        factory.field_button(it.next().unwrap());
        factory.text_field(it.next().unwrap());
        factory.banner(it.next().unwrap());
        factory.feedback(it.next().unwrap());
        factory.info(it.next().unwrap());
        factory.table(it.next().unwrap());

        assert_eq!(store.len(), 42, "every node method mirrors its node");
    }
}
