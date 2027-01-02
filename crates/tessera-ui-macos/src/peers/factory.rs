// SPDX-License-Identifier: GPL-3.0-or-later
//! `AppKitFactory`: the state it keeps and the way it builds and records a peer.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use super::EscapeHook;
use super::native::{Built, Float, Native, PeerRecord, Scene, Slot};
use super::peer::AppKitPeer;
use super::target::ControlTarget;
use crate::peers::helpers::{child, container};
use crate::profile::AppKitProfile;
use objc2::rc::Retained;
use objc2::{MainThreadMarker, Message};
use objc2_app_kit::{NSControl, NSStackView, NSUserInterfaceLayoutOrientation, NSView};
use tessera_ui::Opener;
use tessera_ui::toolkit::component::{Look, NodeKind, Tree};
use tessera_ui::toolkit::event::EventSink;
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{
    Anchor, Axis, SharedExtent, SizeRule, TranslationTable, child_form, shared_peers,
};
use tessera_ui::toolkit::names::Measure;
use tessera_ui::toolkit::profile::{Profile, RoleSite};
use tessera_ui_tables::macos::AppKitTable;

/// The AppKit factory: one native peer per kind of node.
pub struct AppKitFactory {
    pub(super) mtm: MainThreadMarker,
    pub(super) opener: Arc<dyn Opener>,
    /// Where every control peer reports the user's input.
    pub(super) events: EventSink,
    pub(super) scene: Rc<RefCell<Scene>>,
    pub(super) table: AppKitTable,
    /// The language of the texts a peer draws itself (the HUD); the tree carries every other
    /// text already resolved.
    pub(super) localizer: Option<Rc<tessera_i18n::Localizer>>,
    /// The nodes the page draws no text of: the title that opens a page.
    pub(super) hidden: Vec<NodeId>,
    /// What Escape in a text box does, when the page gives it.
    pub(super) escape: Option<EscapeHook>,
}

impl AppKitFactory {
    /// A factory on the main thread; `opener` is what the notifier opens System Settings with,
    /// `events` what each control reports the user's input to.
    pub fn new(mtm: MainThreadMarker, opener: Arc<dyn Opener>, events: EventSink) -> Self {
        Self {
            mtm,
            opener,
            events,
            scene: Rc::default(),
            table: AppKitTable,
            localizer: None,
            hidden: Vec::new(),
            escape: None,
        }
    }

    /// Escape in a text box of the page goes to `escape` first.
    #[must_use]
    pub fn with_escape(mut self, escape: EscapeHook) -> Self {
        self.escape = Some(escape);
        self
    }

    /// The language of the texts a peer draws itself.
    #[must_use]
    pub fn with_localizer(mut self, localizer: Rc<tessera_i18n::Localizer>) -> Self {
        self.localizer = Some(localizer);
        self
    }

    /// The title that opens `page` is not drawn: the window title names the page and the
    /// window's own level-1 heading is the one VoiceOver lists. The title of a card is
    /// drawn, as any other text of the tree.
    #[must_use]
    pub fn without_page_title(mut self, page: &NodeId) -> Self {
        self.hidden
            .push(tessera_ui::preferences::pages::shell::page_head_id(page).child("title"));
        self
    }

    /// Registers `control` as the peer of `node`, of `kind`, reporting the user's input.
    pub(super) fn reporting<C>(
        &mut self,
        node: &ResolvedNode,
        kind: NodeKind,
        control: Retained<C>,
    ) -> AppKitPeer
    where
        C: AsRef<NSView> + AsRef<NSControl> + Message,
    {
        let target = ControlTarget::wire(
            AsRef::<NSControl>::as_ref(&*control),
            node,
            kind,
            &self.events,
            self.escape.as_ref(),
        );
        let built = Built {
            owner: Some(Box::new(target)),
            ..Built::view(control)
        };
        self.peer(node, kind, built)
    }

    /// The space between the children of `node`, as it declares the name; none it names, none
    /// it has.
    pub(super) fn gap_of(&self, node: &ResolvedNode) -> f64 {
        node.layout
            .gap
            .map_or(0.0, |name| f64::from(self.table.spacing(name)))
    }

    /// The toasts of this factory float over `host` (the pane of the window), centred, the
    /// distance their node declares above its bottom edge and in from its sides, from now on
    /// and for the ones already made.
    pub fn float_over(&self, host: &NSView) {
        let floating: Vec<_> = {
            let mut scene = self.scene.borrow_mut();
            scene.host = Some(host.retain());
            scene
                .floating
                .iter()
                .map(|(id, float)| (id.clone(), *float))
                .collect()
        };
        for (id, float) in floating {
            if let Some(view) = self.view_of(&id) {
                super::place::float_in(&view, host, float);
            }
        }
    }

    /// Gives the parts that share a height in `tree` ([`shared_peers`]) the tallest of theirs while
    /// the stack that holds them runs along the line; a board places its own cards.
    pub(super) fn share_heights(&self, tree: &Tree) {
        let mut scene = self.scene.borrow_mut();
        for constraint in scene.shared.drain(..) {
            constraint.setActive(false);
        }
        let mut shared = Vec::new();
        for (id, peers) in shared_peers(tree, false) {
            // Each group is made once, from its first part.
            if peers.first().is_none_or(|first| {
                first.id != id
                    || child_form(&first.layout, false).shared_extent != Some(SharedExtent::Height)
            }) {
                continue;
            }
            let mut views = peers.iter().filter_map(|peer| scene.views.get(&peer.id));
            let Some(first) = views.next() else { continue };
            for other in views {
                let holder = first
                    .ancestorSharedWithView(other)
                    .and_then(|holder| holder.downcast::<NSStackView>().ok());
                if holder.is_some_and(|holder| {
                    holder.orientation() == NSUserInterfaceLayoutOrientation::Horizontal
                }) {
                    let constraint = first
                        .heightAnchor()
                        .constraintEqualToAnchor(&other.heightAnchor());
                    constraint.setActive(true);
                    shared.push(constraint);
                }
            }
        }
        scene.shared = shared;
    }

    /// Every live peer, in creation order.
    pub fn peers(&self) -> Vec<PeerRecord> {
        self.scene.borrow().made.clone()
    }

    /// The outermost native view of the peer of `id`, while the peer is on the page: a peer the
    /// tree has dropped (a row the filter hides) has none, and a node that came back has the
    /// view of its new peer.
    pub fn view_of(&self, id: &NodeId) -> Option<Retained<NSView>> {
        self.scene.borrow().views.get(id).cloned()
    }

    /// [`Self::view_of`] for a caller that changes the realizer of this factory meanwhile.
    pub(crate) fn views(&self) -> impl Fn(&NodeId) -> Option<Retained<NSView>> + use<> {
        let scene = Rc::clone(&self.scene);
        move |id| scene.borrow().views.get(id).cloned()
    }

    pub(super) fn record(&self, node: &ResolvedNode, kind: NodeKind, native: Option<&Native>) {
        self.scene.borrow_mut().made.push(PeerRecord {
            id: node.id.clone(),
            kind,
            role: AppKitProfile::role_at(&RoleSite {
                kind,
                ..RoleSite::of_resolved(node, None)
            }),
            object: native.map(|native| native.object().retain()),
            ax_role: native.and_then(Native::ax_role),
        });
    }

    /// Registers what `built` makes of `node`, applies the node and puts the peer in place.
    pub(super) fn peer(&mut self, node: &ResolvedNode, kind: NodeKind, built: Built) -> AppKitPeer {
        let Built {
            native,
            slot,
            owner,
        } = built;
        {
            let mut scene = self.scene.borrow_mut();
            if let Some(slot) = slot {
                scene.slots.insert(node.id.clone(), slot);
            }
            let column = scene.chip_columns.get(&node.id).cloned();
            if let Some(column) = column {
                scene
                    .views
                    .insert(node.id.clone(), Retained::into_super(column));
            } else if let Some(view) = native.outer() {
                scene.views.insert(node.id.clone(), view.retain());
            }
            if let Some(parent) = &node.parent {
                scene.parents.insert(node.id.clone(), parent.clone());
            }
            scene.margins.insert(node.id.clone(), node.margin);
            if let Some(inset) = child(node).note_inset_name {
                scene.note_insets.insert(node.id.clone(), inset);
            }
            // A node that declares an anchor floats over the window that holds it, as that
            // anchor says; a node that is a window of its own has no pane to float over.
            if let Some(anchor) = child(node).anchor
                && native.outer().is_some()
            {
                let cap = match child(node).size {
                    SizeRule::AtMost(measure) => Some(f64::from(self.table.metric(measure))),
                    _ => None,
                };
                let float = match anchor {
                    Anchor::Center => Float::Center { cap },
                    Anchor::TopCenter => Float::TopCenter { cap },
                    Anchor::BottomCenter(gap) => Float::BottomCenter {
                        gap: f64::from(gap.distance(&node.drawn)),
                        cap,
                    },
                };
                scene.floating.insert(node.id.clone(), float);
            }
        }
        let peer = AppKitPeer {
            id: node.id.clone(),
            margin: node.margin,
            flush: container(node).flush,
            centered: child(node).centered,
            before_title: child(node).before_title,
            rests: kind == NodeKind::Number && child(node).size != SizeRule::Fill,
            spans: child(node).span == tessera_ui::toolkit::layout::Span::Full,
            keeps_with_previous: child(node).keeps_with_previous,
            max_width: child(node).max_width_name,
            kind,
            parent: node.parent.clone(),
            region: child(node).region,
            scene: Rc::clone(&self.scene),
            native,
            table: self.table,
            lead: Cell::new(None),
            text_role: Cell::new(None),
            band: RefCell::default(),
            divider: Cell::new(false),
            divider_pad: Cell::new(None),
            rule_inside: Cell::new(false),
            rule: RefCell::default(),
            radio_group: node.radio_group.clone(),
            reason: RefCell::default(),
            described: Cell::new(false),
            _owner: owner,
        };
        peer.name_role(kind);
        peer.name(node);
        peer.apply(node);
        if let Some(view) = peer.native.outer() {
            let child = child(node);
            // The sidebar and a number field with a horizontal metric can have a declared
            // width even in a column. The core treats a full-span field as a row instead.
            let number_width = kind == NodeKind::Number
                && child.span != tessera_ui::toolkit::layout::Span::Full
                && matches!(child.size, SizeRule::Metric(measure) if measure.axis() == Some(Axis::Horizontal));
            let extent = if peer.parent_axis() == Axis::Horizontal
                || kind == NodeKind::Sidebar
                || number_width
            {
                view.widthAnchor()
            } else {
                view.heightAnchor()
            };
            match child.size {
                SizeRule::AtLeast(least) => {
                    let measure = f64::from(self.table.metric(least));
                    match peer.parent_slot() {
                        // A flow uses a card's minimum width to choose its line.
                        Some(Slot::Board(board)) | Some(Slot::Wrapped { board })
                            if kind == NodeKind::Card =>
                        {
                            board.at_least(child.size);
                        }
                        _ => extent
                            .constraintGreaterThanOrEqualToConstant(measure)
                            .setActive(true),
                    }
                }
                SizeRule::AtMost(measure) => extent
                    .constraintLessThanOrEqualToConstant(f64::from(self.table.metric(measure)))
                    .setActive(true),
                SizeRule::Metric(measure) => extent
                    .constraintEqualToConstant(f64::from(self.table.metric(measure)))
                    .setActive(true),
                SizeRule::Control(size) => extent
                    .constraintEqualToConstant(f64::from(self.table.control_size(size)))
                    .setActive(true),
                SizeRule::Intrinsic | SizeRule::Fill | SizeRule::Fraction(_, _) => {}
            }
            // A control the system draws smaller than the least target (a bare check box, a
            // borderless symbol button) keeps the hit area the table names.
            if kind == NodeKind::Button
                || (kind == NodeKind::Switch
                    && matches!(node.look, Look::Checkbox | Look::CaptionedCheckbox))
            {
                let least = f64::from(self.table.metric(Measure::MinTarget));
                for anchor in [view.widthAnchor(), view.heightAnchor()] {
                    anchor
                        .constraintGreaterThanOrEqualToConstant(least)
                        .setActive(true);
                }
            }
        }
        peer.place(node.index);
        let hosted = peer.host_view();
        if let (Some(Slot::Board(board) | Slot::Wrapped { board }), Some(view)) = (
            peer.parent_slot(),
            hosted.as_deref().or_else(|| peer.native.outer()),
        ) {
            board.declare(view, node);
        }
        self.record(node, kind, Some(&peer.native));
        peer
    }
}

impl tessera_ui::toolkit::factory::ResponsiveFactory for AppKitFactory {
    fn set_compact(&self, _compact: bool) {}

    fn show_miniatures(&self, _tree: &tessera_ui::toolkit::component::Tree) {}
}
