// SPDX-License-Identifier: GPL-3.0-or-later
//! The abstract factory every provider library implements: `tessera-ui` asks "create this
//! node", the library picks the native component, and what it returns is the node's peer.
//!
//! Every method is required. A library that forgets a kind does not compile, and no method
//! takes a free number: structure, names and drawn values arrive in the [`ResolvedNode`].

use std::rc::Rc;
use tessera_i18n::Localizer;

use super::component::{
    GroupFrame, HeadingLevel, Level, Live, Look, Miniature, MonitorTopology, NodeKind, NodeState,
    PreviewFrame, Role, Symbol, SymbolInk, Tree, TreeNode,
};
use super::drawn::DrawnValues;
use super::id::NodeId;
use super::layout::{ContainerHint, LayoutSpec, Rect, margin_of, row_size};
use super::names::{ControlSize, DrawnText};
use super::peers::{
    BoardPeer, CardPeer, DiagramPeer, DialogPeer, ListPeer, Peer, SearchPeer, ShortcutRecorderPeer,
    ToastPeer, WindowPeer,
};
use crate::hud::HudSurface;
use crate::notification::NativeNotificationBackend;
use crate::preferences::diagram::DiagramGeometry;
use crate::preferences::navigation::SectionId;
use crate::preferences::pages::dialogs::{self, DialogBehavior};
use crate::preferences::pages::nav;
use crate::preferences::pages::shortcuts::keycap_titles;
use crate::tray::{NativeTrayBackend, TrayShortcut};

mod equality;
mod resolved;
pub use resolved::*;

/// Creates the peer of each kind of node. A peer is `'static`: the realizer keeps it by
/// the node's id until the node leaves the tree.
///
/// A factory method builds and attaches the native object; the realizer then calls
/// [`Peer::update`] with the same node, and `update` is the one writer of the values the node
/// carries. A value a factory writes and `update` does not is lost on the next patch.
pub trait ToolkitFactory {
    /// A row, a control, a group or a piece of chrome with no behaviour of its own.
    type Control: Peer + 'static;
    type Window: WindowPeer + 'static;
    type List: ListPeer + 'static;
    type Card: CardPeer + 'static;
    type Board: BoardPeer + 'static;
    type Dialog: DialogPeer + 'static;
    type Toast: ToastPeer + 'static;
    type ShortcutRecorder: ShortcutRecorderPeer + 'static;
    type Search: SearchPeer + 'static;
    type Diagram: DiagramPeer + 'static;
    type Hud: HudSurface + Peer + 'static;
    type Tray: NativeTrayBackend + Peer + 'static;
    /// The notifier: the native notification service of the host.
    type Notifier: NativeNotificationBackend + Peer + 'static;

    fn window(&mut self, node: &ResolvedNode) -> Self::Window;
    /// Called after each realization that changed a peer, with the tree the peers now show:
    /// the library measures there what only the whole tree tells, such as the track of a grid.
    /// Does nothing by default.
    fn realized(&self, _tree: &crate::toolkit::component::Tree) {}
    fn header(&mut self, node: &ResolvedNode) -> Self::Control;
    fn footer(&mut self, node: &ResolvedNode) -> Self::Control;
    fn sidebar(&mut self, node: &ResolvedNode) -> Self::Control;
    fn nav_item(&mut self, node: &ResolvedNode) -> Self::Control;
    fn search(&mut self, node: &ResolvedNode) -> Self::Search;
    fn page(&mut self, node: &ResolvedNode) -> Self::Control;
    fn group(&mut self, node: &ResolvedNode) -> Self::Control;
    /// A header over a body that shows or hides: the title, the note beside it and the
    /// disclosure arrow; the body is the node's children, and the state says whether it shows.
    fn fold(&mut self, node: &ResolvedNode) -> Self::Control;
    fn card(&mut self, node: &ResolvedNode) -> Self::Card;
    fn list(&mut self, node: &ResolvedNode) -> Self::List;
    fn list_row(&mut self, node: &ResolvedNode) -> Self::Control;
    fn chip(&mut self, node: &ResolvedNode) -> Self::Control;
    fn diagram(&mut self, node: &ResolvedNode) -> Self::Diagram;
    fn preview(&mut self, node: &ResolvedNode) -> Self::Diagram;
    fn switch(&mut self, node: &ResolvedNode) -> Self::Control;
    fn choice(&mut self, node: &ResolvedNode) -> Self::Control;
    fn radio(&mut self, node: &ResolvedNode) -> Self::Control;
    fn entry(&mut self, node: &ResolvedNode) -> Self::Control;
    fn number(&mut self, node: &ResolvedNode) -> Self::Control;
    /// A native colour picker showing `node.state` (`NodeState::Text`, `#rrggbb`); a pick is
    /// reported as `Edit::Text` of the new `#rrggbb`.
    fn color(&mut self, node: &ResolvedNode) -> Self::Control;
    fn button(&mut self, node: &ResolvedNode) -> Self::Control;
    fn menu_button(&mut self, node: &ResolvedNode) -> Self::Control;
    fn link(&mut self, node: &ResolvedNode) -> Self::Control;
    fn note(&mut self, node: &ResolvedNode) -> Self::Control;
    fn field_button(&mut self, node: &ResolvedNode) -> Self::Control;
    fn feedback(&mut self, node: &ResolvedNode) -> Self::Control;
    fn info(&mut self, node: &ResolvedNode) -> Self::Control;
    fn banner(&mut self, node: &ResolvedNode) -> Self::Control;
    fn table(&mut self, node: &ResolvedNode) -> Self::Control;
    fn dialog(&mut self, node: &ResolvedNode) -> Self::Dialog;
    fn question(&mut self, node: &ResolvedNode) -> Self::Dialog;
    fn sheet(&mut self, node: &ResolvedNode) -> Self::Dialog;
    fn toast(&mut self, node: &ResolvedNode) -> Self::Toast;
    fn secondary_surface(&mut self, node: &ResolvedNode) -> Self::Dialog;
    fn hud(&mut self, node: &ResolvedNode) -> Self::Hud;
    fn tray_menu(&mut self, node: &ResolvedNode) -> Self::Tray;
    fn menu_item(&mut self, node: &ResolvedNode) -> Self::Control;
    fn notification(&mut self, node: &ResolvedNode) -> Self::Notifier;
    fn shortcut_recorder(&mut self, node: &ResolvedNode) -> Self::ShortcutRecorder;
    fn area_board(&mut self, node: &ResolvedNode) -> Self::Board;
    fn search_popup(&mut self, node: &ResolvedNode) -> Self::Search;
    fn text_field(&mut self, node: &ResolvedNode) -> Self::Control;
    /// A decorative line between rows: never focused, never announced as a control.
    fn separator(&mut self, node: &ResolvedNode) -> Self::Control;
}

/// Optional extension for factories that adapt layout density and area miniatures.
pub trait ResponsiveFactory: ToolkitFactory {
    /// Toggles compact mode on responsive surfaces.
    fn set_compact(&self, compact: bool);
    /// Updates area miniatures from the current neutral `tree`.
    fn show_miniatures(&self, tree: &crate::toolkit::component::Tree);
}

/// Neutral sink for screen-reader live-region announcements.
pub trait ScreenReaderAnnouncer {
    /// Announces `text` to assistive technologies with the given `politeness`.
    fn announce(&self, text: &str, politeness: Live);
}
