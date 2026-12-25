// SPDX-License-Identifier: GPL-3.0-or-later
//! The page measured again when the desktop changes its text or theme.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use gtk4::glib;
use gtk4::prelude::*;

use super::PageView;

/// Re-measure the page when GTK changes text or theme, even at the same width.
pub(super) fn follow_text_style(view: &Rc<PageView>) {
    let Some(settings) = gtk4::Settings::default() else {
        return;
    };
    let remeasure = {
        let view = Rc::downgrade(view);
        move || {
            let view = Weak::clone(&view);
            glib::idle_add_local_once(move || {
                let Some(view) = view.upgrade() else {
                    return;
                };
                let Some(tree) = view.tree.borrow().clone() else {
                    return;
                };
                if let Ok(body) = view.body.try_borrow() {
                    body.remeasure(&tree);
                }
            });
        }
    };
    let handlers = [
        settings.connect_gtk_xft_dpi_notify({
            let remeasure = remeasure.clone();
            move |_| remeasure()
        }),
        settings.connect_gtk_font_name_notify({
            let remeasure = remeasure.clone();
            move |_| remeasure()
        }),
        settings.connect_gtk_theme_name_notify({
            let remeasure = remeasure.clone();
            move |_| remeasure()
        }),
        settings.connect_gtk_application_prefer_dark_theme_notify(move |_| remeasure()),
    ];
    let settings = settings.downgrade();
    let handlers = RefCell::new(Some(handlers));
    view.widget().connect_destroy(move |_| {
        if let (Some(settings), Some(handlers)) = (settings.upgrade(), handlers.borrow_mut().take())
        {
            for handler in handlers {
                settings.disconnect(handler);
            }
        }
    });
}
