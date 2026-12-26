// SPDX-License-Identifier: GPL-3.0-or-later
//! A preview beside the name it pictures says nothing the name does not: the tree marks it
//! decorative once (S6), so every library keeps it out of the accessibility tree the same way
//! and none decides it from the neighbours. The size it is drawn at is the one the core gave.

use std::rc::Rc;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::pages::previews::{layout_preview, spacing_preview};
use tessera_ui::toolkit::component::{PreviewSpacing, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::Rect;

fn parent() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

#[test]
fn a_decorative_preview_is_hidden_from_assistive_technology_and_has_the_given_size() {
    let drawn = DrawnValues::DEFAULT;
    let area = drawn.preview.area;
    let preview = layout_preview(&parent(), LayoutId::Tall.key(), LayoutId::Tall, &drawn);

    assert!(
        preview.decorative,
        "a layout preview sits beside its layout's name and is hidden from assistive technology"
    );
    let frame = preview.preview.expect("a preview declares its frame");
    assert_eq!(
        frame.aspect,
        f64::from(area.height()) / f64::from(area.width()),
        "the picture keeps the aspect of the area the core drew it in"
    );
    assert_eq!(frame.cap_width, Some(f64::from(area.width())));
}

#[test]
fn the_spacing_picture_is_spoken_because_no_name_stands_beside_it() {
    let preview = spacing_preview(&parent(), PreviewSpacing::default(), &DrawnValues::DEFAULT);
    assert!(
        !preview.decorative,
        "its description is the only way to know what it shows"
    );
}

/// The peer learns it from the tree: a library never works it out from the neighbours.
#[test]
fn the_node_a_library_receives_carries_the_decorative_mark() {
    let preview = layout_preview(
        &parent(),
        LayoutId::Tall.key(),
        LayoutId::Tall,
        &DrawnValues::DEFAULT,
    );
    let handed = |node: &TreeNode| {
        ResolvedNode::of(
            node,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 10,
                height: 10,
            }),
            &Localizer::with_locale("en"),
            Rc::new(DrawnValues::DEFAULT),
        )
    };
    let spoken = handed(&preview.clone().with_decorative(false));
    let hidden = handed(&preview);
    assert!(hidden.decorative);
    assert!(!spoken.decorative);
    assert_ne!(hidden, spoken, "a change of the mark updates the peer");
}
