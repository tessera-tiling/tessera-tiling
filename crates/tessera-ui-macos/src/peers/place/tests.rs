// SPDX-License-Identifier: GPL-3.0-or-later
use std::num::NonZeroU16;
use std::rc::Rc;
use std::sync::Arc;

use objc2::MainThreadMarker;
use objc2_app_kit::{NSStackView, NSView};
use objc2_foundation::NSSize;
use tessera_ui::UnsupportedOpener;
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Axis, LayoutSpec, SizeRule};
use tessera_ui::toolkit::realize::{Placement, Realizer};

use crate::peers::AppKitFactory;

#[test]
fn horizontal_fraction_one_third_and_fill_split_one_to_two() {
    let Some(mtm) = MainThreadMarker::new() else {
        // AppKit view layout requires the main thread.
        return;
    };
    let mut realizer = Realizer::new(AppKitFactory::new(
        mtm,
        Arc::new(UnsupportedOpener),
        Rc::new(|_| {}),
    ));
    let parent_id = NodeId::root(Surface::Preferences).child("split");
    let left_id = parent_id.child("gallery");
    let right_id = parent_id.child("detail");
    let tree = Tree::new(
        TreeNode::new(parent_id.clone(), NodeKind::Group)
            .with_layout(LayoutSpec {
                axis: Axis::Horizontal,
                gap: None,
                ..LayoutSpec::of(NodeKind::Group)
            })
            .with_child(
                TreeNode::new(left_id, NodeKind::List).with_layout(LayoutSpec {
                    size: SizeRule::Fraction(1, NonZeroU16::new(3).expect("three is not zero")),
                    ..LayoutSpec::of(NodeKind::List)
                }),
            )
            .with_child(
                TreeNode::new(right_id, NodeKind::Group).with_layout(LayoutSpec {
                    size: SizeRule::Fill,
                    ..LayoutSpec::of(NodeKind::Group)
                }),
            ),
    )
    .expect("valid split tree");

    realizer
        .realize(
            &tree,
            &DrawnValues::DEFAULT,
            &tessera_i18n::Localizer::with_locale(tessera_i18n::FALLBACK_LOCALE),
            Placement::Containers,
        )
        .expect("containers realize");

    let host = NSView::new(mtm);
    let stack = realizer
        .factory()
        .view_of(&parent_id)
        .expect("split peer view")
        .downcast::<NSStackView>()
        .expect("split stack");
    host.addSubview(&stack);
    stack.setFrameSize(NSSize::new(900.0, 300.0));
    stack
        .widthAnchor()
        .constraintEqualToConstant(900.0)
        .setActive(true);
    stack
        .heightAnchor()
        .constraintEqualToConstant(300.0)
        .setActive(true);
    host.layoutSubtreeIfNeeded();

    let views = stack.arrangedSubviews();
    let left_width = views.objectAtIndex(0).frame().size.width;
    let right_width = views.objectAtIndex(1).frame().size.width;
    assert!(
        (left_width - 300.0).abs() < 1.0,
        "expected Fraction(1, 3) width 300.0, got {left_width}"
    );
    assert!(
        (right_width - 600.0).abs() < 1.0,
        "expected Fill width 600.0, got {right_width}"
    );
}
