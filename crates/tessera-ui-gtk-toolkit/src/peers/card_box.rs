// SPDX-License-Identifier: GPL-3.0-or-later
//! The box of a card. A pressable card is the Tab stop itself: Enter and Space act on the card
//! that has the focus, and a `GtkBox` passes the focus on to its children without taking it.
//!
//! Native-Check: GtkBox - docs.gtk.org/gtk4/class.Box.html - PARTIAL: it takes no focus from Tab
//! even when focusable; the box stays the native widget with its layout and accessibility.
//! Repo-Check: rg 'CardBox' crates/tessera-ui-gtk-toolkit/src -> this file and its users only

use gtk4::glib;
use gtk4::prelude::*;
use gtk4::subclass::prelude::*;

/// The one name of the card's box, in the subclass and in the declared tables of the looks.
pub(crate) const TYPE_NAME: &str = "TesseraCardBox";

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct CardBox;

    #[glib::object_subclass]
    impl ObjectSubclass for CardBox {
        const NAME: &'static str = super::TYPE_NAME;
        type Type = super::CardBox;
        type ParentType = gtk4::Box;
    }

    impl ObjectImpl for CardBox {}
    impl BoxImpl for CardBox {}

    impl WidgetImpl for CardBox {
        fn focus(&self, direction: gtk4::DirectionType) -> bool {
            let card = self.obj();
            if !card.is_focusable() {
                return self.parent_focus(direction);
            }
            let backward = matches!(
                direction,
                gtk4::DirectionType::TabBackward
                    | gtk4::DirectionType::Up
                    | gtk4::DirectionType::Left
            );
            // Forwards the card comes before what it holds, backwards after it.
            if card.is_focus() {
                !backward && self.parent_focus(direction)
            } else if card.focus_child().is_some() {
                self.parent_focus(direction) || (backward && self.grab_focus())
            } else {
                (backward && self.parent_focus(direction)) || self.grab_focus()
            }
        }

        fn grab_focus(&self) -> bool {
            let card = self.obj();
            match card.root() {
                Some(root) if card.is_focusable() => {
                    root.set_focus(Some(&*card));
                    true
                }
                _ => self.parent_grab_focus(),
            }
        }
    }
}

glib::wrapper! {
    pub struct CardBox(ObjectSubclass<imp::CardBox>)
        @extends gtk4::Box, gtk4::Widget,
        @implements gtk4::Accessible, gtk4::Buildable, gtk4::ConstraintTarget, gtk4::Orientable;
}
