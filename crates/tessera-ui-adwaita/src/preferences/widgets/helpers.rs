// SPDX-License-Identifier: GPL-3.0-or-later
//! The helpers the handles and the factory share: the registered types by name,
//! the page and the group of the look, and its toast.

use std::cell::Cell;
use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;
use tessera_ui::toolkit::component::HeadingLevel;
use tessera_ui::toolkit::layout::{TranslationTable, combo_label_lookup_continues, combo_row_form};
use tessera_ui::toolkit::names::Measure;
use tessera_ui_gtk_toolkit::preferences::widgets::common::heading;

use super::walker::{find, find_where, walk};
use tessera_ui_tables::adwaita::Libadwaita;

/// The registered libadwaita type `name`.
///
/// # Panics
///
/// The type is not registered: the probe registers every type the widgets
/// build, and `adw_init` registers them all.
pub(super) fn adw_type(name: &str) -> glib::Type {
    glib::Type::from_name(name).unwrap_or_else(|| panic!("{name} is not registered"))
}

/// A new widget of the libadwaita type `name`, with its default properties.
pub(crate) fn new_widget(name: &str) -> gtk4::Widget {
    glib::Object::with_type(adw_type(name))
        .downcast()
        .unwrap_or_else(|_| panic!("{name} is not a widget"))
}

/// Whether `widget` is of the libadwaita type `name` or derives from it.
pub(crate) fn is_adw(widget: &gtk4::Widget, name: &str) -> bool {
    widget.type_().is_a(adw_type(name))
}

/// The preferences page, its column widened and its own scroller kept still.
pub(crate) fn preferences_page() -> gtk4::Widget {
    let page = new_widget("AdwPreferencesPage");
    if let Some(clamp) = find_where::<gtk4::Widget>(&page, &|w| is_adw(w, "AdwClamp")) {
        let widest = i32::try_from(Libadwaita.metric(Measure::PageColumnMaxWidth))
            .expect("a width fits an i32");
        clamp.set_property("maximum-size", widest);
        clamp.set_property("tightening-threshold", widest);
    }
    // One scrollbar: the chrome scrolls the section as a whole (its header and the page),
    // so the page's own scroller never scrolls on its own.
    if let Some(scroller) = find::<gtk4::ScrolledWindow>(&page) {
        scroller.set_vscrollbar_policy(gtk4::PolicyType::Never);
    }
    page
}

/// A preferences group with its core-declared heading and native row list.
pub(crate) fn preferences_group(
    heading_level: Option<HeadingLevel>,
) -> (gtk4::Widget, gtk4::Label, gtk4::ListBox) {
    let group = new_widget("AdwPreferencesGroup");
    let heading = heading_level
        .map(|level| heading("", level))
        .unwrap_or_else(|| gtk4::Label::new(None));
    let root = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    root.append(&heading);
    root.append(&group);
    let list = find::<gtk4::ListBox>(&group).expect("a preferences group holds a list");
    (root.upcast(), heading, list)
}

/// The class of the box that holds a combo row's value and arrow: the filled pill around them.
const PILL_CLASS: &str = "tessera-combo-pill";

/// Draws the value and the arrow of a combo row as one filled, rounded pill.
fn pill(row: &gtk4::Widget) {
    thread_local! {
        static LOADED: Cell<bool> = const { Cell::new(false) };
    }
    let Some(list) = find::<gtk4::ListView>(row) else {
        return;
    };
    // The least box that holds the value and the arrow.
    let holder = std::iter::successors(list.parent(), |widget| widget.parent())
        .take_while(|widget| widget != row)
        .find(|widget| find::<gtk4::Image>(widget).is_some());
    let Some(holder) = holder else {
        return;
    };
    holder.add_css_class(PILL_CLASS);
    if !LOADED.with(|loaded| loaded.replace(true))
        && let Some(display) = gtk4::gdk::Display::default()
    {
        let provider = gtk4::CssProvider::new();
        provider.load_from_string(&Libadwaita.fill_lengths(&format!(
            "window.tessera-adw .{PILL_CLASS} {{ background-color: %COMBO_PILL_TINT%; \
             border-radius: %COMBO_PILL_RADIUS%; padding: %NONE% %COMBO_PILL_PAD%; \
             min-height: {height}px; }} \
             window.tessera-adw .{PILL_CLASS} listview > row {{ min-height: {height}px; }}",
            height = Libadwaita.metric(Measure::ControlHeight)
        )));
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
        );
    }
}

/// The caption of a toast button and what it does.
pub(crate) type ToastAction<'a> = (&'a str, Rc<dyn Fn()>);

/// An `AdwToast`; an `urgent` one shows at once, and one with an action carries the button.
pub(crate) fn new_toast(text: &str, action: Option<ToastAction<'_>>, urgent: bool) -> glib::Object {
    let toast = glib::Object::with_type(adw_type("AdwToast"));
    toast.set_property("title", text);
    toast.set_property("use-markup", false);
    // The notice timer and `adw_toast_dismiss` end the toast, not libadwaita.
    toast.set_property("timeout", 0u32);
    if urgent {
        // The way back does not wait behind a "Saved." toast (the overlay queues normal
        // toasts, each up to 5 s): high priority shows it at once.
        let priority = toast.find_property("priority").expect("AdwToast:priority");
        let high = glib::EnumClass::with_type(priority.value_type())
            .expect("AdwToastPriority is an enum")
            .to_value_by_nick("high")
            .expect("AdwToastPriority has high");
        toast.set_property_from_value("priority", &high);
    }
    if let Some((label, action)) = action {
        toast.set_property("button-label", label);
        toast.connect_local("button-clicked", false, move |_| {
            action();
            None
        });
    }
    toast
}

/// A combo row whose value shows whole: the value label grows to its text and wraps between
/// words, and in the compact form `AdwFactory::set_compact` stacks the value under the title.
/// The row's list view makes the label when it first lays out an item, so the lookup follows
/// the frame clock until it finds it. The list view of the value takes the height of a row as
/// its least from the start, and never less after: the baseline of the header is the title's,
/// which lies below the one line the value takes before it wraps, and a box whose minimum is
/// under its baseline makes GTK warn.
pub(crate) fn fit_combo_row(row: &gtk4::Widget, compact: Rc<Cell<bool>>) {
    if let Some(list) = find::<gtk4::ListView>(row) {
        list.set_height_request(row_height());
        // The value sits on the chevron's line, not above it.
        list.set_valign(gtk4::Align::Center);
    }
    let frames = Cell::new(0);
    row.add_tick_callback(move |row, _| {
        frames.set(frames.get() + 1);
        if let Some(value) = find_where::<gtk4::Label>(row, &|label| {
            label.ellipsize() == gtk4::pango::EllipsizeMode::End && label.max_width_chars() == 20
        }) {
            value.set_max_width_chars(-1);
            value.add_css_class(VALUE_CLASS);
            hug_value(&value);
            value.connect_label_notify(hug_value);
            value.set_ellipsize(gtk4::pango::EllipsizeMode::None);
            value.set_wrap(true);
            value.set_wrap_mode(gtk4::pango::WrapMode::WordChar);
            value.set_valign(gtk4::Align::Center);
            let form = combo_row_form(compact.get());
            value.set_xalign(form.value_anchor);
            value.set_hexpand(form.expand_value);
            pill(row);
            return glib::ControlFlow::Break;
        }
        if combo_label_lookup_continues(frames.get()) {
            glib::ControlFlow::Continue
        } else {
            glib::ControlFlow::Break
        }
    });
    row.connect_realize(fit_value_height_on_layout);
    if let Some(popover) = find::<gtk4::Popover>(row) {
        fit_popover(&popover);
    }
}

/// The open list of a combo row, as the prototype's menu: it ends at the right edge of the
/// value it drops from instead of centring on the arrow, so it never runs past the row toward
/// the window edge, and each item shows its whole text instead of cutting it at 20 characters.
/// The list view makes its items when the popover first lays out, so the labels are freed on
/// the frame after each opening.
fn fit_popover(popover: &gtk4::Popover) {
    popover.set_halign(gtk4::Align::End);
    popover.connect_map(|popover| {
        popover.add_tick_callback(|popover, _| {
            walk(popover.upcast_ref(), &mut |widget| {
                if let Some(label) = widget.downcast_ref::<gtk4::Label>() {
                    label.set_ellipsize(gtk4::pango::EllipsizeMode::None);
                    label.set_max_width_chars(-1);
                }
            });
            glib::ControlFlow::Break
        });
    });
}

/// The class of the label that shows a combo row's current value.
pub(crate) const VALUE_CLASS: &str = "tessera-combo-value";

/// The least width of a combo row's value: the wrap floor of
/// [`Measure::COMBO_VALUE_MIN_CHARS`] characters, or its own text when that is narrower, so a
/// short value is as wide as its text and a long one wraps no narrower than the floor.
fn hug_value(value: &gtk4::Label) {
    let metrics = value.pango_context().metrics(None, None);
    let char_width = metrics
        .approximate_char_width()
        .max(metrics.approximate_digit_width())
        / gtk4::pango::SCALE;
    let floor = char_width * Measure::COMBO_VALUE_MIN_CHARS;
    let text = value
        .create_pango_layout(Some(&value.text()))
        .pixel_size()
        .0;
    value.set_size_request(text.min(floor), -1);
}

/// Gives the "current value" list view of a combo row the height of its wrapped value.
/// `GtkListView` reports `ConstantSize`, so its height ignores the width it is given and is
/// that of the value on one line; once the value wraps the row is allocated one line too
/// short. After each layout the view's minimum height is set to the one its item asks for at
/// the width the item has.
fn fit_value_height(row: &gtk4::Widget) {
    let Some(value) = find_where::<gtk4::Label>(row, &|label| label.has_css_class(VALUE_CLASS))
    else {
        return;
    };
    let Some(list) = value.ancestor(gtk4::ListView::static_type()) else {
        return;
    };
    if value.width() <= 0 {
        return;
    }
    let (min_width, _, _, _) = value.measure(gtk4::Orientation::Horizontal, -1);
    let (_, natural, _, _) =
        value.measure(gtk4::Orientation::Vertical, value.width().max(min_width));
    let natural = natural.max(row_height());
    if list.height_request() != natural {
        list.set_height_request(natural);
    }
}

/// The least height of a combo row's inner value view, in pixels.
fn row_height() -> i32 {
    i32::try_from(Libadwaita.metric(Measure::RowHeight)).expect("a height fits an i32")
}

/// Runs [`fit_value_height`] after every layout of the window that holds `row`; the frame
/// clock signal fires only when a frame is laid out, so an idle window costs nothing.
fn fit_value_height_on_layout(row: &gtk4::Widget) {
    let Some(clock) = row.frame_clock() else {
        return;
    };
    let row_ref = row.downgrade();
    let handler = clock.connect_layout(move |_| {
        if let Some(row) = row_ref.upgrade() {
            fit_value_height(&row);
        }
    });
    let handler = Cell::new(Some(handler));
    row.connect_unrealize(move |_| {
        if let Some(handler) = handler.take() {
            clock.disconnect(handler);
        }
    });
}
