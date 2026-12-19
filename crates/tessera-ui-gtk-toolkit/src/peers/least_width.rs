// SPDX-License-Identifier: GPL-3.0-or-later
//! The width a card of the board asks for: its least one, as
//! `repeat(auto-fit, minmax(170px, 1fr))` (`.board`), whose cards share the line equally.
//!
//! Native-Check: GtkFlowBox - docs.gtk.org/gtk4/class.FlowBox.html - PARTIAL: it counts the
//! cards of a line from their NATURAL width, so a card whose dropdown names a long layout asks
//! for more than the core's column count leaves it and the board drops a column (3 -> 2 at
//! 1120). The box stays the native widget (focus, keys, accessibility); only the item of a card
//! reports its least width as its natural one, and the box then stretches the cards over the line.
//! Repo-Check: rg 'LeastWidth' crates/tessera-ui-gtk-toolkit/src -> this file only

use gtk4::glib;
use gtk4::prelude::*;
use gtk4::subclass::prelude::*;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct LeastWidth;

    #[glib::object_subclass]
    impl ObjectSubclass for LeastWidth {
        const NAME: &'static str = "TesseraLeastWidth";
        type Type = super::LeastWidth;
        type ParentType = gtk4::LayoutManager;
    }

    impl ObjectImpl for LeastWidth {}

    impl LayoutManagerImpl for LeastWidth {
        fn request_mode(&self, widget: &gtk4::Widget) -> gtk4::SizeRequestMode {
            widget
                .first_child()
                .map_or(gtk4::SizeRequestMode::ConstantSize, |child| {
                    child.request_mode()
                })
        }

        fn measure(
            &self,
            widget: &gtk4::Widget,
            orientation: gtk4::Orientation,
            for_size: i32,
        ) -> (i32, i32, i32, i32) {
            let Some(child) = widget.first_child() else {
                return (0, 0, -1, -1);
            };
            let (least, natural, minimum_baseline, natural_baseline) =
                child.measure(orientation, for_size);
            if orientation == gtk4::Orientation::Horizontal {
                (least, least, -1, -1)
            } else {
                (least, natural, minimum_baseline, natural_baseline)
            }
        }

        fn allocate(&self, widget: &gtk4::Widget, width: i32, height: i32, baseline: i32) {
            if let Some(child) = widget.first_child() {
                child.allocate(width, height, baseline, None);
            }
        }
    }
}

glib::wrapper! {
    pub struct LeastWidth(ObjectSubclass<imp::LeastWidth>) @extends gtk4::LayoutManager;
}

impl LeastWidth {
    /// Makes `item` ask for the least width of its child.
    pub fn apply(item: &gtk4::FlowBoxChild) {
        item.set_layout_manager(Some(glib::Object::new::<Self>()));
    }
}
