// SPDX-License-Identifier: GPL-3.0-or-later
//! The layout pictures a library draws take the accent in force, decided by the core: the node
//! the realizer hands the library carries drawn values whose preview palette is the accent the
//! provider reported (or the user accent), and the picture planned from that node fills its
//! first window with it, never with the accent the drawn values were built with.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::pages::previews::{layout_preview, picture_plan_settled};
use tessera_ui::preview::PreviewColor;
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{ResolvedNode, ToolkitFactory};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::paint::{DisplayListPainter, DrawOp, paint_layout_preview};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_test_support::assert_ne;
use tessera_ui_test_support::test_support::{RecordingFactory, RecordingPeer};

const ORANGE: [u8; 3] = [0xff, 0x80, 0x00];

/// A [`RecordingFactory`] that also keeps each node it is asked to create.
struct Capturing {
    inner: RecordingFactory,
    created: Rc<RefCell<Vec<ResolvedNode>>>,
}

macro_rules! capturing_methods {
    ($($method:ident => $peer:ident),* $(,)?) => {
        $(fn $method(&mut self, node: &ResolvedNode) -> Self::$peer {
            self.created.borrow_mut().push(node.clone());
            self.inner.$method(node)
        })*
    };
}

impl ToolkitFactory for Capturing {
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
    type Tray = RecordingPeer;
    type Notifier = RecordingPeer;

    capturing_methods! {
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
        tray_menu => Tray,
        menu_item => Control,
        notification => Notifier,
        shortcut_recorder => ShortcutRecorder,
        area_board => Board,
        search_popup => Search,
        text_field => Control,
        separator => Control,
    }
}

/// The picture node of the Tall layout, as the library is handed it after one realization.
fn realized_picture() -> ResolvedNode {
    let window = NodeId::root(Surface::Preferences).child("window");
    let picture = layout_preview(&window, "tall", LayoutId::Tall, &DrawnValues::DEFAULT);
    let id = picture.id.clone();
    let tree = Tree::new(TreeNode::new(window, NodeKind::Window).with_children([picture]))
        .expect("the ids are unique and nested");
    let created = Rc::new(RefCell::new(Vec::new()));
    let mut realizer = Realizer::new(Capturing {
        inner: RecordingFactory::default(),
        created: Rc::clone(&created),
    });
    realizer
        .realize(
            &tree,
            &DrawnValues::DEFAULT,
            &Localizer::with_locale("en"),
            Placement::Containers,
        )
        .expect("the tree realizes");
    created
        .borrow()
        .iter()
        .find(|node| node.id == id)
        .cloned()
        .expect("the picture is realized")
}

/// The opaque colours the picture of `node` paints in each scheme, through the core's painter.
fn painted_colors(node: &ResolvedNode) -> [Vec<PreviewColor>; 2] {
    let frame = node.preview.expect("the picture declares a frame");
    let plan = picture_plan_settled(&frame, &node.drawn, 160.0, 100.0).expect("a plan");
    [node.drawn.light.preview, node.drawn.dark.preview].map(|palette| {
        let mut painter = DisplayListPainter::new();
        paint_layout_preview(&mut painter, &plan, &palette);
        painter
            .into_ops()
            .into_iter()
            .filter_map(|op| match op {
                DrawOp::FillRoundedRect { color, .. } if color.alpha >= 1.0 => {
                    Some(PreviewColor(color.red, color.green, color.blue))
                }
                _ => None,
            })
            .collect()
    })
}

/// Whether the picture of `node` fills a window with `light` in the light scheme and with
/// `dark` in the dark one.
fn fills(node: &ResolvedNode, light: PreviewColor, dark: PreviewColor) -> bool {
    let [in_light, in_dark] = painted_colors(node);
    in_light.contains(&light) && in_dark.contains(&dark)
}

fn painted(accent: [u8; 3], dark: bool) -> PreviewColor {
    let drawn = DrawnValues::DEFAULT.with_accent(PreviewColor(accent[0], accent[1], accent[2]));
    if dark {
        drawn.dark.preview.accent.fill
    } else {
        drawn.light.preview.accent.fill
    }
}

const UNACCENTED: [PreviewColor; 2] = [
    DrawnValues::DEFAULT.light.preview.accent.fill,
    DrawnValues::DEFAULT.dark.preview.accent.fill,
];

#[test]
fn the_pictures_take_the_system_accent_the_provider_reported() {
    tessera_ui::accent::report_system_accent(ORANGE);
    let picture = realized_picture();
    assert_ne!(painted(ORANGE, true), UNACCENTED[1]);
    assert!(fills(
        &picture,
        painted(ORANGE, false),
        painted(ORANGE, true)
    ));
    assert!(!fills(&picture, UNACCENTED[0], UNACCENTED[1]));
}

#[test]
fn the_pictures_take_the_user_accent_in_force() {
    tessera_ui::accent::report_system_accent([0x1d, 0x6c, 0xd2]);
    tessera_ui::plugin::notify_accent(Some(ORANGE));
    let picture = realized_picture();
    tessera_ui::plugin::notify_accent(None);
    assert!(fills(
        &picture,
        painted(ORANGE, false),
        painted(ORANGE, true)
    ));
}

#[test]
fn the_pictures_keep_their_drawn_values_while_no_accent_is_known() {
    assert!(fills(&realized_picture(), UNACCENTED[0], UNACCENTED[1]));
}
