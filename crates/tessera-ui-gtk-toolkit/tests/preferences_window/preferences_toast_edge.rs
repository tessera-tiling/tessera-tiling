// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::preferences::pages::notices::toast;
use tessera_ui::toolkit::component::{Level, NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::{DrawnValues, ToastValues};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::LayoutSpec;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_gtk_toolkit::peers::GtkFactory;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_toast_keeps_the_edge_gap_of_the_core() {
    gtk4::test_synced(|| {
        let app = support::application("app.tesseratiling.test.preferences_toast_edge");
        let drawn = DrawnValues {
            toast: ToastValues {
                edge_gap: 217,
                ..DrawnValues::DEFAULT.toast
            },
            ..DrawnValues::DEFAULT
        };
        let window = NodeId::root(Surface::Preferences).child("window");
        let tree = Tree::new(
            TreeNode::new(window.clone(), NodeKind::Window)
                .with_text(TextRef::new(tessera_i18n::ids::UI_PREFERENCES_TITLE))
                .with_children([TreeNode::new(window.keyed("toast", "t"), NodeKind::Toast)
                    .with_text(TextRef::new(tessera_i18n::ids::UI_TOAST_TILING_ON))]),
        )
        .expect("a window with one toast");
        let localizer = Localizer::with_locale("en");
        let mut realizer = Realizer::new(GtkFactory::new(
            &app,
            Rc::new(Localizer::with_locale("en")),
            Rc::new(|_| {}),
        ));
        realizer
            .realize(&tree, &drawn, &localizer, Placement::Containers)
            .expect("the tree realizes");
        support::settle();

        let toast = gtk4::Window::list_toplevels()
            .iter()
            .flat_map(|top| support::widgets_under(top.upcast_ref()))
            .find(|w| w.css_classes().iter().any(|c| c == "tessera-drawn-toast"))
            .expect("the toast widget");
        assert_eq!(toast.margin_bottom(), 217);
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn toast_with_undo_keeps_focus_on_mounted_control_and_tab_reaches_undo() {
    gtk4::test_synced(|| {
        let app = support::application("app.tesseratiling.test.preferences_toast_focus");
        let window_id = NodeId::root(Surface::Preferences).child("window");
        let control_id = window_id.child("control");
        let build_tree = |with_toast: bool| {
            let mut root = TreeNode::new(window_id.clone(), NodeKind::Window)
                .with_text(TextRef::new(tessera_i18n::ids::UI_PREFERENCES_TITLE))
                .with_child(
                    TreeNode::new(control_id.clone(), NodeKind::Button)
                        .with_text(TextRef::new(tessera_i18n::ids::UI_BUTTON_CLOSE)),
                );
            if with_toast {
                root = root.with_child(toast(
                    &window_id,
                    "removed",
                    Level::Info,
                    TextRef::new(tessera_i18n::ids::UI_RULES_REMOVED),
                    Some(TextRef::new(tessera_i18n::ids::UI_RULES_UNDO)),
                ));
            }
            Tree::new(root).expect("a window with a mounted control")
        };

        let localizer = Localizer::with_locale("en");
        let mut realizer = Realizer::new(GtkFactory::new(
            &app,
            Rc::new(Localizer::with_locale("en")),
            Rc::new(|_| {}),
        ));
        realizer
            .realize(
                &build_tree(false),
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Containers,
            )
            .expect("initial tree realizes");

        let window = realizer
            .factory()
            .native(&window_id)
            .and_downcast::<gtk4::Window>()
            .expect("native window");
        let control = realizer
            .factory()
            .native(&control_id)
            .expect("mounted control");
        window.present();
        assert!(
            support::wait_until(|| window.is_active()),
            "window becomes active"
        );
        assert!(control.grab_focus(), "mounted control takes keyboard focus");
        assert!(
            support::wait_until(
                || gtk4::prelude::RootExt::focus(&window).as_ref() == Some(&control)
            ),
            "keyboard focus sits on the mounted control before the toast appears"
        );

        realizer
            .realize(
                &build_tree(true),
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Containers,
            )
            .expect("updated tree with undo toast realizes");
        support::settle();

        let undo_id = window_id.keyed("toast", "removed").child("action");
        let undo = realizer
            .factory()
            .native(&undo_id)
            .and_downcast::<gtk4::Button>()
            .expect("undo button realizes inside the toast");
        assert!(undo.is_mapped(), "undo button is mapped on screen");
        assert_eq!(
            undo.label().as_deref(),
            Some(localizer.text("ui-rules-undo").as_str())
        );

        assert_eq!(
            gtk4::prelude::RootExt::focus(&window).as_ref(),
            Some(&control),
            "keyboard focus stays on the mounted control when the undo toast appears"
        );
        assert!(
            !undo.has_focus(),
            "keyboard focus must not jump to the undo button"
        );

        assert!(
            window.child_focus(gtk4::DirectionType::TabForward),
            "Tab moves focus forward inside the window"
        );
        assert_eq!(
            gtk4::prelude::RootExt::focus(&window).as_ref(),
            Some(undo.upcast_ref::<gtk4::Widget>()),
            "Tab reaches the undo button"
        );

        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_action_toast_in_a_scrolling_page_floats_at_the_window_bottom() {
    gtk4::test_synced(|| {
        let app = support::application("app.tesseratiling.test.preferences_toast_floats");
        let window_id = NodeId::root(Surface::Preferences).child("window");
        let page = window_id.child("page");
        let rows = (0..60).map(|row| {
            TreeNode::new(page.keyed("row", row.to_string()), NodeKind::Button)
                .with_text(TextRef::new(tessera_i18n::ids::UI_BUTTON_CLOSE))
        });
        let tree = Tree::new(
            TreeNode::new(window_id.clone(), NodeKind::Window)
                .with_text(TextRef::new(tessera_i18n::ids::UI_PREFERENCES_TITLE))
                .with_child(
                    TreeNode::new(page.clone(), NodeKind::Page)
                        .with_layout(LayoutSpec {
                            scrolls: true,
                            ..LayoutSpec::of(NodeKind::Page)
                        })
                        .with_children(rows)
                        .with_child(toast(
                            &page,
                            "moved",
                            Level::Info,
                            TextRef::new(tessera_i18n::ids::UI_RULES_REMOVED),
                            Some(TextRef::new(tessera_i18n::ids::UI_RULES_UNDO)),
                        )),
                ),
        )
        .expect("a window with a long page and a toast");
        let localizer = Localizer::with_locale("en");
        let mut realizer = Realizer::new(GtkFactory::new(
            &app,
            Rc::new(Localizer::with_locale("en")),
            Rc::new(|_| {}),
        ));
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &localizer,
                Placement::Containers,
            )
            .expect("the tree realizes");
        let window = realizer
            .factory()
            .native(&window_id)
            .and_downcast::<gtk4::Window>()
            .expect("native window");
        window.set_default_size(1120, 780);
        window.present();
        assert!(
            support::wait_until(|| window.is_active()),
            "window becomes active"
        );
        support::settle_layout();

        let toast = realizer
            .factory()
            .native(&page.keyed("toast", "moved"))
            .expect("the toast widget");
        assert!(
            toast
                .ancestor(gtk4::ScrolledWindow::static_type())
                .is_none(),
            "the toast floats over the window, not inside the scrolling page"
        );
        assert!(toast.is_mapped(), "the toast is on screen");
        let bounds = toast
            .compute_bounds(&window)
            .expect("the toast sits in the window");
        let bottom = bounds.y() + bounds.height();
        let height = window.height() as f32;
        let gap = DrawnValues::DEFAULT.toast.edge_gap as f32;
        assert!(
            (height - bottom - gap).abs() <= 1.0,
            "the toast ends at {bottom}, {gap} px above the window bottom at {height}"
        );

        window.close();
    });
}
