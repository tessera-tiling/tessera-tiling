// SPDX-License-Identifier: GPL-3.0-or-later
//! The toast of the preferences window, floated over the sections. The core controller keeps the
//! state of the notices and says when a toast comes and goes ([`WindowCommand::ShowToast`] and
//! [`WindowCommand::HideToast`]) and how long it lives; the peers of the look realize the node
//! (the pill of the GTK look). This file holds the layer the toast floats in and where it
//! floats. The failure band is part of the page shown
//! ([`WindowController::finished_page`](tessera_ui::preferences::WindowController::finished_page)).
//!
//! [`WindowCommand::ShowToast`]: tessera_ui::preferences::window_controller::WindowCommand::ShowToast
//! [`WindowCommand::HideToast`]: tessera_ui::preferences::window_controller::WindowCommand::HideToast

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;
use tessera_ui::preferences::{WindowSession, window_controller::WindowInput};
type Post = Rc<dyn Fn(WindowInput)>;
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::event::EventSink;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::realize::Placement;

use super::chrome::{GtkLook, TreeRealizer};
use tessera_ui_tables::gtk::TOAST_CLASS;

/// The toast of the window, floated over its sections.
pub(super) struct Toasts {
    post: Post,
    session: WindowSession,
    /// The drawn values the toast is drawn with: the window's.
    drawn: DrawnValues,
    toast: RefCell<Box<dyn TreeRealizer>>,
    /// The node the toast hangs from: the layer that holds it.
    layer: NodeId,
    /// The sections the toast floats over: their window hears what the toast says.
    sections: gtk4::Stack,
    /// The scrolled page the toast floats over.
    page: gtk4::ScrolledWindow,
    /// The frame's notice layer or the overlay around the scrolled page.
    overlay: gtk4::Overlay,
    /// Whether the window is narrow: the toast then takes a strip of the page.
    narrow: Cell<bool>,
    /// The toast on screen, so a toast already told is not told again.
    shown: RefCell<Option<NodeId>>,
}

impl Toasts {
    /// The node the notices of a window hang from; the window's notices are made with it.
    pub(super) fn layer() -> NodeId {
        NodeId::root(Surface::Preferences).child("notices")
    }

    /// A split frame clips its page at the sidebar. Use the frame's dedicated overlay
    /// above the split when supplied. Plain GTK lets the pill extend beyond the page.
    fn notice_overlay(page: &gtk4::ScrolledWindow) -> Option<gtk4::Overlay> {
        if let Some(overlay) = std::iter::successors(page.parent(), WidgetExt::parent)
            .filter_map(|widget| widget.downcast::<gtk4::Overlay>().ok())
            .find(|overlay| overlay.buildable_id().as_deref() == Some("window-notices"))
        {
            return Some(overlay);
        }
        let parent = page.parent()?.downcast::<gtk4::Box>().ok()?;
        let before = page.prev_sibling();
        parent.remove(page);
        let overlay = gtk4::Overlay::new();
        overlay.set_child(Some(page));
        overlay.set_vexpand(true);
        overlay.set_hexpand(true);
        parent.insert_child_after(&overlay, before.as_ref());
        Some(overlay)
    }

    /// Float the notices above the visible bottom edge, independent of scrolling.
    pub(super) fn install(
        app: &gtk4::Application,
        look: &dyn GtkLook,
        sections: &gtk4::Stack,
        session: &WindowSession,
        post: &Post,
    ) -> Option<Rc<Self>> {
        let page = sections
            .ancestor(gtk4::ScrolledWindow::static_type())?
            .downcast::<gtk4::ScrolledWindow>()
            .ok()?;
        let overlay = Self::notice_overlay(&page)?;
        let layer = Self::layer();
        let send = post.clone();
        let toast_sink: EventSink = Rc::new(move |event| {
            if let tessera_ui::toolkit::event::UiEvent::Control { node, input } = event {
                send(WindowInput::Edit(node, input));
            }
        });
        let toasts = Rc::new(Self {
            post: post.clone(),
            session: session.clone(),
            drawn: (session.snapshot_provider)().drawn,
            toast: RefCell::new(look.realizer(app, session.spoken(), toast_sink)),
            layer,
            sections: sections.clone(),
            page,
            overlay: overlay.clone(),
            narrow: Cell::new(false),
            shown: RefCell::default(),
        });
        toasts.realize(None);
        let holder = toasts.toast.borrow().native(&toasts.layer)?;
        // The layer lies over the whole page: the sections under it keep the pointer. The toast is
        // put beside the layer in the overlay, so its button takes the pointer all the same.
        // Its place (bottom centre, edge gap) is set by the tree's Anchor::BottomCenter,
        // realised by the GTK peer; no native alignment or size is declared here.
        holder.set_can_target(false);

        overlay.add_overlay(&holder);
        overlay.set_measure_overlay(&holder, false);
        // The toast keeps the share of the window the core allows and wraps its text past it,
        // centred across and `edge_gap` above the bottom edge (that gap is its bottom margin).
        let share = toasts.drawn.toast.max_width_percent;
        let sizing = Rc::downgrade(&toasts);
        overlay.connect_get_child_position(move |overlay, child| {
            if !child.has_css_class(TOAST_CLASS) || overlay.width() <= 0 {
                return None;
            }
            let narrow = sizing.upgrade().is_some_and(|toasts| toasts.narrow.get());
            let room = toast_room(overlay.width(), share, narrow);
            let (width, tall) = extent(child, room);
            if width <= 0 {
                return None;
            }
            // The width is only known once the overlay is allocated: the sections follow it.
            if let Some(toasts) = sizing.upgrade() {
                glib::idle_add_local_once(move || toasts.reserve());
            }
            // Centred on the window, not on the page beside the sidebar (`.toast { left: 50% }`
            // of the window).
            let window = overlay
                .root()
                .map(|root| root.upcast::<gtk4::Widget>())
                .and_then(|window| {
                    let origin = overlay.compute_point(&window, &gtk4::graphene::Point::zero())?;
                    Some((window.width() - width) / 2 - origin.x() as i32)
                });
            Some(gtk4::gdk::Rectangle::new(
                window.unwrap_or((overlay.width() - width) / 2),
                overlay.height() - tall,
                width,
                tall,
            ))
        });
        Some(toasts)
    }

    /// The controller floats `toast`, or takes the toast away: the peers are brought to what it
    /// declares and a new toast is heard.
    pub(super) fn show(&self, toast: Option<&TreeNode>) {
        self.realize(toast);
        if let Some(t) = toast
            && let Some(action) = t.children.first()
            && let Some(button) = self.toast.borrow().native(&action.id)
            && self.shown.borrow().as_ref() != Some(&t.id)
        {
            let id = t.id.clone();
            let post = self.post.clone();
            watch_action(
                &button,
                Rc::new(move |held| {
                    post(WindowInput::ToastHeld {
                        toast: id.clone(),
                        held,
                    })
                }),
            );
        }
        self.reserve();
        let Some(toast) = toast else {
            self.shown.borrow_mut().take();
            return;
        };
        if self.shown.borrow().as_ref() == Some(&toast.id) {
            return;
        }
        self.shown.replace(Some(toast.id.clone()));
        // A peer that draws no widget of its own (the `AdwToast`) announces itself.
        if toast.live.is_some()
            && let Some(widget) = self.toast.borrow().native(&toast.id)
            && widget.is_visible()
            && let Some(text) = &toast.text
        {
            crate::platform::announce(&widget, &text.resolve(&self.session.spoken()));
        }
    }

    pub(super) fn has_focus(&self) -> bool {
        let Some(view) = self
            .shown
            .borrow()
            .as_ref()
            .and_then(|id| self.toast.borrow().native(id))
        else {
            return false;
        };
        view.root()
            .and_then(|root| gtk4::prelude::RootExt::focus(&root))
            .is_some_and(|focus| focus.is_ancestor(&view))
    }

    /// Whether a toast is floating.
    pub(super) fn is_shown(&self) -> bool {
        self.shown.borrow().is_some()
    }

    /// Says `text` from the window the toast floats in, for a screen reader.
    pub(super) fn announce(&self, text: &str, live: tessera_ui::toolkit::component::Live) {
        use tessera_ui::toolkit::factory::ScreenReaderAnnouncer;
        if let Some(root) = self.sections.root() {
            crate::platform::GtkScreenReaderAnnouncer::new(&root).announce(text, live);
        }
    }

    /// The window turned narrow or wide: a narrow window shortens the sections by the strip the
    /// toast takes, so it never covers the controls of a row; the wide window floats it over
    /// them.
    pub(super) fn set_narrow(&self, narrow: bool) {
        self.narrow.set(narrow);
        self.reserve();
    }

    /// Leaves under the sections the strip the toast on screen takes, in a narrow window; the
    /// wide window floats the toast over them.
    fn reserve(&self) {
        let mut strip = 0;
        if self.narrow.get() {
            let mut next = self.overlay.first_child();
            while let Some(child) = next {
                next = child.next_sibling();
                if child.has_css_class(TOAST_CLASS) && child.is_visible() {
                    let room = toast_room(
                        self.overlay.width(),
                        self.drawn.toast.max_width_percent,
                        true,
                    );
                    strip = extent(&child, room).1;
                }
            }
        }
        self.page.set_margin_bottom(strip);
    }

    /// Brings the peers to `toast`, under the layer.
    fn realize(&self, toast: Option<&TreeNode>) {
        let layer =
            TreeNode::new(self.layer.clone(), NodeKind::Group).with_children(toast.cloned());
        let tree = Tree::of(layer);
        self.toast
            .borrow_mut()
            .realize(
                &tree,
                &self.drawn,
                &self.session.spoken(),
                Placement::Containers,
            )
            .expect("a tree realizes with container placement");
    }
}

/// The room a toast takes in an overlay `overlay_width` wide: the window across minus its two
/// margins when narrow (`.toast` is a flow strip there), the `share` it may grow to otherwise.
fn toast_room(overlay_width: i32, share: u32, narrow: bool) -> i32 {
    if narrow {
        overlay_width - 28
    } else {
        overlay_width * i32::try_from(share).unwrap_or(100) / 100
    }
}

/// The width of `toast` (its natural width, wrapping its text past `room`) and its height with
/// the gap under it.
fn extent(toast: &gtk4::Widget, room: i32) -> (i32, i32) {
    let width = toast.measure(gtk4::Orientation::Horizontal, -1).1.min(room);
    (width, toast.measure(gtk4::Orientation::Vertical, width).1)
}

pub(super) fn watch_action(button: &gtk4::Widget, report: Rc<dyn Fn(bool)>) {
    // Rendering the same page again must not stack observers on its action.
    let controllers = button.observe_controllers();
    for index in 0..controllers.n_items() {
        if let Some(controller) = controllers
            .item(index)
            .and_downcast::<gtk4::EventController>()
            && controller.name().as_deref() == Some("tessera-toast-hold")
        {
            return;
        }
    }
    let pointer = gtk4::EventControllerMotion::new();
    pointer.set_name(Some("tessera-toast-hold"));
    let focus = gtk4::EventControllerFocus::new();
    focus.set_name(Some("tessera-toast-hold"));
    let state = Rc::new(Cell::new((false, false)));
    let update = move |hover: Option<bool>, focused: Option<bool>| {
        let (a, b) = state.get();
        let next = (hover.unwrap_or(a), focused.unwrap_or(b));
        if (a || b) != (next.0 || next.1) {
            report(next.0 || next.1);
        }
        state.set(next);
    };
    let entered = update.clone();
    pointer.connect_enter(move |_, _, _| entered(Some(true), None));
    let left = update.clone();
    pointer.connect_leave(move |_| left(Some(false), None));
    let gained = update.clone();
    focus.connect_enter(move |_| gained(None, Some(true)));
    focus.connect_leave(move |_| update(None, Some(false)));
    button.add_controller(pointer);
    button.add_controller(focus);
}
