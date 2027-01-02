// SPDX-License-Identifier: GPL-3.0-or-later
//! The room inside the box that says the permission is missing: the padding of the core above and
//! below its text, when the page opens and after the state of the grant changes.
//!
//! Red when the box keeps room that no content fills, or when its text touches the edge. The views
//! are in no window.

use std::rc::Rc;
use std::sync::Arc;

use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::NSView;
use objc2_foundation::{NSPoint, NSRect, NSSize};
use tessera_i18n::Localizer;
use tessera_ui::UnsupportedOpener;
use tessera_ui::preferences::pages::permission::{PermissionPageState, page_id};
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::{Inset, container_hints};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_macos::peers::AppKitFactory;
use tessera_ui_macos::preferences::permission::{content_id, window_id};

const WIDTH: f64 = 600.0;

fn tree(page: &PermissionPageState) -> Tree {
    Tree::of(
        TreeNode::new(window_id(), NodeKind::Group)
            .with_child(TreeNode::new(content_id(), NodeKind::Group).with_child(page.tree())),
    )
}

pub fn run() {
    let mtm = MainThreadMarker::new().expect("runner must own the main thread");
    let words = Localizer::with_locale("en");
    let mut realizer = Realizer::new(AppKitFactory::new(
        mtm,
        Arc::new(UnsupportedOpener),
        Rc::new(|_| {}),
    ));
    let host = NSView::initWithFrame(
        NSView::alloc(mtm),
        NSRect::new(NSPoint::ZERO, NSSize::new(WIDTH, 900.0)),
    );
    let mut page = PermissionPageState::new(&content_id());
    // Refused, given, then withdrawn, which has a text of its own.
    for trusted in [false, true, false] {
        page.observe(trusted);
        let state = page.state();
        let tree = tree(&page);
        realizer
            .realize(&tree, &DrawnValues::DEFAULT, &words, Placement::Containers)
            .expect("containers need no frame");
        if !page.listed() {
            continue;
        }
        let view = |id| {
            realizer
                .factory()
                .view_of(id)
                .unwrap_or_else(|| panic!("no view for {id}"))
        };
        let root = view(&tree.root().id);
        if !root.isDescendantOf(&host) {
            host.addSubview(&root);
            root.widthAnchor()
                .constraintEqualToConstant(WIDTH)
                .setActive(true);
        }
        for _ in 0..2 {
            root.setNeedsLayout(true);
            host.layoutSubtreeIfNeeded();
        }

        let banner = tree
            .get(&page_id(&content_id()).keyed("banner", "status"))
            .expect("the box of the state");
        let Some(Inset::Drawn { block, top, .. }) =
            container_hints(banner, false, &DrawnValues::DEFAULT).pad
        else {
            panic!("the core gives the box no padding of its own");
        };
        let shown = view(&banner.id);
        let bounds = shown.bounds();
        // The first and the last edge of `part`, from the top of the box.
        let edges = |part: &NSView| {
            let own = part.alignmentRectForFrame(part.bounds());
            let rect = shown.convertRect_fromView(own, Some(part));
            if shown.isFlipped() {
                (rect.min().y, rect.max().y)
            } else {
                (bounds.max().y - rect.max().y, bounds.max().y - rect.min().y)
            }
        };
        let lines: Vec<_> = banner.children[0]
            .children
            .iter()
            .map(|line| edges(&view(&line.id)))
            .collect();
        assert!(!lines.is_empty(), "{state:?}: the box has no text");
        let above = lines.iter().map(|line| line.0).fold(f64::MAX, f64::min);
        let below = bounds.size.height - lines.iter().map(|line| line.1).fold(f64::MIN, f64::max);
        for (side, got, want) in [
            ("above the text", above, block + top),
            ("below the text", below, block),
        ] {
            assert!(
                (got - f64::from(want)).abs() <= 1.0,
                "{state:?}: {got} pt {side}, {want} pt wanted, in {bounds:?}"
            );
        }
    }
}
