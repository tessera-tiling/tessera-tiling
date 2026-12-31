// SPDX-License-Identifier: GPL-3.0-or-later
//! The peers of the node model.

pub mod factory;
pub mod json;
pub mod recorder;

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::profile::*;
use tessera_i18n::Localizer;
use tessera_ui::hud::{HudPlacement, HudSurface};
use tessera_ui::notification::{
    NativeNotificationBackend, NotificationAvailability, NotificationError,
};
use tessera_ui::preferences::diagram::DiagramGeometry;
use tessera_ui::toolkit::component::{
    Level, Miniature, NodeKind as Kind, NodeState, NumberState, PreviewFrame, Tree,
};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{ReaderText, ResolvedNode, ResolvedOption};
use tessera_ui::toolkit::hud::HudParts;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::LayoutSpec;
use tessera_ui::toolkit::names::{ControlSize, DrawnText};
use tessera_ui::toolkit::peers::{
    BoardPeer, CardPeer, DiagramPeer, DialogPeer, ListPeer, Peer, SearchPeer, ShortcutRecorderPeer,
    ToastPeer, WindowPeer,
};
use tessera_ui::tray::{TrayActionCallback, TrayError, TrayIcon};
use tessera_ui::{NativeTrayBackend, SectionId, TrayAvailability};
use tessera_ui_platform_freedesktop::{SniTrayBackend, SystemNotificationBackend};

/// What the factory keeps of one peer: the node it realizes and what the peer was told.
#[derive(Clone, Debug, PartialEq)]
pub struct QtPeerRecord {
    /// The drawn values of the realization the node came from, shared by every node of it.
    pub drawn: std::rc::Rc<DrawnValues>,
    /// The drawn text style of the node's text; `None` for text in a role of the text scale.
    pub drawn_text: Option<DrawnText>,
    pub kind: Kind,
    pub role: QtRole,
    /// The node above this one (`None` for the window) and its place among its siblings.
    pub parent: Option<NodeId>,
    pub index: usize,
    /// The text of the node as the peer last got it; for a HUD, the line it shows.
    pub text: Option<String>,
    /// The name the core gives the node for a reader when it differs from the text.
    pub accessible_name: Option<String>,
    pub value_text: Option<String>,
    /// What a reader hears after the name of a control: its own description, its notes and why
    /// it is off.
    pub description: Option<String>,
    /// What a reader hears of a recorder: Qt has no value for a button, so the keys are in the
    /// description. `None` for any other node.
    pub reader: Option<ReaderText>,
    /// A window, dialog, toast or HUD that is on screen.
    pub open: bool,
    /// The row a list was last asked to scroll into view.
    pub scrolled_to: Option<NodeId>,
    /// The search field holds the focus.
    pub focused: bool,
    /// How long a HUD stays up.
    pub timeout: Option<Duration>,
    /// The value the node shows, as the peer last got it: a switch's `Checked`, an entry's text,
    /// a number's value, range and step.
    pub state: NodeState,
    /// What the node reports: a refusal line is a [`Level::Failure`].
    pub level: Level,
    /// Whether the reader can act on the node.
    pub enabled: bool,
    /// The options of a choice in display order, and the one chosen.
    pub options: Vec<ResolvedOption>,
    pub selected: Option<usize>,
    /// The structure `tessera-ui` declared for the node: the QML places its children by it.
    pub layout: LayoutSpec,
    /// The size class the core gives the control; the QML draws it at the native size.
    pub control_size: ControlSize,
    /// The grid and the strokes of a diagram node.
    pub diagram: Option<DiagramGeometry>,
    /// What a preview node draws.
    pub preview: Option<PreviewFrame>,
    /// The core's miniature of a HUD card: the tiles and floating pieces its preview draws.
    pub miniature: Option<Miniature>,
    /// The section a link node opens.
    pub opens: Option<SectionId>,
    /// The note a fold shows beside its title.
    pub summary: Option<String>,
    /// The neutral raster of the symbol beside the node, as QML asks for it.
    pub symbol_art: Option<crate::symbols::SymbolArt>,
}

impl QtPeerRecord {
    /// The number a number row shows. The spin box and the slider of the row both draw it: the
    /// value, the range `low..=high` and the `step` the slider moves by.
    pub fn number(&self) -> Option<NumberState> {
        match &self.state {
            NodeState::Number(number) => Some(number.clone()),
            _ => None,
        }
    }
}

type Inventory = Arc<Mutex<BTreeMap<NodeId, QtPeerRecord>>>;

fn locked(inventory: &Inventory) -> MutexGuard<'_, BTreeMap<NodeId, QtPeerRecord>> {
    inventory.lock().unwrap_or_else(PoisonError::into_inner)
}

fn recorder_reader(node: &ResolvedNode) -> Option<ReaderText> {
    (node.kind == Kind::ShortcutRecorder).then(|| node.reader_text(false))
}

/// The one peer type of [`QtFactory`]. The QML window draws from the record it keeps.
#[derive(Debug)]
pub struct QtPeer {
    id: NodeId,
    inventory: Inventory,
}

impl QtPeer {
    fn with<T>(&self, change: impl FnOnce(&mut QtPeerRecord) -> T) -> Option<T> {
        locked(&self.inventory).get_mut(&self.id).map(change)
    }
}

impl Peer for QtPeer {
    // The node's whole state: the text, the value (a number's range and step with it), the
    // level and whether the reader can act. The QML control draws from the record.
    fn update(&mut self, node: &ResolvedNode) {
        self.with(|record| {
            record.text.clone_from(&node.text);
            record.drawn = std::rc::Rc::clone(&node.drawn);
            record.accessible_name.clone_from(&node.accessible_name);
            record.value_text.clone_from(&node.value_text);
            record.description.clone_from(&node.description);
            record.reader = recorder_reader(node);
            record.state.clone_from(&node.state);
            record.level = node.level;
            record.enabled = node.enabled;
            record.options.clone_from(&node.options);
            record.selected = node.selected;
            record.layout = node.layout;
            record.control_size = node.control_size;
            record.diagram.clone_from(&node.diagram);
            record.preview = node.preview;
            record.miniature.clone_from(&node.miniature);
            record.opens = node.opens;
            record.symbol_art = crate::symbols::publish(node);
        });
    }

    // The QML view places its children by the order the records keep.
    fn move_to(&mut self, index: usize) {
        self.with(|record| record.index = index);
    }

    fn remove(&mut self) {
        locked(&self.inventory).remove(&self.id);
    }
}

impl WindowPeer for QtPeer {
    fn present(&mut self) {
        self.with(|record| record.open = true);
    }

    fn close(&mut self) {
        self.with(|record| record.open = false);
    }
}

impl ListPeer for QtPeer {
    fn scroll_to(&mut self, row: &NodeId) {
        self.with(|record| record.scrolled_to = Some(row.clone()));
    }
}

impl CardPeer for QtPeer {}

impl BoardPeer for QtPeer {}

impl DiagramPeer for QtPeer {}

impl DialogPeer for QtPeer {
    fn present(&mut self) {
        self.with(|record| record.open = true);
    }

    fn close(&mut self) {
        self.with(|record| record.open = false);
    }

    fn is_open(&self) -> bool {
        self.with(|record| record.open) == Some(true)
    }
}

impl ToastPeer for QtPeer {
    fn dismiss(&mut self) {
        self.with(|record| record.open = false);
    }
}

// The chord in progress lives in the `KeySequenceItem` of `ShortcutsPanel.qml`, which the peer's node names.
impl ShortcutRecorderPeer for QtPeer {
    fn cancel(&mut self) {}
}

impl SearchPeer for QtPeer {
    fn focus(&mut self) {
        self.with(|record| record.focused = true);
    }
}

impl HudSurface for QtPeer {
    fn place_within(&self, _area: tessera_core::geometry::Rect) {}
    /// The peer shows the HUD of the tree it is handed: the line the card shows is the resolved
    /// text of the tree's title node, and the tiles its preview draws are the miniature the
    /// tree's thumbnail declares. Both come from the peers that tree realized, never from a
    /// path of their own. A tree with no card opens nothing.
    fn show(&self, tree: &Tree) {
        let Some(parts) = HudParts::of(tree) else {
            return;
        };
        let inventory = locked(&self.inventory);
        let line = inventory
            .get(&parts.title.id)
            .and_then(|record| record.text.clone());
        let miniature = parts
            .thumbnail
            .and_then(|thumbnail| inventory.get(&thumbnail.id))
            .and_then(|record| record.miniature.clone());
        drop(inventory);
        self.with(|record| {
            if let Some(line) = line {
                record.text = Some(line);
            }
            record.miniature = miniature;
            record.open = true;
        });
    }

    fn destroy(&self) {
        self.with(|record| record.open = false);
    }

    fn set_timeout(&self, timeout: Duration) {
        self.with(|record| record.timeout = Some(timeout));
    }

    fn placement(&self) -> HudPlacement {
        HudPlacement::Surface
    }
}

/// The tray of a Plasma session is the StatusNotifierItem of `tessera-ui-platform-freedesktop`: the peer
/// keeps the record of its node and hands the item what the realization draws with.
pub struct QtTray {
    record: QtPeer,
    item: SniTrayBackend,
}

impl NativeTrayBackend for QtTray {
    fn availability(&self) -> TrayAvailability {
        self.item.availability()
    }

    fn set_action_sink(&self, on_action: TrayActionCallback) {
        self.item.set_action_sink(on_action);
    }

    fn publish(&self, icon: TrayIcon, tree: &Tree, localizer: &Localizer) -> Result<(), TrayError> {
        self.item.publish(icon, tree, localizer)
    }

    fn remove(&self) -> Result<(), TrayError> {
        NativeTrayBackend::remove(&self.item)
    }
}

impl Peer for QtTray {
    fn update(&mut self, node: &ResolvedNode) {
        self.record.update(node);
        self.item.update(node);
    }

    fn move_to(&mut self, index: usize) {
        self.record.move_to(index);
    }

    fn remove(&mut self) {
        Peer::remove(&mut self.record);
        Peer::remove(&mut self.item);
    }
}

/// The notifier of a Plasma session is the Desktop Notifications service of
/// `tessera-ui-platform-freedesktop`: the peer keeps the record of its node and hands the service what the
/// realization draws with.
pub struct QtNotifier {
    record: QtPeer,
    service: SystemNotificationBackend,
}

impl NativeNotificationBackend for QtNotifier {
    fn availability(&self) -> NotificationAvailability {
        self.service.availability()
    }

    fn post(
        &self,
        tree: &Tree,
        localizer: &Localizer,
        callback: tessera_ui::tray::TrayActionCallback,
    ) -> Result<(), NotificationError> {
        self.service.post(tree, localizer, callback)
    }
}

impl Peer for QtNotifier {
    fn update(&mut self, node: &ResolvedNode) {
        self.record.update(node);
        self.service.update(node);
    }

    fn move_to(&mut self, index: usize) {
        self.record.move_to(index);
    }

    fn remove(&mut self) {
        Peer::remove(&mut self.record);
    }
}
