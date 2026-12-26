// SPDX-License-Identifier: GPL-3.0-or-later
//! GtkScreenReaderAnnouncer: screen-reader announcements over AT-SPI that survive a session without an AT bus.

use super::*;

/// Type name of the context GTK falls back to when no backend is available.
pub(super) const TEST_AT_CONTEXT: &str = "GtkTestATContext";

thread_local! {
    /// What was spoken, and from where, since the main loop last went idle.
    static SPOKEN_THIS_TURN: std::cell::RefCell<Vec<(gtk4::Accessible, String)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// GTK 4 [`ScreenReaderAnnouncer`] targeting a [`gtk4::Accessible`] widget,
/// skipping announcements when GTK falls back to `GtkTestATContext`.
pub struct GtkScreenReaderAnnouncer {
    pub(super) accessible: gtk4::Accessible,
}

impl GtkScreenReaderAnnouncer {
    /// Creates an announcer targeting `accessible`.
    #[must_use]
    pub fn new(accessible: &impl IsA<gtk4::Accessible>) -> Self {
        Self {
            accessible: accessible.upcast_ref::<gtk4::Accessible>().clone(),
        }
    }
}

impl ScreenReaderAnnouncer for GtkScreenReaderAnnouncer {
    fn announce(&self, text: &str, politeness: Live) {
        if self.accessible.at_context().type_().name() == TEST_AT_CONTEXT {
            return;
        }
        // A live note that changed and the page's answer can carry the same words in one
        // turn of the main loop; a screen reader hears them once. The next turn speaks again.
        let said = (self.accessible.clone(), text.to_owned());
        if SPOKEN_THIS_TURN.with_borrow(|spoken| spoken.contains(&said)) {
            return;
        }
        if SPOKEN_THIS_TURN.with_borrow_mut(|spoken| {
            spoken.push(said);
            spoken.len() == 1
        }) {
            glib::idle_add_local_once(|| SPOKEN_THIS_TURN.with_borrow_mut(Vec::clear));
        }
        let priority = match politeness {
            Live::Polite => gtk4::AccessibleAnnouncementPriority::Medium,
            Live::Assertive => gtk4::AccessibleAnnouncementPriority::High,
        };
        self.accessible.announce(text, priority);
    }
}

/// A new press of the reader: what it says is spoken even when the last one said the same
/// words and the main loop has not gone idle since.
pub fn hear_anew() {
    SPOKEN_THIS_TURN.with_borrow_mut(Vec::clear);
}

/// Tells a screen reader `text` politely, from the window holding `widget`, unless its context
/// cannot speak. A shown window has a realized context; a widget in it has one only after a
/// reader read the tree, and GTK drops what it says before that.
pub fn announce(widget: &impl IsA<gtk4::Widget>, text: &str) {
    crate::peers::announce(widget.as_ref(), text, Live::Polite);
}

/// Run once on the first map, or immediately for an update in place.
pub(crate) fn when_mapped(
    widget: &impl IsA<gtk4::Widget>,
    action: impl FnOnce(&gtk4::Widget) + 'static,
) {
    let widget: &gtk4::Widget = widget.as_ref();
    if widget.is_mapped() {
        action(widget);
        return;
    }
    type Pending = (glib::SignalHandlerId, Box<dyn FnOnce(&gtk4::Widget)>);
    let pending = std::rc::Rc::new(std::cell::RefCell::<Option<Pending>>::new(None));
    let slot = pending.clone();
    let id = widget.connect_map(move |widget| {
        let Some((id, action)) = slot.borrow_mut().take() else {
            return;
        };
        widget.disconnect(id);
        action(widget);
    });
    pending.replace(Some((id, Box::new(action))));
}
