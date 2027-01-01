// SPDX-License-Identifier: GPL-3.0-or-later
//! The width of the controls the Mac draws itself: a permission level is never under the least
//! width of the core, the levels share the line their group spans, and a button without a bezel
//! keeps the room of a push button beside its title.
//!
//! Main thread only; no window.

use std::rc::Rc;
use std::sync::Arc;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSSegmentedControl, NSView};
use objc2_core_foundation::CGSize;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{Look, NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Axis, LayoutSpec, SizeRule, Span, TranslationTable};
use tessera_ui::toolkit::names::Measure;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui::{Design, UnsupportedOpener};
use tessera_ui_macos::peers::AppKitFactory;
use tessera_ui_tables::macos::AppKitTable;

const LONG: &str = "a level with a long name";

fn id(name: &'static str) -> NodeId {
    NodeId::root(Surface::Preferences).child(name)
}

fn levels(name: &'static str, words: [&'static str; 3], span: Span) -> TreeNode {
    let chips = words.map(|word| {
        TreeNode::new(id(name).child(word), NodeKind::Chip)
            .with_text(TextRef::verbatim(word))
            .with_layout(LayoutSpec {
                size: SizeRule::AtLeast(Measure::LevelMinWidth),
                ..LayoutSpec::of(NodeKind::Chip)
            })
    });
    TreeNode::new(id(name), NodeKind::Group)
        .with_look(Look::Levels)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            span,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(chips)
}

fn button(name: &'static str, flush: bool) -> TreeNode {
    TreeNode::new(id(name), NodeKind::Button)
        .with_text(TextRef::verbatim("Turn off"))
        .with_look(Look::Borderless)
        .with_layout(LayoutSpec {
            flush,
            ..LayoutSpec::of(NodeKind::Button)
        })
}

fn widths(view: &NSView) -> Vec<f64> {
    let control = view
        .downcast_ref::<NSSegmentedControl>()
        .expect("the levels are one segmented control");
    (0..control.segmentCount())
        .map(|at| control.widthForSegment(at))
        .collect()
}

pub fn run() {
    let mtm = MainThreadMarker::new().expect("runner must own the main thread");
    let drawn = DrawnValues::for_design(Design::MacOs);
    let root = NodeId::root(Surface::Preferences);
    let tree = Tree::new(TreeNode::new(root, NodeKind::Group).with_children(vec![
        levels("short", ["I", "II", "III"], Span::Content),
        levels("long", ["I", "II", LONG], Span::Content),
        levels("line", ["I", "II", "III"], Span::Full),
        button("push", false),
        button("flush", true),
    ]))
    .expect("the ids are unique and nested");
    let mut realizer = Realizer::new(AppKitFactory::new(
        mtm,
        Arc::new(UnsupportedOpener),
        Rc::new(|_| {}),
    ));
    realizer
        .realize(
            &tree,
            &drawn,
            &Localizer::with_locale("en"),
            Placement::Containers,
        )
        .expect("containers need no frame");
    let view = |name| -> Retained<NSView> {
        realizer
            .factory()
            .view_of(&id(name))
            .expect("the node has a view")
    };

    let least = f64::from(AppKitTable.metric(Measure::LevelMinWidth));
    assert_eq!(widths(&view("short")), [least; 3], "short levels");
    let long = widths(&view("long"));
    assert_eq!(long[..2], [least; 2], "the short levels beside a long one");
    assert!(long[2] > least, "a long level keeps its text, got {long:?}");

    let line = view("line");
    line.setFrameSize(CGSize::new(3.0 * least + 90.0, 24.0));
    assert_eq!(widths(&line), [least + 30.0; 3], "the levels fill the line");

    let room =
        view("push").intrinsicContentSize().width - view("flush").intrinsicContentSize().width;
    assert_eq!(
        room,
        f64::from(2 * (drawn.button_padding_inline + AppKitTable.metric(Measure::Hairline))),
        "the room beside the title of a button without a bezel"
    );
}
