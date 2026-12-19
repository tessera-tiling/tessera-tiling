// SPDX-License-Identifier: GPL-3.0-or-later
use super::fixture::*;
use crate::support;

fn controller<T: IsA<gtk4::EventController> + IsA<gtk4::glib::Object>>(widget: &gtk4::Widget) -> T {
    let controllers = widget.observe_controllers();
    (0..controllers.n_items())
        .filter_map(|at| controllers.item(at))
        .find_map(|controller| controller.downcast::<T>().ok())
        .unwrap_or_else(|| panic!("no {} on the widget", std::any::type_name::<T>()))
}

fn has_controller<T: IsA<gtk4::EventController>>(widget: &gtk4::Widget) -> bool {
    let controllers = widget.observe_controllers();
    (0..controllers.n_items())
        .filter_map(|at| controllers.item(at))
        .any(|controller| controller.is::<T>())
}

fn drop_on(card: &gtk4::Widget, text: &str) -> bool {
    controller::<gtk4::DropTarget>(card).emit_by_name::<bool>(
        "drop",
        &[&gtk4::glib::BoxedValue(text.to_value()), &0.0_f64, &0.0_f64],
    )
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_window_row_is_dragged_by_the_name_the_core_gives_it() {
    gtk4::test_synced(|| {
        let (window, _) = present("drag-source", windows(), &[]);
        let root = window.upcast_ref::<gtk4::Widget>();
        let mut up = Some(row_control::<gtk4::DropDown>(root, "1").upcast::<gtk4::Widget>());
        let row = std::iter::from_fn(|| {
            let widget = up.take()?;
            up = widget.parent();
            Some(widget)
        })
        .find(has_controller::<gtk4::DragSource>)
        .expect("a widget of the row carries the drag source");
        let provider = controller::<gtk4::DragSource>(&row)
            .emit_by_name::<Option<gtk4::gdk::ContentProvider>>("prepare", &[&0.0_f64, &0.0_f64])
            .expect("a row offers its window");
        let text = provider
            .value(String::static_type())
            .expect("the row carries text")
            .get::<String>()
            .expect("a string");
        assert_eq!(text, "tessera-window:1");
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_window_dropped_on_another_area_card_moves_there_and_offers_undo() {
    gtk4::test_synced(|| {
        let (window, changes) = present("drag-drop", windows(), &[]);
        let root = window.upcast_ref::<gtk4::Widget>();
        assert!(drop_on(&card(root, 1), "tessera-window:1"));
        support::settle();
        assert_eq!(moves(&changes), vec![(1, 1)]);
        assert!(
            texts(root).contains(&"Firefox moved to Workspace 2.".to_owned()),
            "the move is reported like the pop-up's: {:?}",
            texts(root)
        );
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_drop_the_page_does_not_offer_changes_nothing() {
    gtk4::test_synced(|| {
        let (window, changes) = present("drag-refused", windows(), &[]);
        let root = window.upcast_ref::<gtk4::Widget>();
        assert!(!drop_on(&card(root, 0), "tessera-window:1"), "its own area");
        assert!(!drop_on(&card(root, 1), "plain text"), "not a window");
        assert!(!drop_on(&card(root, 1), "tessera-window:99"), "no such row");
        support::settle();
        assert!(moves(&changes).is_empty());
        window.close();
    });
}
