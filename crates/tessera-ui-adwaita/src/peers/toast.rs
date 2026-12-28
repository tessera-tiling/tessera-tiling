// SPDX-License-Identifier: GPL-3.0-or-later
//! The toast peer: notices queued on the window's AdwToastOverlay.

use super::*;
use tessera_ui::toolkit::peers::toast_is_high_priority;

/// The caption of the button of a toast, and what pressing it reports.
pub(super) type ToastButton = (String, Rc<dyn Fn(Edit)>, Option<gtk4::Widget>);

/// What a toast node asks libadwaita to show: its text and level come from the node, its
/// button from the node under it.
pub(super) struct Notice {
    /// What the toast hangs from; the overlay is the window's, found from here.
    pub(super) anchor: glib::WeakRef<gtk4::Widget>,
    pub(super) title: String,
    pub(super) failure: bool,
    pub(super) watch: Option<ToastWatch>,
    /// The caption of the button, and what pressing it reports.
    pub(super) action: Option<ToastButton>,
    /// The node is in the tree: a toast of a node that left is never shown.
    pub(super) live: bool,
    /// A toast waits to be shown: the node is new or changed.
    pub(super) pending: bool,
    /// An idle call that shows it is scheduled.
    pub(super) queued: bool,
    /// The anchor reports when it gets under a window.
    pub(super) hooked: bool,
    /// The `AdwToast` the last show gave the overlay: the handle the notice dismisses it by.
    pub(super) toast: Option<glib::Object>,
}

pub(super) type Shared = Rc<RefCell<Notice>>;

/// The overlay creates a fresh widget when a queued toast resumes. Match the
/// native handle, since even identical titles can have different levels.
pub(super) struct ToastWatch(gtk4::gio::ListModel, Option<glib::SignalHandlerId>);

impl Drop for ToastWatch {
    fn drop(&mut self) {
        if let Some(handler) = self.1.take() {
            self.0.disconnect(handler);
        }
    }
}

fn style_toast(notice: &Notice, children: &gtk4::gio::ListModel) {
    let Some(toast) = &notice.toast else { return };
    let widgets = (0..children.n_items())
        .filter_map(|index| children.item(index).and_downcast::<gtk4::Widget>());
    for widget in widgets {
        if widget.type_().name() == "AdwToastWidget"
            && widget.has_property("toast")
            && widget.property::<Option<glib::Object>>("toast").as_ref() == Some(toast)
        {
            if notice.failure {
                widget.add_css_class("tessera-failure");
            } else {
                widget.remove_css_class("tessera-failure");
            }
        }
    }
}

fn watch_toasts(overlay: &gtk4::Widget, notice: &Shared) -> ToastWatch {
    let children = overlay.observe_children();
    let weak = Rc::downgrade(notice);
    let handler = children.connect_items_changed(move |model, _, _, added| {
        if added > 0
            && let Some(notice) = weak.upgrade()
        {
            style_toast(&notice.borrow(), model);
        }
    });
    ToastWatch(children, Some(handler))
}

/// Asks for the toast once the main loop is idle: the text and the button of one toast come
/// from two nodes the tree makes one after the other, and the toast shows them together.
pub(super) fn queue(notice: &Shared, adw: &Adw) {
    {
        let mut now = notice.borrow_mut();
        if !now.live {
            return;
        }
        now.pending = true;
        if now.queued {
            return;
        }
        now.queued = true;
    }
    let (notice, adw) = (Rc::clone(notice), adw.clone());
    glib::idle_add_local_once(move || {
        notice.borrow_mut().queued = false;
        present(&notice, &adw);
    });
}

/// The `AdwToastOverlay` that holds `anchor`: the one above it, or the one a window holds.
pub(super) fn overlay_of(anchor: &gtk4::Widget) -> Option<gtk4::Widget> {
    let overlay = glib::Type::from_name("AdwToastOverlay")?;
    match anchor.downcast_ref::<gtk4::Window>() {
        Some(window) => window.child().filter(|child| child.type_() == overlay),
        None => anchor.ancestor(overlay),
    }
}

/// Takes the toast the notice showed off its overlay, whether the overlay shows it or still
/// holds it in its queue: `adw_toast_dismiss` on the notice's own `AdwToast`.
pub(super) fn dismiss(notice: &Shared, adw: &Adw) {
    let toast = notice.borrow().toast.clone();
    if let Some(toast) = toast {
        // The contract check at load names `adw_toast_dismiss`; report any failure rather than
        // hiding it.
        if let Err(error) = adw.dismiss_toast(&toast) {
            glib::g_warning!("tessera-ui-adwaita", "{error}");
        }
    }
}

/// Shows the toast that waits, in the overlay of the window. Until the anchor sits under a
/// window there is none: the toast shows when it does.
pub(super) fn present(notice: &Shared, adw: &Adw) {
    let anchor = {
        let now = notice.borrow();
        if !now.pending {
            return;
        }
        now.anchor.upgrade()
    };
    let Some(anchor) = anchor else { return };
    let Some(overlay) = overlay_of(&anchor) else {
        if !std::mem::replace(&mut notice.borrow_mut().hooked, true) {
            let (notice, adw) = (Rc::clone(notice), adw.clone());
            anchor.connect_root_notify(move |_| present(&notice, &adw));
        }
        return;
    };
    // A toast the notice showed before is replaced, not queued behind.
    dismiss(notice, adw);
    let (title, failure, action) = {
        let mut now = notice.borrow_mut();
        now.pending = false;
        (now.title.clone(), now.failure, now.action.clone())
    };
    let peer = action.as_ref().and_then(|(_, _, peer)| peer.clone());
    let action = action.map(|(label, send, _)| {
        let press: Rc<dyn Fn()> = Rc::new(move || send(Edit::Press));
        (label, press)
    });
    let toast = new_toast(
        &title,
        action
            .as_ref()
            .map(|(label, press)| (label.as_str(), Rc::clone(press))),
        toast_is_high_priority(failure, action.is_some()),
    );
    {
        let mut now = notice.borrow_mut();
        now.toast = Some(toast.clone());
        now.watch = Some(watch_toasts(&overlay, notice));
    }
    leave_escape_to_window(&overlay);
    adw.add_toast(&overlay, &toast);
    if let (Some(peer), Some((label, _))) = (peer, action) {
        // AdwToast creates a different button inside its overlay. The GTK peer
        // holds the controllers, but never receives a pointer or keyboard event.
        if let Some(button) = action_button(&overlay, &label) {
            let controllers = peer.observe_controllers();
            for i in (0..controllers.n_items()).rev() {
                if let Some(c) = controllers.item(i).and_downcast::<gtk4::EventController>()
                    && c.name().as_deref() == Some("tessera-toast-hold")
                {
                    peer.remove_controller(&c);
                    button.add_controller(c);
                }
            }
        }
    }
}

/// libadwaita binds Escape on the overlay to dismissing the toast it shows (`dismiss_cb` in
/// `adw-toast-overlay.c`), which takes the key before the window's Escape: the core's, which
/// cancels a recording, drops a draft or closes the window. The overlay's class shortcuts (that
/// one binding) are turned off; a toast still goes when it times out or the core hides it.
fn leave_escape_to_window(overlay: &gtk4::Widget) {
    let controllers = overlay.observe_controllers();
    for controller in (0..controllers.n_items())
        .filter_map(|index| controllers.item(index))
        .filter_map(|item| item.downcast::<gtk4::EventController>().ok())
    {
        if controller.name().as_deref() == Some("gtk-widget-class-shortcuts") {
            controller.set_propagation_phase(gtk4::PropagationPhase::None);
        }
    }
}

/// One peer per keyed notice. The core gives each new toast a fresh key.
pub struct AdwToastPeer(pub(super) Box<dyn ToastPeer>);

impl Peer for AdwToastPeer {
    fn update(&mut self, node: &ResolvedNode) {
        self.0.update(node);
    }

    fn move_to(&mut self, index: usize) {
        self.0.move_to(index);
    }

    fn remove(&mut self) {
        self.0.remove();
    }

    fn announce(&mut self, text: &str, live: Live) {
        self.0.announce(text, live);
    }
}

impl ToastPeer for AdwToastPeer {
    fn dismiss(&mut self) {
        self.0.dismiss();
    }
}

/// The toast of a toast node: an `AdwToast` in the overlay of the window. The peer in the
/// tree is an empty box that holds no place; the toast is what the reader sees.
pub(super) struct OverlayToast {
    pub(super) gtk: GtkControl,
    pub(super) notice: Shared,
    pub(super) adw: Adw,
}

impl Peer for OverlayToast {
    fn update(&mut self, node: &ResolvedNode) {
        self.gtk.update(node);
        let title = node.text.clone().unwrap_or_default();
        // The toast shows once per notice: a tree that changes for another reason does not
        // bring the notice of the last move back.
        let show = {
            let mut now = self.notice.borrow_mut();
            let changed = now.title != title;
            now.title = title;
            let failure = node.level == Level::Failure;
            if now.failure != failure {
                now.failure = failure;
                if let Some(ToastWatch(children, _)) = &now.watch {
                    style_toast(&now, children);
                }
            }
            changed || now.toast.is_none()
        };
        if show {
            queue(&self.notice, &self.adw);
        }
    }

    fn move_to(&mut self, index: usize) {
        self.gtk.move_to(index);
    }

    /// The tree dropped the toast (the state expired it, or another one replaced it): the
    /// `AdwToast` goes with the node, not when libadwaita's own timer ends.
    fn remove(&mut self) {
        {
            let mut now = self.notice.borrow_mut();
            now.live = false;
            now.watch = None;
            now.pending = false;
        }
        dismiss(&self.notice, &self.adw);
        self.gtk.remove();
    }

    fn announce(&mut self, text: &str, live: Live) {
        self.gtk.announce(text, live);
    }
}

impl ToastPeer for OverlayToast {
    fn dismiss(&mut self) {
        self.notice.borrow_mut().pending = false;
        dismiss(&self.notice, &self.adw);
    }
}

fn action_button(parent: &gtk4::Widget, label: &str) -> Option<gtk4::Button> {
    if let Some(button) = parent.downcast_ref::<gtk4::Button>()
        && button.label().as_deref() == Some(label)
        && std::iter::successors(button.parent(), |p| p.parent())
            .any(|p| p.type_().name() == "AdwToastWidget")
    {
        return Some(button.clone());
    }
    std::iter::successors(parent.last_child(), |child| child.prev_sibling())
        .find_map(|child| action_button(&child, label))
}
