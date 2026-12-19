// SPDX-License-Identifier: GPL-3.0-or-later
//! The libadwaita widget types the shared GTK walkers ask a look about.

use gtk4::prelude::*;

use crate::gtk::{self, LookProbe};

pub struct AdwProbe;

pub static ADW_PROBE: AdwProbe = AdwProbe;

/// Whether `widget` is an instance of the libadwaita type called `name`.
fn is_adw(widget: &gtk4::Widget, name: &str) -> bool {
    gtk4::glib::Type::from_name(name).is_some_and(|ty| widget.type_().is_a(ty))
}

impl LookProbe for AdwProbe {
    fn is_titled_row(&self, widget: &gtk4::Widget) -> bool {
        [
            "AdwEntryRow",
            "AdwPasswordEntryRow",
            "AdwSpinRow",
            "AdwComboRow",
            "AdwSwitchRow",
        ]
        .iter()
        .any(|name| is_adw(widget, name))
    }

    fn press_banner_button(&self, root: &gtk4::Widget) -> bool {
        let banner = gtk::find_widget(root, &|widget| {
            (widget.has_css_class("tessera-banner")
                || widget.has_css_class("tessera-drawn-failure"))
                && widget.is_mapped()
        });
        banner
            .as_ref()
            .and_then(|banner| {
                gtk::find_widget(banner, &|widget| {
                    widget.is::<gtk4::Button>() && widget.is_mapped()
                })
            })
            .and_downcast::<gtk4::Button>()
            .inspect(|button| button.emit_clicked())
            .is_some()
    }

    fn is_dialog_root(&self, widget: &gtk4::Widget) -> bool {
        widget.type_().name() == "AdwDialog"
    }

    fn is_group_frame(&self, widget: &gtk4::Widget) -> bool {
        widget.type_().name() == "AdwPreferencesGroup"
    }
}
