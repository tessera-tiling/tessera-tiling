// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt/Kirigami realizer of the node model (`tessera_ui::toolkit`).
//!
//! [`QtFactory`] makes one peer per node: the peer records which QML component draws the
//! node and the accessibility role Qt publishes for it, and the QML window places them with
//! the names `qml/Translation.qml` turns into `Kirigami.Units`. Neither holds a Qt type, so
//! the shared conformance suite runs on any host (`tests/rows_conform.rs`,
//! `tests/peer_factory.rs`). The component of each row kind is selected by
//! `qml/RowDelegate.qml`; `tests/qml_components.rs` checks the names.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use super::*;
use crate::profile::*;
use tessera_i18n::Localizer;
use tessera_ui::SectionId;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::rows::{RowsError, popup_help_id, rows};
use tessera_ui::preferences::pages::shell::shell;
use tessera_ui::toolkit::component::{Level, NodeKind as Kind, Tree, TreeError, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::event::{EventSink, UiEvent};
use tessera_ui::toolkit::factory::{ResolvedNode, ToolkitFactory};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile as ToolkitProfile;
use tessera_ui::toolkit::realize::{Placement, RealizeError, Realizer};
use tessera_ui::view_model::PreferencesPage;
use tessera_ui_platform_freedesktop::{SniTrayBackend, SystemNotificationBackend};

/// The factory of the Qt realization: every kind of node becomes a [`QtPeer`].
#[derive(Clone)]
pub struct QtFactory {
    inventory: Inventory,
    /// Where the peers report what the reader did to them.
    events: EventSink,
    /// Whether an event is being applied: the peers are brought to the new model then, and
    /// what a control signals for that is not the reader's.
    applying: Rc<Cell<bool>>,
}

impl QtFactory {
    /// A factory whose peers report the reader's input to `events`.
    pub fn new(events: EventSink) -> Self {
        Self {
            inventory: Inventory::default(),
            events,
            applying: Rc::default(),
        }
    }

    /// The drawn values of the realization the peers came from; `None` before any node.
    pub fn drawn(&self) -> Option<std::rc::Rc<DrawnValues>> {
        locked(&self.inventory)
            .values()
            .next()
            .map(|record| std::rc::Rc::clone(&record.drawn))
    }
    /// The peer the factory made for `node`; `None` when no node of that id is realized. The
    /// HUD's peer is asked to show the tree it is handed through it.
    pub fn peer(&self, node: &NodeId) -> Option<QtPeer> {
        locked(&self.inventory).contains_key(node).then(|| QtPeer {
            id: node.clone(),
            inventory: Arc::clone(&self.inventory),
        })
    }

    /// The peers that are alive, by node id.
    pub fn inventory(&self) -> BTreeMap<NodeId, QtPeerRecord> {
        locked(&self.inventory).clone()
    }

    /// The peer of `node` reports `input`, what the reader did to its control, as
    /// [`UiEvent::Control`]; nothing when no node of that id is realized, or while the event
    /// before it is being applied.
    pub fn send(&self, node: &NodeId, input: Edit) {
        if self.applying.get() || !locked(&self.inventory).contains_key(node) {
            return;
        }
        self.applying.set(true);
        (self.events)(UiEvent::Control {
            node: node.clone(),
            input,
        });
        self.applying.set(false);
    }

    fn made(&self, node: &ResolvedNode) -> QtPeer {
        locked(&self.inventory).insert(
            node.id.clone(),
            QtPeerRecord {
                drawn: std::rc::Rc::clone(&node.drawn),
                drawn_text: node.drawn_text,
                kind: node.kind,
                role: <QtProfile as ToolkitProfile>::role(node.kind),
                parent: node.parent.clone(),
                index: node.index,
                text: node.text.clone(),
                accessible_name: node.accessible_name.clone(),
                value_text: node.value_text.clone(),
                description: node.description.clone(),
                open: false,
                scrolled_to: None,
                focused: false,
                timeout: None,
                state: node.state.clone(),
                level: node.level,
                enabled: node.enabled,
                options: node.options.clone(),
                selected: node.selected,
                layout: node.layout,
                control_size: node.control_size,
                diagram: node.diagram.clone(),
                preview: node.preview,
                miniature: node.miniature.clone(),
                opens: node.opens,
                summary: node.summary.clone(),
            },
        );
        QtPeer {
            id: node.id.clone(),
            inventory: Arc::clone(&self.inventory),
        }
    }

    /// The texts of the `kind` nodes directly under a `parent` node, in tree order: what the
    /// window lists (the sidebar's items) is what the realized tree holds.
    pub fn texts_under(&self, parent: Kind, kind: Kind) -> Vec<String> {
        let inventory = locked(&self.inventory);
        let mut found: Vec<(usize, String)> = inventory
            .values()
            .filter(|record| {
                record.kind == kind
                    && record
                        .parent
                        .as_ref()
                        .and_then(|id| inventory.get(id))
                        .is_some_and(|above| above.kind == parent)
            })
            .map(|record| (record.index, record.text.clone().unwrap_or_default()))
            .collect();
        found.sort_by_key(|(index, _)| *index);
        found.into_iter().map(|(_, text)| text).collect()
    }

    /// The factory after it realized the preferences shell for the sections `offered` accepts,
    /// the page header naming `shown`, in the language of `localizer`: its inventory is what
    /// the window draws its chrome from, and its peers report to `events`. The header holds the
    /// organization switch, on while `tiling` is, and the line that says so; their wording is
    /// the shell's. A failed save's feedback is not a node here: it appears with the failure,
    /// which the window reports on its own.
    pub fn with_shell(
        events: EventSink,
        drawn: &DrawnValues,
        offered: impl Fn(SectionId) -> bool,
        shown: SectionId,
        tiling: bool,
        localizer: &Localizer,
    ) -> Self {
        let mut realizer = Realizer::new(Self::new(events));
        let realized = realizer.realize(
            &shell(offered, shown, Some(tiling)),
            drawn,
            localizer,
            Placement::Containers,
        );
        // Containers place every node: the realizer has no frame to miss.
        debug_assert!(realized.is_ok(), "the shell realizes in containers");
        realizer.factory().clone()
    }

    /// The reason the last input of the control `control` was refused, as the peer of its
    /// `row:<control>/error` line shows it (the catalog message in the language of the
    /// realization); `None` while no refusal stands. A window draws it under the row or in its
    /// footer, never in both.
    pub fn refusal(&self, control: &str) -> Option<String> {
        locked(&self.inventory)
            .iter()
            .find(|(id, record)| {
                record.kind == Kind::Feedback
                    && record.level == Level::Failure
                    && id.key("row") == Some(control)
            })
            .map(|(_, record)| record.text.clone().unwrap_or_default())
    }

    /// The record of the peer of `id`, `None` when no node of that id is realized.
    pub fn record(&self, id: &NodeId) -> Option<QtPeerRecord> {
        locked(&self.inventory).get(id).cloned()
    }
}

/// Why the rows of a page did not realize.
#[derive(Debug, thiserror::Error)]
pub enum PageRowsError {
    /// The page has a control the catalog does not title (workspace and command names).
    #[error(transparent)]
    Rows(#[from] RowsError),
    #[error(transparent)]
    Tree(#[from] TreeError),
    #[error(transparent)]
    Realize(#[from] RealizeError),
}

/// The window node of the preferences surface: the parent of a page's content and of a dialog.
pub(crate) fn window() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

/// The node that holds the rows of a page.
pub(crate) fn content() -> NodeId {
    window().child("content")
}

/// The tree of the rows `tessera_ui` declares for `page` ([`rows`]: a radio column or a
/// pop-up per single choice, by [`QtProfile`]) under the window's content.
pub fn page_tree(page: &PreferencesPage) -> Result<Tree, PageRowsError> {
    let parent = content();
    let rows = rows::<QtProfile>(&parent, page)?;
    Ok(Tree::new(
        TreeNode::new(window(), Kind::Window)
            .with_child(TreeNode::new(parent, Kind::Page).with_children(rows)),
    )?)
}

/// Realizes `tree`, the tree a page's `RowsState` holds, in `realizer`: the peers whose node
/// changed are updated, a refusal line is made or removed, and no other peer is touched.
pub fn realize_tree(
    realizer: &mut Realizer<QtFactory>,
    drawn: &DrawnValues,
    localizer: &Localizer,
    tree: &Tree,
) -> Result<(), RealizeError> {
    // Containers place every node: the realizer has no frame to miss.
    realizer.realize(tree, drawn, localizer, Placement::Containers)?;
    Ok(())
}

/// Realizes the rows of `page` ([`page_tree`]) in `realizer`. The first call makes the peers;
/// a later one, with the page as an edit changed it, updates the peers whose node changed
/// (the help line under a pop-up) and makes no new one.
pub fn realize_page_rows(
    realizer: &mut Realizer<QtFactory>,
    drawn: &DrawnValues,
    localizer: &Localizer,
    page: &PreferencesPage,
) -> Result<(), PageRowsError> {
    let tree = page_tree(page)?;
    // Containers place every node: the realizer has no frame to miss.
    realizer.realize(&tree, drawn, localizer, Placement::Containers)?;
    Ok(())
}

/// The help line under the pop-up of control `control` of `page`, as `factory` realized it
/// ([`realize_page_rows`]); `None` when the rows declare no help node there: the option the pop-up
/// shows has no help, or the control is no pop-up with help lines (radios, a pop-up whose
/// options explain nothing).
pub fn popup_help(factory: &QtFactory, page: &PreferencesPage, control: &str) -> Option<String> {
    let control = page
        .controls
        .iter()
        .find(|candidate| candidate.id == control)?;
    factory
        .record(&popup_help_id(&content(), control))
        .map(|record| record.text.unwrap_or_default())
}

/// The factory methods, one per kind: each makes a [`QtPeer`] for the node.
macro_rules! qt_methods {
    ($($method:ident => $peer:ident),* $(,)?) => {
        $(fn $method(&mut self, node: &ResolvedNode) -> Self::$peer {
            self.made(node)
        })*
    };
}

impl ToolkitFactory for QtFactory {
    type Control = QtPeer;
    type Window = QtPeer;
    type List = QtPeer;
    type Card = QtPeer;
    type Board = QtPeer;
    type Dialog = QtPeer;
    type Toast = QtPeer;
    type ShortcutRecorder = QtPeer;
    type Search = QtPeer;
    type Diagram = QtPeer;
    type Hud = QtPeer;
    type Tray = QtTray;
    type Notifier = QtNotifier;

    qt_methods! {
        window => Window,
        header => Control,
        footer => Control,
        sidebar => Control,
        nav_item => Control,
        search => Search,
        page => Control,
        group => Control,
        fold => Control,
        card => Card,
        list => List,
        list_row => Control,
        chip => Control,
        diagram => Diagram,
        preview => Diagram,
        switch => Control,
        choice => Control,
        radio => Control,
        entry => Control,
        number => Control,
        color => Control,
        button => Control,
        menu_button => Control,
        link => Control,
        note => Control,
        field_button => Control,
        feedback => Control,
        info => Control,
        banner => Control,
        table => Control,
        dialog => Dialog,
        question => Dialog,
        sheet => Dialog,
        toast => Toast,
        secondary_surface => Dialog,
        hud => Hud,
        menu_item => Control,
        shortcut_recorder => ShortcutRecorder,
        area_board => Board,
        search_popup => Search,
        text_field => Control,
        separator => Control,
    }

    /// The tray is the freedesktop StatusNotifierItem; the node keeps its record as well.
    fn tray_menu(&mut self, node: &ResolvedNode) -> QtTray {
        QtTray {
            record: self.made(node),
            item: SniTrayBackend::new(&node.drawn),
        }
    }

    /// The notifier is the freedesktop notification service; the node keeps its record as well.
    fn notification(&mut self, node: &ResolvedNode) -> QtNotifier {
        QtNotifier {
            record: self.made(node),
            service: SystemNotificationBackend::new(&node.drawn),
        }
    }
}

impl tessera_ui::toolkit::factory::ResponsiveFactory for QtFactory {
    fn set_compact(&self, _compact: bool) {}

    fn show_miniatures(&self, _tree: &tessera_ui::toolkit::component::Tree) {}
}
