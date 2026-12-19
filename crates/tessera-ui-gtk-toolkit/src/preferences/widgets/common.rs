// SPDX-License-Identifier: GPL-3.0-or-later
//! What the peers and the looks share: the small labels, the focus and accessibility helpers
//! of the native controls.

use std::cell::Cell;
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::toolkit::component::HeadingLevel;

/// The direct children of `widget`, in sibling order.
pub(crate) fn children(widget: &gtk4::Widget) -> impl Iterator<Item = gtk4::Widget> {
    std::iter::successors(widget.first_child(), |c| c.next_sibling())
}

/// GTK 4.24 hands a text its input method when the text is made, and ibus-gtk4 holds the text
/// back (ibus#2968): a text that is never shown, or no longer shown, would never go. Every text
/// under `widget`, `widget` included, takes the input method of the display only while it is
/// realized; otherwise GTK's input method that takes no input and holds no widget.
pub fn hold_input_method_while_realized(widget: &impl IsA<gtk4::Widget>) {
    const NONE: &str = "gtk-im-context-none";
    if let Some(text) = widget.dynamic_cast_ref::<gtk4::Text>() {
        text.set_im_module(Some(NONE));
        text.connect_realize(|text| text.set_im_module(None));
        // Not inside the unrealize itself: a new input method there, while a destroyed window
        // unrealizes its children, leaves GTK a freed child to unrealize.
        // The reset queued on the last unrealize; the text cancels it, once, when destroyed.
        let pending: Rc<Cell<Option<gtk4::glib::SourceId>>> = Rc::default();
        let queued = Rc::clone(&pending);
        text.connect_unrealize(move |text| {
            let text = text.downgrade();
            let ran = Rc::clone(&queued);
            let source = gtk4::glib::idle_add_local_once(move || {
                ran.take();
                // A text out of its tree (its window destroyed) is not written: the write
                // signals an editable owner that may no longer exist.
                if let Some(text) = text.upgrade().filter(|text| {
                    !text.is_realized() && text.parent().is_some() && text.root().is_some()
                }) {
                    text.set_im_module(Some(NONE));
                }
            });
            if let Some(older) = queued.replace(Some(source)) {
                older.remove();
            }
        });
        text.connect_destroy(move |_| {
            if let Some(source) = pending.take() {
                source.remove();
            }
        });
    }
    for child in children(widget.upcast_ref()) {
        hold_input_method_while_realized(&child);
    }
}

/// The first widget of the tree under `root`, `root` included, that `pred`
/// takes; depth first, parents before children.
pub(crate) fn find_where(
    root: &gtk4::Widget,
    pred: &dyn Fn(&gtk4::Widget) -> bool,
) -> Option<gtk4::Widget> {
    if pred(root) {
        return Some(root.clone());
    }
    children(root).find_map(|c| find_where(&c, pred))
}

/// Draws `label` in `weight` without making it a heading: it exposes no heading role.
pub fn weight(label: &gtk4::Label, weight: gtk4::pango::Weight) {
    let attributes = gtk4::pango::AttrList::new();
    attributes.insert(gtk4::pango::AttrInt::new_weight(weight));
    label.set_attributes(Some(&attributes));
}

/// Bold `label` that is not a heading: a name inside a card is not a section of the page.
pub fn bold(label: &gtk4::Label) {
    weight(label, gtk4::pango::Weight::Bold);
}

pub fn heading(text: &str, level: HeadingLevel) -> gtk4::Label {
    heading_with_level(
        text,
        match level {
            HeadingLevel::One => 1,
            HeadingLevel::Two => 2,
            HeadingLevel::Three => 3,
        },
    )
}

/// A visual heading that exposes `AccessibleRole::Heading` and `Property::Level`
/// to assistive tech (WCAG 1.3.1, 2.4.6).
pub fn heading_with_level(text: &str, level: i32) -> gtk4::Label {
    let label = gtk4::Label::builder()
        .label(text)
        .xalign(0.0)
        .wrap(true)
        .wrap_mode(gtk4::pango::WrapMode::WordChar)
        .accessible_role(gtk4::AccessibleRole::Heading)
        .build();
    label.add_css_class("heading");
    label.update_property(&[gtk4::accessible::Property::Level(level)]);

    label
}

/// Makes a label whose text changes on screen repaint its whole line when it does.
///
/// The cairo renderer of GTK repaints only the bounds of the text node, which
/// Pango measures from the ink of the glyphs. The hinted glyphs of Korean,
/// Chinese and Japanese ink one row above and one below those bounds, and that
/// row of the previous text stayed on screen when the text changed: a faint
/// fringe after the breadcrumb and over the title. A background no eye can
/// see (alpha 1/65535) makes Pango emit a node over the whole line, so the
/// bounds, and with them the repainted region, cover that row.
pub fn repaint_whole_line(label: &gtk4::Label) {
    let attributes = label.attributes().unwrap_or_default();
    attributes.insert(gtk4::pango::AttrColor::new_background(
        u16::MAX,
        u16::MAX,
        u16::MAX,
    ));
    attributes.insert(gtk4::pango::AttrInt::new_background_alpha(1));
    label.set_attributes(Some(&attributes));
}

thread_local! {
    /// Widgets that lost the focus to nowhere because they disabled themselves
    /// while focused and the neighbour could not take it; only these may take
    /// it back, so re-enabling never steals a focus the reader moved elsewhere.
    static FOCUS_OWED: std::cell::RefCell<Vec<gtk4::glib::WeakRef<gtk4::Widget>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Disables or enables `widget` without dropping the keyboard focus to nothing.
///
/// GTK clears the focus when the focused widget becomes insensitive
/// (`gtk_root_set_focus(root, NULL)`), so a reader navigating by keyboard or
/// using a screen reader loses their place (WCAG 2.4.3, 2.4.7). The helper
/// hands the focus to `neighbour` before disabling `widget`. When the
/// neighbour cannot take it either (insensitive, unmapped), the focus is
/// owed to `widget`: it comes back on re-enabling if the focus is still
/// nowhere. A focus held elsewhere is never taken.
pub fn set_sensitive_keep_focus(
    widget: &impl IsA<gtk4::Widget>,
    sensitive: bool,
    neighbour: &impl IsA<gtk4::Widget>,
) {
    let widget = widget.upcast_ref::<gtk4::Widget>();
    let root = widget.root();
    let had_focus = widget.is_focus();
    let focus_nowhere = || root.as_ref().is_some_and(|root| root.focus().is_none());

    widget.set_sensitive(sensitive);

    if !sensitive {
        if had_focus && !neighbour.grab_focus() && focus_nowhere() {
            FOCUS_OWED.with(|owed| owed.borrow_mut().push(widget.downgrade()));
        }
        return;
    }
    let was_owed = FOCUS_OWED.with(|owed| {
        let mut owed = owed.borrow_mut();
        let before = owed.len();
        owed.retain(|w| w.upgrade().is_some_and(|w| w != *widget));
        owed.len() != before
    });
    if was_owed && focus_nowhere() {
        widget.grab_focus();
    }
}

/// Ties a control to the message that explains its rejection, so a screen
/// reader reads the reason and not only "invalid" (WCAG 3.3.1, 1.3.1).
pub fn set_error_message(
    control: &impl IsA<gtk4::Accessible>,
    message: &impl IsA<gtk4::Accessible>,
) {
    control.update_relation(&[gtk4::accessible::Relation::ErrorMessage(&[
        message.upcast_ref()
    ])]);
}

/// Unties a control from the message that explained its rejection.
pub fn clear_error_message(control: &impl IsA<gtk4::Accessible>) {
    control.reset_relation(gtk4::AccessibleRelation::ErrorMessage);
}

/// The `Invalid` state a screen reader reads where the reader only sees
/// the red mark: CSS classes and labels are visual, states are not.
pub fn mark_invalid(control: &impl IsA<gtk4::Accessible>, invalid: bool) {
    control.update_state(&[gtk4::accessible::State::Invalid(if invalid {
        gtk4::AccessibleInvalidState::True
    } else {
        gtk4::AccessibleInvalidState::False
    })]);
}

/// The style class of the body of a fold, which the peer of the fold sets and
/// [`open_closed_folds`] finds.
pub const FOLD_BODY_CLASS: &str = "tessera-fold-body";

/// Opens every closed fold the widget sits in, so what the reader must see there (a search
/// result, a rejection) is not hidden. The header is pressed as the reader would: the core
/// flips the fold and the page is made again.
pub fn open_closed_folds(widget: &impl IsA<gtk4::Widget>) {
    let mut ancestor = widget.parent();
    while let Some(parent) = ancestor {
        if parent.has_css_class(FOLD_BODY_CLASS)
            && !parent.is_visible()
            && let Some(toggle) = parent.prev_sibling().and_downcast::<gtk4::ToggleButton>()
        {
            toggle.emit_clicked();
        }
        ancestor = parent.parent();
    }
}

/// Ties a control to the text that describes it, so a screen reader reads the
/// description with the control (WCAG 1.3.1).
pub fn set_description(
    control: &impl IsA<gtk4::Accessible>,
    description: &impl IsA<gtk4::Accessible>,
) {
    control.update_relation(&[gtk4::accessible::Relation::DescribedBy(&[
        description.upcast_ref()
    ])]);
}

/// A short note that stays visible under a control.
///
/// The note carries the reason, not a colour alone, so the state is readable
/// without relying on how the control looks.
pub fn note(text: &str) -> gtk4::Label {
    let label = gtk4::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.add_css_class("caption");

    label
}

/// Asks the application the window belongs to to run the command action
/// `name`, the way a shortcut or the tray does. A window outside an
/// application has nothing to ask.
pub(in crate::preferences) fn run_command_action(widget: &impl IsA<gtk4::Widget>, name: &str) {
    let application = widget
        .root()
        .and_then(|root| root.downcast::<gtk4::Window>().ok())
        .and_then(|window| window.application());
    if let Some(application) = application {
        application.activate_action(name, None);
    }
}

#[cfg(test)]
mod repaint_tests {
    use super::*;
    use crate::preferences::test_support::{display_available, pump_until};

    /// The bounds the paint of `label` covers, and the ink of its text, in
    /// the coordinates of the label.
    fn painted_and_ink(
        label: &gtk4::Label,
        text: &str,
    ) -> (gtk4::graphene::Rect, gtk4::pango::Rectangle) {
        label.set_text(text);
        let window = gtk4::Window::new();
        window.set_child(Some(label));
        window.present();
        pump_until("the label to be mapped and sized", || {
            label.is_mapped() && label.width() > 0 && label.height() > 0
        });
        let paintable = gtk4::WidgetPaintable::new(Some(label));
        let snapshot = gtk4::Snapshot::new();
        paintable.snapshot(
            &snapshot,
            f64::from(label.width()),
            f64::from(label.height()),
        );
        let painted = snapshot.to_node().expect("the label draws text").bounds();
        let ink = label.layout().pixel_extents().0;
        window.destroy();

        (painted, ink)
    }

    /// A header label whose text changes keeps its fringe row repainted.
    ///
    /// The cairo renderer repaints the bounds of the old and new text and no
    /// more; the hinted glyphs of ja, zh-CN and ko ink one row beyond them, so
    /// the row of the old text stayed on screen. The paint of the label must
    /// reach one row above and one below the ink of the text.
    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn a_label_that_repaints_its_line_covers_the_row_the_cjk_ink_leaves() {
        if !display_available("a_label_that_repaints_its_line_covers_the_row_the_cjk_ink_leaves") {
            return;
        }
        gtk4::test_synced(|| {
            gtk4::init().expect("GTK display is available");
            for text in ["설정 / 마우스", "首选项 / 鼠标", "設定 / マウス"] {
                let label = gtk4::Label::builder().build();
                label.add_css_class("caption");
                label.add_css_class("heading");
                repaint_whole_line(&label);
                let (painted, ink) = painted_and_ink(&label, text);
                // Cairo damages whole pixels: it grows the bounds outward (gsk_rect_to_cairo_grow).
                let (top, bottom) = (painted.y().floor(), (painted.y() + painted.height()).ceil());
                assert!(
                    top <= ink.y() as f32 - 1.0 && bottom >= (ink.y() + ink.height()) as f32 + 1.0,
                    "{text}: the paint spans {top}..{bottom}, the ink {}..{}",
                    ink.y(),
                    ink.y() + ink.height(),
                );
            }
        });
    }
}
