// SPDX-License-Identifier: GPL-3.0-or-later
//! The GTK helpers a look and the peers build native controls with.
//!
//! The rows, groups and pages of a window are not built here: the core declares them as trees
//! and the peers of `GtkFactory` realize them. What stays is the shared vocabulary of the
//! native controls ([`common`]), the focus hand-off and the announcement a look outside this
//! crate reuses ([`hand_focus_on`], [`announce_on_window`]).

use gtk4::prelude::*;

/// The widget name of a sheet's layer, which a look's own dialog carries too.
pub use super::sheet::{SHEET_LAYER_NAME, hide_sheet_chrome, pin_footer_in};

pub mod common;

/// Moves the keyboard focus off `region` before it hides, when the focus sits
/// inside it: a hidden widget cannot keep the focus, and GTK would drop it to
/// no widget, so the next Tab starts from the top of the window (WCAG 2.4.3).
/// The focus goes to the control before the region, the page the reader was
/// editing; a region with no control before it hands the focus to the first
/// control after it. The search never wraps around the window: wrapping lands
/// on its last control and scrolls the page there.
pub fn hand_focus_on(region: &gtk4::Widget) {
    let Some(window) = region
        .root()
        .and_then(|root| root.downcast::<gtk4::Window>().ok())
    else {
        return;
    };
    let inside = gtk4::prelude::GtkWindowExt::focus(&window)
        .is_some_and(|focus| focus == *region || focus.is_ancestor(region));
    if inside && !focus_beside(region, gtk4::DirectionType::TabBackward) {
        focus_beside(region, gtk4::DirectionType::TabForward);
    }
}

/// Focuses the nearest control outside `region` in `direction`, walking its
/// siblings and then its ancestors' siblings; false when there is none.
fn focus_beside(region: &gtk4::Widget, direction: gtk4::DirectionType) -> bool {
    let step = |widget: &gtk4::Widget| match direction {
        gtk4::DirectionType::TabBackward => widget.prev_sibling(),
        _ => widget.next_sibling(),
    };
    let mut level = Some(region.clone());
    while let Some(widget) = level {
        let mut sibling = step(&widget);
        while let Some(candidate) = sibling {
            if candidate.child_focus(direction) {
                return true;
            }
            sibling = step(&candidate);
        }
        level = widget.parent();
    }
    false
}

/// Tells a screen reader `text` politely, from the window holding `widget`.
///
/// The window is announced from, not the widget: a banner that hides itself
/// has no mapped context left to speak from, and GTK drops an announcement
/// from an unrealized one.
pub fn announce_on_window(widget: &gtk4::Widget, text: &str) {
    if let Some(root) = widget.root() {
        crate::platform::announce(&root, text);
    }
}

/// A drop-down over `labels` whose chosen text wraps: the peer factory builds its choices here.
/// `min_chars` is the width the chosen text keeps (`-1`: its longest word, for a drop-down that
/// sits in a card narrower than the legible floor of a row value).
pub(crate) fn choice_dropdown(labels: &[&str], min_chars: i32) -> gtk4::DropDown {
    let dropdown = gtk4::DropDown::from_strings(labels);
    common::hold_input_method_while_realized(&dropdown);
    wrap_chosen_text(&dropdown, min_chars);
    dropdown
}

/// `title` as the accessible name of `control`, the one name a screen reader announces.
///
/// The title label only sits beside the control, so without this a screen reader lands on the
/// control with no name to announce. GTK can also link a dropdown to an internal label; that
/// relation is dropped so the title is the one name a screen reader announces (the Label
/// property and a LabelledBy relation would both be read).
pub(crate) fn name_control(control: &impl IsA<gtk4::Accessible>, title: &str) {
    control.update_property(&[gtk4::accessible::Property::Label(title)]);
    control.reset_relation(gtk4::AccessibleRelation::LabelledBy);
    if let Some(inner) = colour_button(control) {
        inner.update_property(&[gtk4::accessible::Property::Label(title)]);
    }
}

/// The real button inside a `GtkColorDialogButton`: the widget is only a group around it, the
/// button is what a reader focuses, and it has no caption of its own, so it takes the name too.
pub(crate) fn colour_button(control: &impl IsA<gtk4::Accessible>) -> Option<gtk4::Widget> {
    control
        .dynamic_cast_ref::<gtk4::ColorDialogButton>()
        .and_then(gtk4::prelude::WidgetExt::first_child)
}

/// Lets the text a drop-down shows wrap to its longest word.
///
/// The default factory keeps the chosen text on one line at its natural width, and a long
/// localized one (ru "Переместить на другой дисплей", an open window's title) holds the page,
/// and with it the window, wider than the narrow breakpoint (WCAG 1.4.10). The open list keeps
/// the default factory and its check mark.
fn wrap_chosen_text(dropdown: &gtk4::DropDown, min_chars: i32) {
    dropdown.set_list_factory(dropdown.factory().as_ref());
    let factory = gtk4::SignalListItemFactory::new();
    factory.connect_setup(move |_, item| {
        let label = gtk4::Label::builder()
            .wrap(true)
            .wrap_mode(gtk4::pango::WrapMode::WordChar)
            .width_chars(min_chars)
            // The chosen text starts the box, as the stock factory of GtkDropDown draws it.
            .xalign(0.0)
            .halign(gtk4::Align::Start)
            .build();
        if let Some(item) = item.downcast_ref::<gtk4::ListItem>() {
            item.set_child(Some(&label));
        }
    });
    factory.connect_bind(|_, item| {
        let Some(item) = item.downcast_ref::<gtk4::ListItem>() else {
            return;
        };
        if let (Some(label), Some(text)) = (
            item.child().and_downcast::<gtk4::Label>(),
            item.item().and_downcast::<gtk4::StringObject>(),
        ) {
            label.set_text(&text.string());
        }
    });
    dropdown.set_factory(Some(&factory));
}
