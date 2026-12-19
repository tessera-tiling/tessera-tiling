// SPDX-License-Identifier: GPL-3.0-or-later
//! The tray node and the notification node of the reference trees, realized into this
//! library's peers: the realizer makes one peer per node, and a changed drawn value reaches
//! the peer it made instead of making another.

// The StatusNotifierItem tray exists only where the freedesktop stack does.
#![cfg(target_os = "linux")]

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use tessera_core::geometry::Rect;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{NodeKind, Tree};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{ResolvedNode, ToolkitFactory};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui::toolkit::reference::reference_trees;
use tessera_ui_platform_freedesktop::{SniTrayBackend, SystemNotificationBackend};
use tessera_ui_test_support::test_support::{Call, RecordingFactory, RecordingPeer};

/// Every kind but the tray and the notification is made by the recording factory; those two
/// are made by this library, and the factory keeps what it made.
#[derive(Default)]
struct Factory {
    recording: RecordingFactory,
    trays: Rc<RefCell<Vec<SniTrayBackend>>>,
    notifiers: Rc<Cell<usize>>,
}

macro_rules! recorded {
    ($($method:ident => $peer:ident),* $(,)?) => {
        $(fn $method(&mut self, node: &ResolvedNode) -> Self::$peer {
            self.recording.$method(node)
        })*
    };
}

impl ToolkitFactory for Factory {
    type Control = RecordingPeer;
    type Window = RecordingPeer;
    type List = RecordingPeer;
    type Card = RecordingPeer;
    type Board = RecordingPeer;
    type Dialog = RecordingPeer;
    type Toast = RecordingPeer;
    type ShortcutRecorder = RecordingPeer;
    type Search = RecordingPeer;
    type Diagram = RecordingPeer;
    type Hud = RecordingPeer;
    type Tray = SniTrayBackend;
    type Notifier = SystemNotificationBackend;

    recorded! {
        window => Window,
        separator => Control,
        header => Control,
        footer => Control,
        sidebar => Control,
        nav_item => Control,
        search => Search,
        page => Control,
        group => Control,
        card => Card,
        fold => Control,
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
    }

    fn tray_menu(&mut self, node: &ResolvedNode) -> Self::Tray {
        let mut tray = SniTrayBackend::new(&tessera_ui::toolkit::drawn::DrawnValues::DEFAULT);
        tessera_ui::toolkit::peers::Peer::update(&mut tray, node);
        self.trays.borrow_mut().push(tray.clone());
        tray
    }

    fn notification(&mut self, _node: &ResolvedNode) -> Self::Notifier {
        self.notifiers.set(self.notifiers.get() + 1);
        SystemNotificationBackend::new(&tessera_ui::toolkit::drawn::DrawnValues::DEFAULT)
    }
}

fn tree_of(kind: NodeKind) -> Tree {
    reference_trees()
        .into_iter()
        .find(|tree| tree.root().kind == kind)
        .expect("the reference trees hold a tree of this kind")
}

fn realize(realizer: &mut Realizer<Factory>, tree: &Tree, drawn: &DrawnValues) {
    realizer
        .realize(
            tree,
            drawn,
            &Localizer::with_locale("en"),
            Placement::Containers,
        )
        .expect("containers place every node");
}

#[test]
fn the_tray_node_becomes_one_status_item_that_draws_with_the_realized_values() {
    let factory = Factory::default();
    let (trays, recording) = (Rc::clone(&factory.trays), factory.recording.clone());
    let mut realizer = Realizer::new(factory);
    let tray = tree_of(NodeKind::TrayMenu);

    let thumbnail_len = |drawn: &DrawnValues| {
        tessera_ui::thumbnail::layout_thumbnail(LayoutId::Tall, drawn)
            .unwrap()
            .rgba
            .len()
    };

    realize(&mut realizer, &tray, &DrawnValues::DEFAULT);
    assert_eq!(trays.borrow().len(), 1, "one peer for the one tray node");
    let created: Vec<NodeKind> = recording
        .calls()
        .into_iter()
        .filter_map(|call| match call {
            Call::Create { kind, .. } => Some(kind),
            _ => None,
        })
        .collect();
    assert_eq!(
        created,
        [NodeKind::MenuItem],
        "the entries stay with the library's controls"
    );
    assert_eq!(
        trays.borrow()[0]
            .layout_thumbnail_rgba(LayoutId::Tall)
            .len(),
        thumbnail_len(&DrawnValues::DEFAULT)
    );

    // A drawn value that changes reaches the peer already made.
    let taller = DrawnValues {
        tray_thumbnail: Rect::new(0, 0, 160, 160).expect("a valid area"),
        ..DrawnValues::DEFAULT
    };
    realize(&mut realizer, &tray, &taller);

    assert_eq!(
        trays.borrow()[0]
            .layout_thumbnail_rgba(LayoutId::Tall)
            .len(),
        thumbnail_len(&taller),
        "the thumbnail follows the logical area it was given"
    );
}

#[test]
fn the_notification_node_becomes_the_notification_service() {
    let factory = Factory::default();
    let notifiers = Rc::clone(&factory.notifiers);
    let mut realizer = Realizer::new(factory);

    realize(
        &mut realizer,
        &tree_of(NodeKind::Notification),
        &DrawnValues::DEFAULT,
    );

    assert_eq!(notifiers.get(), 1, "one peer for the one notification node");
}
