// SPDX-License-Identifier: GPL-3.0-or-later
//! The fold headers the chrome and preferences binaries share.

use gtk4::prelude::*;

use super::{find_widget, texts_under};

/// The header of the fold titled `title` under `root`, open or closed: a fold has no widget name,
/// a reader finds it by its heading.
pub fn fold_toggle(root: &gtk4::Widget, title: &str) -> Option<gtk4::ToggleButton> {
    find_widget(root, &|widget| {
        widget.has_css_class("tessera-fold") && {
            let mut texts = Vec::new();
            texts_under(widget, &mut texts);
            texts.first().is_some_and(|text| text == title)
        }
    })
    .and_downcast()
}
