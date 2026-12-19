// SPDX-License-Identifier: GPL-3.0-or-later
//! A segmented strip the core declares with more children than the old provider cap:
//! every segment stays on one line, in the order of the core.

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{Look, NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Align, Axis, LayoutSpec};
use tessera_ui::toolkit::names::Spacing;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_gtk_toolkit::peers::GtkFactory;

use crate::support;

fn strip_id() -> NodeId {
    NodeId::root(Surface::Preferences).child("segments")
}

/// A segmented group of seventeen chips with distinct ids and one-letter labels.
fn seventeen_segments() -> TreeNode {
    let strip = strip_id();
    let chips = (0..17).map(|index| {
        let label = format!("{index:x}");
        TreeNode::new(strip.keyed("seg", label.clone()), NodeKind::Chip)
            .with_text(TextRef::verbatim(label))
    });
    TreeNode::new(strip_id(), NodeKind::Group)
        .with_look(Look::Segmented)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::Tight),
            wrap: true,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(chips)
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn seventeen_segments_fit_in_one_row_in_core_order() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.test.preferences_areas.segments")
            .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
            .build();
        let localizer = Localizer::with_locale("en");
        let mut realizer = Realizer::new(GtkFactory::new(
            &app,
            Rc::new(Localizer::with_locale("en")),
            Rc::new(|_| {}),
        ));
        realizer
            .realize(
                &Tree::new(seventeen_segments()).expect("the strip tree"),
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Containers,
            )
            .expect("the strip realizes with container placement");
        let strip = realizer
            .factory()
            .native(&strip_id())
            .expect("the strip widget")
            .downcast::<gtk4::FlowBox>()
            .expect("the strip is a FlowBox");
        // A viewport wide enough for seventeen short segments (CI Xvfb is 1280 wide).
        let window = gtk4::Window::builder()
            .decorated(false)
            .default_width(1200)
            .default_height(400)
            .child(&strip)
            .build();
        window.present();
        support::settle_until("the seventeen segments are laid out", || {
            strip.is_mapped() && strip.observe_children().n_items() == 17
        });
        // One line for every segment the core declares, not the old provider cap.
        assert_eq!(
            strip.max_children_per_line(),
            17,
            "the strip holds the core's segment count per line"
        );
        let model = strip.observe_children();
        let expected: Vec<String> = (0..17).map(|index| format!("{index:x}")).collect();
        let mut tops = Vec::new();
        for (at, want) in expected.iter().enumerate() {
            let item = model
                .item(at as u32)
                .expect("a widget per segment")
                .downcast::<gtk4::FlowBoxChild>()
                .expect("FlowBox children");
            let button = item
                .child()
                .expect("a segment control")
                .downcast::<gtk4::ToggleButton>()
                .expect("segments are chips");
            assert_eq!(
                button.label().as_deref(),
                Some(want.as_str()),
                "segment {at} keeps the core order"
            );
            let top = item
                .compute_bounds(&strip)
                .expect("laid-out segments have bounds")
                .y();
            tops.push(top);
        }
        assert!(
            tops.iter().all(|top| top.to_bits() == tops[0].to_bits()),
            "all seventeen segments share one row top: {tops:?}"
        );
        window.close();
    });
}
