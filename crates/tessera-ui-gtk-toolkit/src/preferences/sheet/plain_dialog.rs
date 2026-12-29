// SPDX-License-Identifier: GPL-3.0-or-later
//! PlainDialog: a sheet shown in a layer of its owner window, its footer, close button, default widget and focus.

use super::*;
use tessera_ui::toolkit::design_values::DesignValues;

/// A window that is built once and shown again; hiding it is closing it.
pub(super) struct PlainDialog {
    pub(super) window: Option<gtk4::Window>,
    pub(super) scrolled: gtk4::ScrolledWindow,
    pub(super) column: gtk4::Box,
    pub(super) owner_layer: Option<gtk4::Overlay>,
    pub(super) owner_title: Option<gtk4::Label>,
    pub(super) owner_surface: RefCell<Option<gtk4::Overlay>>,
    /// Set while an owner-hosted sheet is taken down: a handler run by the teardown cannot open
    /// it again inside the close.
    pub(super) closing: std::cell::Cell<bool>,
    pub(super) owner_content_sensitivity: RefCell<Option<(glib::WeakRef<gtk4::Widget>, bool)>>,
    /// The default widget of the owner before the sheet replaced it (`Some(None)`: it had none).
    pub(super) owner_default: RefCell<Option<Option<glib::WeakRef<gtk4::Widget>>>>,
    pub(super) this: std::rc::Weak<Self>,
    /// The line under the scrolled form that holds the pinned footer.
    pub(super) foot: gtk4::Box,
    /// What the node declares of its size ([`Self::fit`]).
    pub(super) layout: LayoutSpec,
    pub(super) height: DialogHeight,
    /// Hides the dialog with the window it is shown over; set while it is open.
    pub(super) release: RefCell<Option<Box<dyn FnOnce()>>>,
    /// Control on the parent window that held focus before the dialog opened.
    pub(super) return_focus: RefCell<Option<glib::WeakRef<gtk4::Widget>>>,
    pub(super) closed: RefCell<Vec<Rc<dyn Fn()>>>,
}

impl PlainDialog {
    #[cfg(test)]
    pub(super) fn new(
        node: &TreeNode,
        title: &str,
        name: &str,
        body: &gtk4::Widget,
    ) -> Option<Rc<Self>> {
        Self::new_mode(node, title, name, body, false)
    }

    pub(super) fn new_mode(
        node: &TreeNode,
        title: &str,
        name: &str,
        body: &gtk4::Widget,
        owner_hosted: bool,
    ) -> Option<Rc<Self>> {
        let declared = behavior(node)?;
        body.set_widget_name(name);
        // The editor attaches its own titled card after the owner dialog is created.
        let owns_card = owner_hosted && node.kind == NodeKind::Sheet;
        if node.kind == NodeKind::Sheet {
            if !owner_hosted {
                hide_sheet_chrome(body);
            }
            body.set_size_request(-1, -1);
        }
        let scrolled = gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Automatic)
            .propagate_natural_height(matches!(declared.height, DialogHeight::Content))
            .child(body)
            .vexpand(true)
            .build();
        let foot = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        let column = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        let owner_title = (owner_hosted && !owns_card).then(|| gtk4::Label::new(Some(title)));
        if let Some(title) = &owner_title {
            title.set_xalign(0.0);
            title.add_css_class("title-2");
            title.set_margin_bottom(
                i32::try_from(DesignValues::spacing(DesignValues::OWNER_DIALOG_TITLE_GAP))
                    .unwrap_or(i32::MAX),
            );
            column.append(title);
        }
        column.append(&scrolled);
        column.append(&foot);
        let (window, owner_layer) = if owner_hosted {
            let dimmer = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
            dimmer.set_can_target(true);
            dimmer.add_css_class("tessera-owner-dialog-backdrop");
            let layer = gtk4::Overlay::new();
            layer.set_widget_name(SHEET_LAYER_NAME);
            layer.set_child(Some(&dimmer));
            layer.add_overlay(&column);
            // The theme's window surface and ink: without it the page shows through the form.
            if !owns_card {
                column.add_css_class("background");
            }
            column.set_halign(gtk4::Align::Center);
            column.set_valign(gtk4::Align::Center);
            let inset = i32::from(DesignValues::OWNER_DIALOG_EDGE_INSET);
            column.set_margin_top(inset);
            column.set_margin_bottom(inset);
            column.set_margin_start(inset);
            column.set_margin_end(inset);
            layer.set_hexpand(true);
            layer.set_vexpand(true);
            (None, Some(layer))
        } else {
            let window = gtk4::Window::builder()
                .title(title)
                .modal(declared.modal)
                .resizable(declared.resizable)
                .hide_on_close(true)
                .destroy_with_parent(true)
                .child(&column)
                .build();
            window.add_css_class("tessera-preferences");
            super::super::style::dim_owner_while_modal(&window);
            (Some(window), None)
        };
        let dialog = Rc::new_cyclic(|this| Self {
            window,
            scrolled,
            column,
            owner_layer,
            owner_title,
            owner_surface: RefCell::new(None),
            closing: std::cell::Cell::new(false),
            owner_content_sensitivity: RefCell::new(None),
            owner_default: RefCell::new(None),
            this: this.clone(),
            layout: node.layout,
            height: declared.height,
            release: RefCell::new(None),
            return_focus: RefCell::new(None),
            closed: RefCell::new(Vec::new()),
            foot,
        });
        if declared.escape.is_some() {
            let escape = gtk4::EventControllerKey::new();
            escape.set_propagation_phase(gtk4::PropagationPhase::Capture);
            escape.connect_key_pressed({
                let dialog = Rc::downgrade(&dialog);
                move |_, key, _, _| match dialog.upgrade() {
                    Some(dialog) if key == gtk4::gdk::Key::Escape => {
                        dialog.notify_closed();
                        glib::Propagation::Stop
                    }
                    _ => glib::Propagation::Proceed,
                }
            });
            if let Some(layer) = &dialog.owner_layer {
                layer.add_controller(escape);
            } else if let Some(window) = &dialog.window {
                window.add_controller(escape);
            }
        }
        if let Some(window) = &dialog.window {
            window.connect_hide({
                let dialog = Rc::downgrade(&dialog);
                move |window| {
                    let Some(dialog) = dialog.upgrade() else {
                        return;
                    };
                    window.set_widget_name("");
                    if let Some(release) = dialog.release.take() {
                        release();
                    }
                    let opener = dialog.return_focus.take();
                    if let Some(opener) = opener
                        .and_then(|w| w.upgrade())
                        .filter(|w| w.is_visible() && w.is_sensitive() && w.is_mapped())
                    {
                        opener.grab_focus();
                    }
                    dialog.notify_closed();
                }
            });
        }
        dialog.fit(None);
        Some(dialog)
    }

    /// Sizes the form to its declared layout while keeping the footer pinned.
    pub(super) fn fit(&self, area: Option<Size>) {
        self.scrolled.set_max_content_height(-1);
        let size = dialog_size_within(&self.layout, &GnomeHig, area);
        let extent = |value: u32| i32::try_from(value).unwrap_or(i32::MAX);
        let width = if size.width == 0 {
            -1
        } else {
            extent(size.width)
        };
        let least = match self.height {
            DialogHeight::Content => -1,
            DialogHeight::Least(_) => extent(size.height),
        };
        let max_height = area.map_or(-1, |area| {
            let total_height = self.window.as_ref().map_or_else(
                || self.column.measure(gtk4::Orientation::Vertical, width).1,
                |window| window.measure(gtk4::Orientation::Vertical, width).1,
            );
            let scrolled_height = self.scrolled.measure(gtk4::Orientation::Vertical, width).1;
            let non_scrolled_height = total_height.saturating_sub(scrolled_height).max(0);
            let content_height = self.scrolled.child().map_or(0, |child| {
                child.measure(gtk4::Orientation::Vertical, width).1
            });
            let scrolled_chrome = scrolled_height.saturating_sub(content_height);
            extent(area.height)
                .saturating_sub(non_scrolled_height)
                .saturating_sub(scrolled_chrome)
                .max(1)
        });
        self.scrolled.set_max_content_height(max_height);
        if let Some(window) = &self.window {
            window.set_default_size(width, -1);
        }
        self.column.set_size_request(width, least);
    }

    pub(super) fn restore_owner_content_sensitivity(&self) {
        let held = self.owner_content_sensitivity.take();
        if let Some((content, sensitive)) = held
            && let Some(content) = content.upgrade()
        {
            content.set_sensitive(sensitive);
        }
    }

    pub(super) fn notify_closed(&self) {
        let closed: Vec<_> = self.closed.borrow().clone();
        for closed in closed {
            closed();
        }
    }
}

impl Drop for PlainDialog {
    fn drop(&mut self) {
        if let Some(window) = &self.window {
            window.destroy();
        }
    }
}

impl NativeDialog<gtk4::Widget> for PlainDialog {
    fn set_title(&self, title: &str) {
        if let Some(owner_title) = &self.owner_title {
            owner_title.set_text(title);
        } else if let Some(window) = &self.window {
            window.set_title(Some(title));
        }
    }

    fn show_transferred_close_button(&self, button: &gtk4::Widget) {
        if self.owner_layer.is_some() {
            button.set_visible(true);
        }
    }

    fn set_default_widget(&self, widget: &gtk4::Widget) {
        let owner = self
            .owner_surface
            .borrow()
            .as_ref()
            .and_then(|surface| surface.root())
            .and_downcast::<gtk4::Window>();
        if let Some(window) = &self.window {
            window.set_default_widget(Some(widget));
        } else if let Some(parent) = owner {
            self.owner_default
                .borrow_mut()
                .get_or_insert_with(|| parent.default_widget().map(|w| w.downgrade()));
            parent.set_default_widget(Some(widget));
        }
    }

    fn present(&self, anchor: &gtk4::Widget) {
        if self.is_open() || self.closing.get() {
            return;
        }
        let Some(parent) = anchor.root().and_downcast::<gtk4::Window>() else {
            return;
        };
        *self.return_focus.borrow_mut() =
            gtk4::prelude::RootExt::focus(&parent).map(|w| w.downgrade());
        self.fit(visible_area(&parent));
        if let Some(layer) = &self.owner_layer {
            let Some(surface) = parent
                .child()
                .and_downcast::<gtk4::Overlay>()
                .filter(|surface| surface.widget_name() == OWNER_SURFACE_NAME)
            else {
                return;
            };
            *self.owner_surface.borrow_mut() = Some(surface.clone());
            if let Some(content) = surface.child() {
                *self.owner_content_sensitivity.borrow_mut() =
                    Some((content.downgrade(), content.is_sensitive()));
                content.set_sensitive(false);
            }
            surface.add_overlay(layer);
            let this = self.this.clone();
            let hide = parent.connect_hide(move |_| {
                if let Some(dialog) = this.upgrade() {
                    dialog.close();
                }
            });
            let parent = parent.downgrade();
            *self.release.borrow_mut() = Some(Box::new(move || {
                if let Some(parent) = parent.upgrade() {
                    parent.disconnect(hide);
                }
            }));
            if !self.column.child_focus(gtk4::DirectionType::TabForward) {
                layer.set_focusable(true);
                layer.grab_focus();
            }
            return;
        }
        let Some(window) = &self.window else {
            return;
        };
        window.set_widget_name(SHEET_LAYER_NAME);
        window.set_transient_for(Some(&parent));
        // `unmap`, not `hide`: destroying the parent unmaps it without emitting `hide`.
        let hide = parent.connect_unmap({
            let window = window.downgrade();
            move |_| {
                if let Some(window) = window.upgrade() {
                    window.set_visible(false);
                }
            }
        });
        let parent = parent.downgrade();
        *self.release.borrow_mut() = Some(Box::new(move || {
            if let Some(parent) = parent.upgrade() {
                parent.disconnect(hide);
            }
        }));
        window.present();
    }

    fn close(&self) {
        // Each cell is taken in its own statement: a borrow held in an `if let` scrutinee lives
        // through the block, and removing the layer emits signals (a text field's `changed` on
        // unrealize) whose handlers read these cells again.
        let surface = self.owner_surface.take();
        if let (Some(surface), Some(layer)) = (surface, self.owner_layer.as_ref()) {
            let parent = surface.root().and_downcast::<gtk4::Window>();
            self.closing.set(true);
            surface.remove_overlay(layer);
            self.restore_owner_content_sensitivity();
            let previous = self.owner_default.take();
            if let (Some(parent), Some(previous)) = (parent, previous) {
                parent.set_default_widget(previous.and_then(|w| w.upgrade()).as_ref());
            }
            if let Some(release) = self.release.take() {
                release();
            }
            let opener = self.return_focus.take();
            if let Some(opener) = opener
                .and_then(|w| w.upgrade())
                .filter(|w| w.is_visible() && w.is_sensitive() && w.is_mapped())
            {
                opener.grab_focus();
            }
            self.closing.set(false);
            self.notify_closed();
        } else if let Some(window) = &self.window {
            window.set_visible(false);
        }
    }

    fn is_open(&self) -> bool {
        self.owner_surface.borrow().is_some()
            || self
                .window
                .as_ref()
                .is_some_and(|window| window.is_visible())
    }

    fn connect_closed(&self, closed: Rc<dyn Fn()>) {
        self.closed.borrow_mut().push(closed);
    }

    fn pin_footer(&self, footer: &gtk4::Widget) {
        pin_footer_in(&self.foot, footer);
    }
}
