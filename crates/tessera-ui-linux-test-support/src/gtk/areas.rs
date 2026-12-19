// SPDX-License-Identifier: GPL-3.0-or-later
//! Finders and actions for the realized "Areas and windows" page: its cards, the controls of
//! a row and the buttons the tree declares, found by what they show and not by a name of their own.

use gtk4::prelude::*;

use super::{find_widget, walk};

/// The class of a drawn card.
const CARD_CLASS: &str = "tessera-drawn-card";

/// The cards under `board`, in display order.
pub fn cards(board: &gtk4::Widget) -> Vec<gtk4::Widget> {
    let mut found = Vec::new();
    walk(board, &mut |widget| {
        if widget.has_css_class(CARD_CLASS) {
            found.push(widget.clone());
        }
    });
    found
}

/// Presses `card` as a click does: the release of its gesture.
pub fn press_card(card: &gtk4::Widget) {
    let controllers = card.observe_controllers();
    let gesture = (0..controllers.n_items())
        .filter_map(|at| controllers.item(at))
        .find_map(|controller| controller.downcast::<gtk4::GestureClick>().ok())
        .expect("a card carries its click gesture");
    gesture.emit_by_name::<()>("released", &[&1_i32, &0.0_f64, &0.0_f64]);
}

/// The control of type `T` of the row of the window `id`: the peers name it with the id.
pub fn row_control<T: IsA<gtk4::Widget>>(root: &gtk4::Widget, id: &str) -> T {
    find_widget(root, &|widget| {
        widget.widget_name() == id && widget.is::<T>()
    })
    .and_downcast()
    .unwrap_or_else(|| panic!("no {} named {id}", std::any::type_name::<T>()))
}

/// The first widget of type `T` under `root` that `is` accepts.
pub fn find_by<T: IsA<gtk4::Widget>>(root: &gtk4::Widget, is: impl Fn(&T) -> bool) -> Option<T> {
    find_widget(root, &|widget| widget.downcast_ref::<T>().is_some_and(&is)).and_downcast()
}

/// The button under `root` that shows `label`.
pub fn button_labelled(root: &gtk4::Widget, label: &str) -> gtk4::Button {
    find_by(root, |button: &gtk4::Button| {
        button.label().as_deref() == Some(label)
            || find_by(button.upcast_ref(), |child: &gtk4::Label| {
                child.text() == label
            })
            .is_some()
    })
    .unwrap_or_else(|| panic!("no button labelled {label}"))
}

/// The label under `root` that shows exactly `text`.
pub fn label_showing(root: &gtk4::Widget, text: &str) -> Option<gtk4::Label> {
    find_by(root, |label: &gtk4::Label| label.text() == text)
}
