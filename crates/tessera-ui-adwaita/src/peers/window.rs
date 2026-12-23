// SPDX-License-Identifier: GPL-3.0-or-later
//! Realizing the window-level nodes: windows, questions, cards, groups, lists, diagrams, previews, banners and toasts.

use super::*;

impl AdwFactory {
    /// A question is an `AdwAlertDialog` when the core's declaration is realizable over its
    /// owner window; otherwise the plain GTK dialog window stands and honours the declaration.
    pub(super) fn realize_question(&mut self, node: &ResolvedNode) -> GtkDialog {
        let dialog = self.gtk.question(node);
        if let Some(declared) = node.dialog.as_ref()
            && crate::preferences::widgets::dialogs::require_realizable(
                child(node).anchor,
                declared,
            )
            .is_ok()
            && let Some(window) = self
                .gtk
                .native(&node.id)
                .and_then(|window| window.downcast::<gtk4::Window>().ok())
            && let Some(page) = window.child()
        {
            // Read before the page leaves the window: unrooting the button clears the default.
            let default = window.default_widget();
            // The window holds no reference on its default widget: left set after the page
            // moves to the alert, it would dangle once the alert drops the page, and disposing
            // the window would then touch freed memory.
            window.set_default_widget(gtk4::Widget::NONE);
            window.set_child(gtk4::Widget::NONE);
            let alert = AdwDialogHandle::alert(
                &self.adw,
                &window.title().unwrap_or_default(),
                QUESTION_NAME,
                &page,
            );
            // Enter presses in the alert the button the window was given.
            if let Some(default) = default {
                alert.set_default_widget_of(&default);
            }
            // Escape presses the button the core names; the alert closes when the core answers.
            if let Some(button) = declared.escape.clone() {
                let sink = Rc::clone(&self.sink);
                alert.on_escape(Rc::new(move || {
                    sink(UiEvent::Control {
                        node: button.clone(),
                        input: Edit::Press,
                    });
                }));
            }
            // The heading follows the title the tree gives the question later.
            window.connect_title_notify({
                let alert = Rc::downgrade(&alert);
                move |window| {
                    if let Some(alert) = alert.upgrade() {
                        alert.set_title_of(&window.title().unwrap_or_default());
                    }
                }
            });
            self.alerts.insert(node.id.clone(), alert);
        }
        dialog
    }

    /// The window holds an `AdwToastOverlay` over everything it shows, where its toasts are.
    pub(super) fn realize_window(&mut self, node: &ResolvedNode) -> GtkWindow {
        let window = self.gtk.window(node);
        if let Some(frame) = self
            .gtk
            .native(&node.id)
            .and_then(|root| root.downcast::<gtk4::Window>().ok())
        {
            tessera_ui_gtk_toolkit::preferences::use_system_accent(&frame);
            if let Ok(manager) = self.adw.style_manager() {
                tessera_ui_gtk_toolkit::preferences::set_provider_dark(
                    &frame,
                    manager.property::<bool>("dark"),
                );
                let weak = frame.downgrade();
                manager.connect_notify_local(Some("dark"), move |manager, _| {
                    if let Some(frame) = weak.upgrade() {
                        tessera_ui_gtk_toolkit::preferences::set_provider_dark(
                            &frame,
                            manager.property::<bool>("dark"),
                        );
                    }
                });
            }
            if let Some(content) = frame.child() {
                let overlay = Self::widget("AdwToastOverlay");
                frame.set_child(None::<&gtk4::Widget>);
                overlay.set_property("child", &content);
                frame.set_child(Some(&overlay));
            }
        }
        window
    }

    pub(super) fn realize_card(&mut self, node: &ResolvedNode) -> GtkCard {
        // a card is the drawn node of `tessera-ui`, never a boxed list or
        // an `AdwPreferencesGroup`.
        let card = self.gtk.card(node);
        if node.text.is_none()
            && node.accessible_name.is_none()
            && matches!(node.state, NodeState::None)
            && let Some(widget) = self.gtk.native(&node.id)
        {
            widget.set_focusable(false);
            widget.set_accessible_role(gtk4::AccessibleRole::Group);
        }
        card
    }

    /// A group the core frames holds its children as the rows of its list; a bare one only
    /// arranges them. The tree declares which, and the factory never works it out again.
    pub(super) fn realize_group(&mut self, node: &ResolvedNode) -> AdwControl {
        let in_card = node
            .parent
            .as_ref()
            .and_then(|parent| self.gtk.placement_of(parent))
            .is_some_and(|(kind, _)| kind == NodeKind::Card);
        if node.frame == GroupFrame::Framed && container(node).axis == Axis::Vertical && !in_card {
            self.rows_of.insert(node.id.clone());
        } else {
            self.rows_of.remove(&node.id);
        }
        // Levels stay GTK toggles so the selected fill follows the shared style.
        if node.look == Look::Segmented {
            self.segments.insert(node.id.clone());
        } else {
            self.segments.remove(&node.id);
        }
        self.segment_leaders.remove(&node.id);
        let control = self.gtk.group(node);
        let hint = container(node);
        if hint.wrap
            && hint.axis == Axis::Horizontal
            && let Some(flow) = self
                .gtk
                .native(&node.id)
                .and_then(|widget| widget.downcast::<gtk4::FlowBox>().ok())
        {
            flow.set_halign(gtk4::Align::Start);
            flow.set_homogeneous(false);
        }
        // A bare group draws no text: it only names itself. The heading of an area card is
        // such a group, and its name belongs on the line its pill trails.
        // shortcut: the label reads the name once; upgrade when an area can be renamed while
        // its card is on screen.
        if node.heading.is_some()
            && hint.axis == Axis::Horizontal
            && let Some(text) = node.text.as_deref().filter(|text| !text.is_empty())
            && node.parent.as_ref().is_some_and(|parent| {
                matches!(self.gtk.placement_of(parent), Some((NodeKind::Card, _)))
            })
            && let Some(line) = self
                .gtk
                .native(&node.id)
                .and_then(|widget| widget.downcast::<gtk4::Box>().ok())
            // The GTK realizer may already draw the name of a group of a card.
            && line.first_child().is_none()
        {
            let name = gtk4::Label::builder()
                .label(text)
                .xalign(0.0)
                .wrap(true)
                .hexpand(true)
                .accessible_role(gtk4::AccessibleRole::Presentation)
                .build();
            tessera_ui_gtk_toolkit::preferences::widgets::common::bold(&name);
            name.add_css_class("tessera-area-card-name");
            line.prepend(&name);
            // The tree places the children of the group by their index, which puts the pill
            // before the name; once they are in, the name goes back to the head of the line.
            let line_of_map = line.downgrade();
            let name_of_map = name.clone();
            line.connect_map(move |_| {
                if let Some(line) = line_of_map.upgrade() {
                    line.reorder_child_after(&name_of_map, None::<&gtk4::Widget>);
                }
            });
        }
        control.into()
    }

    /// A list holds its children as rows.
    pub(super) fn realize_list(&mut self, node: &ResolvedNode) -> GtkList {
        self.rows_of.insert(node.id.clone());
        let list = self.gtk.list(node);
        self.boxed_list(node);
        list
    }

    /// A table holds its rows like a list (`.matrix` is a `.list`).
    pub(super) fn realize_table(&mut self, node: &ResolvedNode) -> AdwControl {
        let table = self.gtk.table(node).into();
        self.boxed_list(node);
        table
    }

    /// The rows the core draws boxed are a libadwaita boxed list.
    fn boxed_list(&self, node: &ResolvedNode) {
        if node.look == Look::Boxed
            && let Some(widget) = self.gtk.native(&node.id)
        {
            widget.add_css_class("boxed-list");
        }
    }

    pub(super) fn realize_diagram(&mut self, node: &ResolvedNode) -> GtkDiagram {
        let diagram = self.gtk.diagram(node);
        if child(node).before_title
            && let Some(parent) = node.parent.as_ref()
            && let Some(link) = self.links.get(parent).and_then(Weak::upgrade)
            && let Some(widget) = self.gtk.native(&node.id)
        {
            link.prefixes.borrow_mut().push(widget.downgrade());
            let weak = self.links[parent].clone();
            widget.connect_visible_notify(move |_| {
                if let Some(link) = weak.upgrade()
                    && let Some(row) = link.row.borrow().as_ref().and_then(glib::WeakRef::upgrade)
                {
                    fit_prefixes(&row);
                }
            });
            link.show();
        }
        diagram
    }

    pub(super) fn realize_preview(&mut self, node: &ResolvedNode) -> GtkDiagram {
        self.gtk.preview(node)
    }

    /// The failure band is the tree's own strip: the glyph of its level, the column of its
    /// lines (the title over the detail) and the button at the end of the row, as the core lays
    /// the node out. The preferences host shows and hides the widget as the state declares the
    /// band.
    pub(super) fn realize_banner(&mut self, node: &ResolvedNode) -> AdwControl {
        self.gtk.banner(node).into()
    }

    pub(super) fn realize_toast(&mut self, node: &ResolvedNode) -> AdwToastPeer {
        // AdwToastOverlay announces every toast. When the band already speaks,
        // show the GTK toast over the window without a second announcement.
        if node.live.is_none() {
            return AdwToastPeer(Box::new(self.gtk.toast(node)));
        }
        let anchor = glib::WeakRef::new();
        if let Some(parent) = node
            .parent
            .as_ref()
            .and_then(|parent| self.gtk.native(parent))
        {
            anchor.set(Some(&parent));
        }
        // The toast is the `AdwToast` of the overlay; the peer holds the node's place with a
        // box that is never shown.
        let place = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        place.set_visible(false);
        let notice = Rc::new(RefCell::new(Notice {
            anchor,
            title: node.text.clone().unwrap_or_default(),
            failure: node.level == Level::Failure,
            watch: None,
            action: None,
            live: true,
            pending: false,
            queued: false,
            hooked: false,
            toast: None,
        }));
        self.notices.insert(node.id.clone(), Rc::clone(&notice));
        queue(&notice, &self.adw);
        AdwToastPeer(Box::new(OverlayToast {
            gtk: self.gtk.adopted_control(node, &place, false),
            notice,
            adw: self.adw.clone(),
        }))
    }
}
