// SPDX-License-Identifier: GPL-3.0-or-later
use std::num::NonZeroU16;

use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::Surface as TreeSurface;
use tessera_ui::toolkit::layout::{Align, Axis, Compact, LayoutSpec, SizeRule};
use tessera_ui::toolkit::realize::{Placement, Realizer};

use super::*;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn horizontal_fraction_allocates_proportionally_and_stacks_when_compact() {
    if !crate::preferences::display_available(
        "horizontal_fraction_allocates_proportionally_and_stacks_when_compact",
    ) {
        return;
    }
    gtk4::test_synced(|| {
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.Tessera.PeersModFractionTest")
            .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
            .build();
        let localizer = Rc::new(Localizer::with_locale("en"));
        let mut realizer = Realizer::new(GtkFactory::new(
            &app,
            Rc::clone(&localizer),
            Rc::new(|_| {}),
        ));

        let root_id = NodeId::root(TreeSurface::Preferences);
        let split_id = root_id.child("split");
        let gallery_id = split_id.child("gallery");
        let detail_id = split_id.child("detail");
        let tree = Tree::new(
            TreeNode::new(root_id, NodeKind::Window).with_child(
                TreeNode::new(split_id, NodeKind::Group)
                    .with_layout(LayoutSpec {
                        axis: Axis::Horizontal,
                        align: Align::Stretch,
                        size: SizeRule::Fill,
                        compact: Compact::Stack,
                        flush: true,
                        ..LayoutSpec::of(NodeKind::Group)
                    })
                    .with_child(
                        TreeNode::new(gallery_id.clone(), NodeKind::List)
                            .with_layout(LayoutSpec {
                                size: SizeRule::Fraction(
                                    1,
                                    NonZeroU16::new(3).expect("three is non-zero"),
                                ),
                                ..LayoutSpec::of(NodeKind::List)
                            })
                            .with_child(
                                TreeNode::new(gallery_id.child("row"), NodeKind::ListRow)
                                    .with_text(TextRef::new(tessera_i18n::ids::UI_TAB_LAYOUTS)),
                            ),
                    )
                    .with_child(
                        TreeNode::new(detail_id.clone(), NodeKind::Card)
                            .with_layout(LayoutSpec {
                                size: SizeRule::Fill,
                                flush: true,
                                ..LayoutSpec::of(NodeKind::Card)
                            })
                            .with_child(
                                TreeNode::new(detail_id.child("info"), NodeKind::Info)
                                    .with_text(TextRef::new(tessera_i18n::ids::UI_TAB_LAYOUTS)),
                            ),
                    ),
            ),
        )
        .expect("unique ids");

        let before = gtk4::Window::list_toplevels();
        realizer
            .realize(
                &tree,
                &DrawnValues::for_design(Design::Xfce),
                &localizer,
                Placement::Containers,
            )
            .expect("realize succeeds");

        let window = gtk4::Window::list_toplevels()
            .into_iter()
            .find(|w| !before.contains(w))
            .and_downcast::<gtk4::Window>()
            .expect("realization created window");
        fn find_flow(widget: &gtk4::Widget) -> Option<FlowWidget> {
            if let Ok(flow) = widget.clone().downcast::<FlowWidget>() {
                return Some(flow);
            }
            let mut child = widget.first_child();
            while let Some(c) = child {
                if let Some(found) = find_flow(&c) {
                    return Some(found);
                }
                child = c.next_sibling();
            }
            None
        }
        let inner = find_flow(window.upcast_ref()).expect("inner FlowWidget");
        let split = inner.parent().expect("split parent");
        let gallery = inner.first_child().expect("gallery widget");
        let detail = gallery.next_sibling().expect("detail widget");
        window.present();
        window.allocate(900, 500, -1, None);
        assert_eq!(gallery.width(), 300, "1/3 fraction takes 300 of 900");
        assert!(
            (550..=600).contains(&detail.width()),
            "Fill takes remaining ~2/3 of 900 (got {})",
            detail.width()
        );

        realizer.factory().set_compact(true);
        window.allocate(400, 500, -1, None);
        assert_eq!(gallery.width(), 400, "compact stack gallery fills width");
        assert!(
            (350..=400).contains(&detail.width()),
            "compact stack detail fills width (got {})",
            detail.width()
        );
        let gallery_bounds = gallery.compute_bounds(&split).expect("gallery bounds");
        let detail_bounds = detail.compute_bounds(&split).expect("detail bounds");
        assert!(
            detail_bounds.y() >= gallery_bounds.y() + gallery_bounds.height(),
            "compact stack places detail below gallery"
        );
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn stepper_label_shows_the_value_of_the_number() {
    if !crate::preferences::display_available("stepper_label_shows_the_value_of_the_number") {
        return;
    }
    gtk4::test_synced(|| {
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.Tessera.PeersModStepperTest")
            .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
            .build();
        let localizer = Rc::new(Localizer::with_locale("en"));
        let mut realizer = Realizer::new(GtkFactory::new(
            &app,
            Rc::clone(&localizer),
            Rc::new(|_| {}),
        ));
        let root_id = NodeId::root(TreeSurface::Preferences);
        let list_id = root_id.child("list");
        let row_id = list_id.child("row");
        let tree = Tree::new(
            TreeNode::new(root_id, NodeKind::Window).with_child(
                TreeNode::new(list_id, NodeKind::List).with_child(
                    TreeNode::new(row_id.clone(), NodeKind::ListRow)
                        .with_text(TextRef::new(tessera_i18n::ids::UI_TAB_LAYOUTS))
                        .with_child(
                            TreeNode::new(row_id.child("control"), NodeKind::Number)
                                .with_stepper()
                                .with_state(NodeState::Number(NumberState {
                                    value: 4,
                                    low: 1,
                                    high: 8,
                                    step: 1,
                                    draft: None,
                                })),
                        ),
                ),
            ),
        )
        .expect("unique ids");
        let before = gtk4::Window::list_toplevels();
        realizer
            .realize(
                &tree,
                &DrawnValues::for_design(Design::Xfce),
                &localizer,
                Placement::Containers,
            )
            .expect("realize succeeds");
        let window = gtk4::Window::list_toplevels()
            .into_iter()
            .find(|w| !before.contains(w))
            .and_downcast::<gtk4::Window>()
            .expect("realization created window");
        fn find_value(widget: &gtk4::Widget) -> Option<gtk4::Entry> {
            if let Ok(value_box) = widget.clone().downcast::<gtk4::Entry>()
                && value_box.has_css_class("tessera-stepper-value")
            {
                return Some(value_box);
            }
            let mut child = widget.first_child();
            while let Some(c) = child {
                if let Some(found) = find_value(&c) {
                    return Some(found);
                }
                child = c.next_sibling();
            }
            None
        }
        let value_box = find_value(window.upcast_ref()).expect("the box of the stepper");
        assert_eq!(value_box.text(), "4");
        window.close();
    });
}

mod compact;
mod search_focus;
