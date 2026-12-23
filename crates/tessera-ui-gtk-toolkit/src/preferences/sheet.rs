// SPDX-License-Identifier: GPL-3.0-or-later
//! A modal sheet of the Preferences window: a form the look's dialog host shows over the
//! window and holds it until it closes. The sheet owns the form (`body`) and nothing of how it
//! is shown; every look answers with a dialog of its own ([`DialogHost`]).
//!
//! The plain look's dialog is a modal toplevel window of the window ([`PlainDialogs`]).

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;
use tessera_ui::preferences::pages::dialogs::{DialogHeight, behavior};
use tessera_ui::toolkit::component::{NodeKind, TreeNode};
use tessera_ui::toolkit::layout::{LayoutSpec, Size, dialog_size_within};

use super::chrome::DialogHost;
use tessera_ui_tables::gtk::GnomeHig;

mod dialogs;
mod plain_dialog;
pub use dialogs::*;
use plain_dialog::*;

/// A modal dialog drawn by the look. It stays alive across `present` and `close`, so a form
/// built once is opened again.
pub trait NativeDialog<W> {
    /// Names the dialog.
    fn set_title(&self, title: &str);
    /// The widget Enter activates while the dialog is open.
    fn set_default_widget(&self, widget: &W);
    /// Lets `message`, a text the dialog holds, describe the dialog to a screen reader. A dialog
    /// whose texts a screen reader finds by itself needs nothing.
    fn describe_by(&self, _message: &W) {}
    /// Shows a core close button when the host embeds the dialog instead of owning its chrome.
    fn show_transferred_close_button(&self, _button: &W) {}
    /// Shows the dialog over the window that holds `anchor`.
    fn present(&self, anchor: &W);
    /// Closes the dialog; a no-op when it is closed.
    fn close(&self);
    /// Whether the dialog is on screen.
    fn is_open(&self) -> bool;
    /// Runs `closed` every time the dialog closes, whoever closed it.
    fn connect_closed(&self, closed: Rc<dyn Fn()>);
    /// Holds `footer` at the foot of the dialog, outside what scrolls: a form taller than its
    /// window keeps its buttons in view. The dialog takes the widget from the form it sits in.
    fn pin_footer(&self, footer: &W);
}

/// Widget name of the native dialog of a look while it is open: what [`open_layer`] finds it by.
pub const SHEET_LAYER_NAME: &str = "preferences.sheet-layer";
/// Widget name of the stable content overlay used by Xfce's owner-hosted sheets.
pub(super) const OWNER_SURFACE_NAME: &str = "preferences.owner-surface";

/// The sheet dialog open over `window`, if any: the dialog of a look that is a widget of the
/// window, or the modal window of the plain look, which is a toplevel over it.
pub(crate) fn open_layer(window: &gtk4::Window) -> Option<gtk4::Widget> {
    named_layer(window.upcast_ref(), SHEET_LAYER_NAME).or_else(|| {
        gtk4::Window::list_toplevels()
            .into_iter()
            .filter_map(|toplevel| toplevel.downcast::<gtk4::Window>().ok())
            .find(|dialog| {
                dialog.widget_name() == SHEET_LAYER_NAME
                    && dialog.is_visible()
                    && dialog.transient_for().as_ref() == Some(window)
            })
            .map(|dialog| dialog.upcast())
    })
}

fn named_layer(root: &gtk4::Widget, name: &str) -> Option<gtk4::Widget> {
    let mut child = root.first_child();
    while let Some(widget) = child {
        if widget.widget_name() == name && widget.is_mapped() {
            return Some(widget);
        }
        if let Some(found) = named_layer(&widget, name) {
            return Some(found);
        }
        child = widget.next_sibling();
    }
    None
}

/// A sheet in its own window (or a look's dialog) shows its title and close button in the
/// window chrome; the card the tree realizes holds both again (its title first, then the body
/// whose first child is the `close` button), so they are hidden. A body that is no such card
/// is left as it is.
pub fn hide_sheet_chrome(card: &gtk4::Widget) {
    let Some(title) = hide_sheet_title(card) else {
        return;
    };
    if let Some(close) = title.next_sibling().and_then(|body| body.first_child()) {
        close.set_visible(false);
    }
}

fn hide_sheet_title(card: &gtk4::Widget) -> Option<gtk4::Label> {
    let title = card.first_child().and_downcast::<gtk4::Label>()?;
    title.set_visible(false);
    Some(title)
}

/// Puts `footer` alone in `foot`, the line a dialog holds under what scrolls, taking it out of
/// the form it sat in.
pub fn pin_footer_in(foot: &gtk4::Box, footer: &gtk4::Widget) {
    if footer.parent().as_ref() == Some(foot.upcast_ref()) {
        return;
    }
    while let Some(old) = foot.first_child() {
        foot.remove(&old);
    }
    if let Some(form) = footer.parent().and_downcast::<gtk4::Box>() {
        form.remove(footer);
    }
    foot.append(footer);
}

/// The work area of `monitor`: what the window manager leaves of it (panels excluded) on X11,
/// else its whole geometry.
pub(crate) fn work_area(monitor: &gtk4::gdk::Monitor) -> gtk4::gdk::Rectangle {
    match monitor.downcast_ref::<gdk4_x11::X11Monitor>() {
        Some(x11) => x11.workarea(),
        None => monitor.geometry(),
    }
}

/// The visible area of `window`: the work area of the monitor that holds it, `None` when none
/// does (not shown yet, or the display names no monitor for its surface).
fn visible_area(window: &gtk4::Window) -> Option<Size> {
    let surface = window.surface()?;
    let monitor = WidgetExt::display(window).monitor_at_surface(&surface)?;
    let area = work_area(&monitor);
    Some(Size {
        width: area
            .width()
            .unsigned_abs()
            .min(window.width().unsigned_abs()),
        height: area
            .height()
            .unsigned_abs()
            .min(window.height().unsigned_abs()),
    })
}

/// The form of a modal dialog the look of the window shows.
pub(in crate::preferences) struct Sheet {
    body: gtk4::Box,
    dialog: Rc<dyn NativeDialog<gtk4::Widget>>,
}

impl Sheet {
    /// A sheet titled `title` whose form is named `name`, in the dialog `dialogs` makes for the
    /// `node`, which declares its size.
    #[cfg(test)]
    pub(in crate::preferences) fn new(
        dialogs: &dyn DialogHost,
        node: &TreeNode,
        title: &str,
        name: &str,
    ) -> Rc<Self> {
        let body = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        let dialog = dialogs.dialog(node, title, name, body.upcast_ref::<gtk4::Widget>());
        Rc::new(Self { body, dialog })
    }
    /// A sheet embedded in the owner window.
    pub(in crate::preferences) fn new_owner(
        dialogs: &dyn DialogHost,
        node: &TreeNode,
        title: &str,
        name: &str,
    ) -> Rc<Self> {
        let body = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        let dialog = dialogs.owner_dialog(node, title, name, body.upcast_ref::<gtk4::Widget>());
        Rc::new(Self { body, dialog })
    }

    pub(in crate::preferences) fn set_child(&self, child: &impl IsA<gtk4::Widget>) {
        while let Some(old) = self.body.first_child() {
            self.body.remove(&old);
        }
        self.body.append(child);
    }

    pub(in crate::preferences) fn set_title(&self, title: &str) {
        self.dialog.set_title(title);
    }

    /// The widget Enter activates while the sheet is open; `None` leaves the dialog's own.
    pub(in crate::preferences) fn set_default_widget(&self, widget: Option<&gtk4::Widget>) {
        if let Some(widget) = widget {
            self.dialog.set_default_widget(widget);
        }
    }

    pub(in crate::preferences) fn show_transferred_close_button(&self, button: &gtk4::Widget) {
        self.dialog.show_transferred_close_button(button);
    }
    pub(in crate::preferences) fn is_open(&self) -> bool {
        self.dialog.is_open()
    }

    /// Runs `closed` every time the sheet closes, whoever closed it.
    pub(in crate::preferences) fn connect_closed(&self, closed: impl Fn() + 'static) {
        self.dialog.connect_closed(Rc::new(closed));
    }

    /// Holds the footer of the form at the foot of the sheet, outside what scrolls.
    pub(in crate::preferences) fn pin_footer(&self, footer: &gtk4::Widget) {
        self.dialog.pin_footer(footer);
    }

    /// Shows the sheet over `parent`.
    pub(in crate::preferences) fn present(&self, parent: &gtk4::Window) {
        self.dialog.present(parent.upcast_ref());
    }

    /// Closes the sheet. A no-op when closed.
    pub(in crate::preferences) fn close(&self) {
        self.dialog.close();
    }
}

#[cfg(test)]
mod tests;
