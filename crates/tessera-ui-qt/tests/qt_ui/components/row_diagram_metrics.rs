// SPDX-License-Identifier: GPL-3.0-or-later
//! The pictures of the core: the diagram beside a Mouse switch and the previews of the pages.
//! The factory realizes them, and the drawing takes the values of `tessera-ui`: the QML holds
//! no measure of its own.

use crate::support;
use crate::support::fixtures::{OpenWindow, Probe};
use std::rc::Rc;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::diagram::{DiagramGeometry, RowDiagram};
use tessera_ui::preferences::pages::previews;
use tessera_ui::preview::artwork::{Artwork, Diagram, Playback};
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui_qt::peers::factory::QtFactory;
use tessera_ui_qt::preferences::pictures::diagram::shapes_json;
use tessera_ui_qt::profile::QtProfile;

crate::support::qt_tests! {
    fn a_picture_removed_from_a_card_is_cleared() {
        let open = OpenWindow::open();
        open.show(tessera_ui::SectionId::Mouse);
        let diagram = format!("{}-diagram", open.row("general.pointer-warp"));
        let image = format!("{diagram}-artwork");
        assert!(support::until(|| open.root.text_of(&image, "ready").as_deref() == Some("true")));
        assert!(open.root.set_text(&diagram, "shapes", ""));
        support::settle();
        assert_eq!(open.root.text_of(&image, "ready").as_deref(), Some("false"));
        assert_eq!(open.root.text_of(&image, "visible").as_deref(), Some("false"));
    }

    fn replacing_a_picture_waiting_for_budget_keeps_the_old_picture() {
        use tessera_ui::preview::artwork::{PictureBudget, PREPARED_BYTES_LIMIT};

        let open = OpenWindow::open();
        open.show(tessera_ui::SectionId::Mouse);
        let diagram = format!("{}-diagram", open.row("general.pointer-warp"));
        let image = format!("{diagram}-artwork");
        assert!(open.root.set_text(&diagram, "lessMotion", "true"));
        assert!(support::until(|| open.root.text_of(&image, "ready").as_deref() == Some("true")));
        let width = open.number(&image, "width").round() as u32;
        let height = open.number(&image, "height").round() as u32;
        let old = open.root.item_rgba(&image, width, height).expect("the old picture paints");
        let budget = PictureBudget::shared().reserve(PREPARED_BYTES_LIMIT).expect("the budget is free");
        let other = format!("{}-diagram", open.row("mouse.swaps-windows"));
        let replacement = open.root.text_of(&other, "shapes").expect("replacement picture key");
        assert!(open.root.set_text(&diagram, "shapes", &replacement));
        support::settle();
        let waiting = open.root.item_rgba(&image, width, height).expect("the old picture remains visible");
        drop(budget);
        assert_eq!(waiting, old, "the old picture must stay visible while the replacement waits");
        assert!(support::until(|| open.root.item_rgba(&image, width, height).is_some_and(|pixels| pixels != old)));
    }

    fn reduced_motion_enabled_in_an_open_window_shows_the_settled_picture() {
        let drawn = DrawnValues::DEFAULT;
        let geometry = RowDiagram::PointerFollowsFocus.geometry();
        let open = OpenWindow::builder().drawn(drawn).open();
        open.show(tessera_ui::SectionId::Mouse);
        let diagram = format!("{}-diagram", open.row("general.pointer-warp"));
        let image = format!("{diagram}-artwork");
        assert!(open.root.set_text(&diagram, "lessMotion", "true"));
        assert!(support::until(|| open.root.text_of(&image, "ready").as_deref() == Some("true")));
        assert!(open.root.set_text(&diagram, "lessMotion", "false"));
        let width = open.number(&image, "width").round() as u32;
        let height = open.number(&image, "height").round() as u32;
        let first = open.root.item_rgba(&image, width, height).expect("first frame");
        assert!(support::until(|| open.root.item_rgba(&image, width, height).is_some_and(|frame| frame != first)));
        assert!(open.root.set_text(&diagram, "lessMotion", "true"));
        support::settle();
        let width = open.number(&image, "width").round() as u32;
        let height = open.number(&image, "height").round() as u32;
        let dark = open.root.text_of(&diagram, "dark").as_deref() == Some("true");
        let expected = Artwork::Diagram(Diagram::for_geometry(&geometry, false).unwrap())
            .frame(dark, Some(tessera_ui::preview::preview_palette(&drawn, dark)), None, Playback::Still)
            .unwrap().raster(width, height).unwrap();
        let actual = tessera_ui::thumbnail::Thumbnail {
            width: width as usize,
            height: height as usize,
            rgba: open.root.item_rgba(&image, width, height).expect("the settled picture paints"),
        };
        tessera_ui_test_support::conformance::assert_artwork_pixels(&actual, &expected);
        let before = open.root.item_rgba(&image, width, height).unwrap();
        support::settle();
        assert_eq!(open.root.item_rgba(&image, width, height).unwrap(), before);
    }
    /// Mouse artwork is present in both schemes and actually paints in Qt.
    fn the_diagram_model_carries_what_the_core_paints() {
        let drawn = DrawnValues::DEFAULT;
        let geometry = RowDiagram::PointerFollowsFocus.geometry();
        let model: serde_json::Value = serde_json::from_str(&shapes_json(&drawn, &geometry, None)).unwrap();
        assert_eq!(model["width"].as_f64(), Some(f64::from(DiagramGeometry::ROW_COLUMN_WIDTH)));
        assert_eq!(model["height"].as_f64(), Some(f64::from(drawn.diagram.height)));
        for scheme in ["light", "dark"] {
            assert!(model[scheme].as_array().is_some_and(|ops| !ops.is_empty()), "fallback operations");
        }
        let open = OpenWindow::builder().drawn(drawn).open();
        open.show(tessera_ui::SectionId::Mouse);
        let diagram = format!("{}-diagram", open.row("general.pointer-warp"));
        let image = format!("{diagram}-artwork");
        assert!(open.root.set_text(&diagram, "lessMotion", "true"));
        assert!(support::until(|| open.root.text_of(&image, "ready").as_deref() == Some("true")));
        let width = open.number(&image, "width").round() as u32;
        let height = open.number(&image, "height").round() as u32;
        let dark = open.root.text_of(&diagram, "dark").as_deref() == Some("true");
        let expected = Artwork::Diagram(Diagram::for_geometry(&geometry, false).unwrap())
            .frame(dark, Some(tessera_ui::preview::preview_palette(&drawn, dark)), None, Playback::Still)
            .unwrap().raster(width, height).unwrap();
        let actual = tessera_ui::thumbnail::Thumbnail {
            width: width as usize,
            height: height as usize,
            rgba: open.root.item_rgba(&image, width, height).expect("the artwork paints"),
        };
        tessera_ui_test_support::conformance::assert_artwork_pixels(&actual, &expected);
    }

    /// The previews and the diagram of the core are nodes the factory realizes: each gets a
    /// peer of its kind, and the picture is drawn by the component of the profile.
    fn the_previews_and_the_diagram_of_the_core_are_realized() {
        let window = NodeId::root(Surface::Preferences).child("window");
        let page = window.child("page");
        let model = PreferencesModel::from_config(
            tessera_settings::Settings::default(),
            &Localizer::with_locale("en"),
        );
        let tree = Tree::new(
            TreeNode::new(window, NodeKind::Window).with_child(
                TreeNode::new(page.clone(), NodeKind::Page).with_children([
                    previews::layout_preview(&page, "tall", LayoutId::Tall, &DrawnValues::DEFAULT),
                    previews::row_diagram(&page, "mouse", RowDiagram::SwapOnDrag),
                    previews::spacing_preview(
                        &page,
                        previews::spacing_of(&model),
                        &DrawnValues::DEFAULT,
                    ),
                ]),
            ),
        )
        .expect("the ids are unique and nested");

        let mut realizer = Realizer::new(QtFactory::new(Rc::new(|_| {})));
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &Localizer::with_locale("en"),
                Placement::Containers,
            )
            .expect("the previews realize with container placement");

        let inventory = realizer.factory().inventory();
        for node in tree.nodes() {
            let peer = inventory
                .get(&node.id)
                .unwrap_or_else(|| panic!("the node {:?} has a peer", node.id));
            assert_eq!(peer.kind, node.kind);
        }
        let diagram = &inventory[&page.keyed("diagram", "mouse")];
        assert_eq!(diagram.kind, NodeKind::Diagram);
        assert_eq!(diagram.role, QtProfile::role(NodeKind::Diagram));
        assert_eq!(diagram.role.qml, "RowDiagram");
        let preview = &inventory[&page.keyed("preview", "tall")];
        assert_eq!(preview.kind, NodeKind::Preview);
        assert_eq!(preview.role, QtProfile::role(NodeKind::Preview));
        assert_eq!(preview.role.qml, "RowDiagram");
    }
    fn a_hidden_or_settled_picture_does_not_keep_a_timer() {
        let open = OpenWindow::open();
        open.show(tessera_ui::SectionId::Mouse);
        let diagram = format!("{}-diagram", open.row("general.pointer-warp"));
        let image = format!("{diagram}-artwork");
        assert!(open.root.set_text(&diagram, "lessMotion", "false"));
        assert!(support::until(|| open.root.text_of(&image, "wakePending").as_deref() == Some("true")));
        assert!(open.root.set_text(&diagram, "visible", "false"));
        assert!(support::until(|| open.root.text_of(&image, "wakePending").as_deref() == Some("false")));
        assert!(open.root.set_text(&diagram, "lessMotion", "true"));
        assert!(open.root.set_text(&diagram, "visible", "true"));
        assert!(support::until(|| open.root.text_of(&image, "ready").as_deref() == Some("true")));
        assert_eq!(open.root.text_of(&image, "wakePending").as_deref(), Some("false"));
    }

    fn two_visible_items_can_share_a_source_without_sharing_player_state() {
        let open = OpenWindow::open();
        open.show(tessera_ui::SectionId::Mouse);
        let first = format!("{}-diagram", open.row("general.pointer-warp"));
        let second = format!("{}-diagram", open.row("mouse.swaps-windows"));
        let first_image = format!("{first}-artwork");
        let second_image = format!("{second}-artwork");
        assert!(open.root.set_text(&first, "lessMotion", "true"));
        assert!(open.root.set_text(&second, "lessMotion", "true"));
        let same = open.root.text_of(&first, "shapes").expect("first source");
        assert!(open.root.set_text(&second, "shapes", &same));
        assert!(support::until(|| open.root.text_of(&first_image, "ready").as_deref() == Some("true") && open.root.text_of(&second_image, "ready").as_deref() == Some("true")));
        let width = open.number(&second_image, "width").round() as u32;
        let height = open.number(&second_image, "height").round() as u32;
        let expected = open.root.item_rgba(&first_image, width, height).unwrap();
        assert!(support::until(|| open.root.item_rgba(&second_image, width, height).as_ref() == Some(&expected)));
        assert!(open.root.set_text(&first, "shapes", ""));
        support::settle();
        assert_eq!(open.root.item_rgba(&second_image, width, height).unwrap(), expected);
    }
}
