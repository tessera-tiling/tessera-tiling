// SPDX-License-Identifier: GPL-3.0-or-later
//! TextSink: where the text of a node goes, and the fold parts, list and tab stops of a row.

use super::*;

/// Where a peer shows the text of its node.
pub(super) enum TextSink {
    Label(gtk4::Label),
    /// The title of a row, beside the control it names.
    Row(gtk4::Label, gtk4::Widget),
    /// A title that is also the accessible name of the container holding it (the row of a list).
    Titled(gtk4::Label, gtk4::Widget),
    Button(gtk4::Button),
    Toggle(gtk4::ToggleButton),
    Check(gtk4::CheckButton),
    Title(gtk4::Window),
    /// The accessible name of a container with no text of its own.
    Name(gtk4::Widget),
    /// The accessible name and the tooltip of a control with no title beside it (the switch of
    /// the window header).
    Tooltip(gtk4::Widget),
    /// The tooltip of a control the title of its row names by a relation (the row of a group):
    /// the accessible name is the title's, so it is never set twice.
    Related(gtk4::Widget),
    Entry(gtk4::Entry),
    Search(gtk4::SearchEntry),
    /// The header of a fold: its title and note, the toggle that opens it, the body it hides
    /// and the arrow that shows the state.
    Fold(FoldParts),
    /// A widget its owner built and names itself ([`GtkFactory::adopt`]): the tree places it.
    Kept,
}

/// The widgets of a fold: the header the reader presses and the body it shows or hides.
#[derive(Clone)]
pub(super) struct FoldParts {
    pub(super) title: gtk4::Label,
    pub(super) summary: gtk4::Label,
    pub(super) toggle: gtk4::ToggleButton,
    pub(super) body: gtk4::Box,
    pub(super) arrow: gtk4::Image,
}

impl FoldParts {
    /// Shows the open state the node holds: the toggle, the arrow and the body.
    pub(super) fn show(&self, node: &ResolvedNode) {
        self.summary
            .set_text(node.summary.as_deref().unwrap_or_default());
        self.summary.set_visible(node.summary.is_some());
        if let Some(summary) = node.summary.as_deref() {
            self.toggle
                .update_property(&[gtk4::accessible::Property::Description(summary)]);
        }
        let open = matches!(node.state, NodeState::Checked(true));
        self.toggle.set_active(open);
        self.toggle
            .update_state(&[gtk4::accessible::State::Expanded(Some(open))]);
        self.arrow.set_icon_name(Some(if open {
            "pan-up-symbolic"
        } else {
            "pan-down-symbolic"
        }));
        self.body.set_visible(open);
    }
}

/// Whether a list of rows sits somewhere inside `widget`.
pub(super) fn holds_list(widget: &gtk4::Widget) -> bool {
    widget.is::<gtk4::ListBox>() || {
        let mut child = widget.first_child();
        let mut found = false;
        while let Some(inner) = child {
            found |= holds_list(&inner);
            child = inner.next_sibling();
        }
        found
    }
}

/// Whether Tab can land on something in `widget`: a focusable widget that is shown and takes
/// input, such as a control or a card the user presses.
fn takes_tab(widget: &gtk4::Widget) -> bool {
    // An owner sheet temporarily disables the whole page. Only sensitivity
    // inside this cell determines its Tab stop when the sheet goes away.
    widget.get_visible()
        && widget.get_sensitive()
        && widget.can_focus()
        // A focusable box is a card: GTK gives a box no focus, so its cell carries Tab.
        && ((widget.is_focusable() && !widget.is::<gtk4::Box>())
            || children(widget).any(|child| takes_tab(&child)))
}

fn children(widget: &gtk4::Widget) -> impl Iterator<Item = gtk4::Widget> {
    std::iter::successors(widget.first_child(), gtk4::Widget::next_sibling)
}

/// Whether `widget` holds a control that is shown, whether or not it takes input now. A list, a
/// wrapping box and their items are no controls, whatever GTK or a look says of their focus.
fn holds_control(widget: &gtk4::Widget) -> bool {
    widget.get_visible()
        && ((widget.is_focusable()
            && !widget.is::<gtk4::Box>()
            && !widget.is::<gtk4::ListBox>()
            && !widget.is::<gtk4::ListBoxRow>()
            && !widget.is::<gtk4::FlowBox>()
            && !widget.is::<gtk4::FlowBoxChild>())
            || children(widget).any(|child| holds_control(&child)))
}

/// The class of a Tab stop that only carries Tab onwards ([`mind_stop`]).
const FALLBACK: &str = "tessera-fallback-stop";

/// The class of a widget whose changes already re-judge the stops around it.
const WATCHED: &str = "tessera-watched-stop";

/// Whether anything shown inside `widget` is a Tab stop of its own: a control or a card the
/// user presses, on or off.
fn holds_stop(widget: &gtk4::Widget) -> bool {
    children(widget)
        .filter(gtk4::prelude::WidgetExt::get_visible)
        .any(|child| {
            (child.is_focusable()
                && !child.has_css_class(FALLBACK)
                && !child.is::<gtk4::ListBox>()
                && !child.is::<gtk4::FlowBox>())
                || holds_stop(&child)
        })
}

/// Judges the Tab stops around `widget` now, and again whenever it or a part of it is shown,
/// hidden, turned on or off.
pub(super) fn watch_stops(widget: &gtk4::Widget) {
    watch(widget);
    mind_stops(widget);
}

fn watch(widget: &gtk4::Widget) {
    if !widget.has_css_class(WATCHED) {
        widget.add_css_class(WATCHED);
        widget.connect_visible_notify(mind_stops);
        widget.connect_sensitive_notify(mind_stops);
    }
    children(widget).for_each(|child| watch(&child));
}

/// The one re-evaluation of the Tab stops around `widget`, from the inside out: each flow child
/// and list row ([`mind_stop`]), and each wrapping box. Tab enters a wrapping box only while the
/// box holds a stop of its own. A box of text alone is passed as a whole: a `GtkFlowBox` keeps
/// the focus when the child Tab reaches takes none, so each line would have to be a stop for
/// Tab to leave it.
pub(super) fn mind_stops(widget: &gtk4::Widget) {
    for widget in std::iter::successors(Some(widget.clone()), gtk4::Widget::parent) {
        if let Some(flow) = widget.downcast_ref::<gtk4::FlowBox>() {
            flow.set_can_focus(holds_stop(&widget));
        } else if widget.is::<gtk4::FlowBoxChild>() || widget.is::<gtk4::ListBoxRow>() {
            mind_stop(&widget);
        }
    }
}

/// Whether `row` is a fallback stop: a flow child is one while nothing in it takes Tab, and a
/// list row is one when nothing in it does and its list holds a control. A row that is
/// focusable on its own keeps that; the text rows of a list are set by
/// [`Slots::sync_text_stops`].
fn mind_stop(row: &gtk4::Widget) {
    // Only reconsider a stop we added. Text and actionable rows keep their own.
    if row.is_focusable() && !row.has_css_class(FALLBACK) {
        return;
    }
    let child = if let Some(row) = row.downcast_ref::<gtk4::ListBoxRow>() {
        row.child()
    } else {
        row.downcast_ref::<gtk4::FlowBoxChild>()
            .and_then(gtk4::FlowBoxChild::child)
    };
    let Some(child) = child else {
        return;
    };
    if holds_list(&child) {
        return;
    }
    let fallback = !takes_tab(&child)
        && (row.is::<gtk4::FlowBoxChild>() || row.parent().as_ref().is_some_and(holds_control));
    if fallback {
        row.add_css_class(FALLBACK);
    } else {
        row.remove_css_class(FALLBACK);
    }
    row.set_focusable(fallback);
}

impl TextSink {
    /// An untitled group shows no heading and its list names no heading: a heading label that
    /// sits over a framed list is the title of that list.
    pub(super) fn label_group(label: &gtk4::Label) {
        if label.accessible_role() != gtk4::AccessibleRole::Heading {
            return;
        }
        let Some(list) = label
            .next_sibling()
            .and_downcast::<gtk4::Frame>()
            .and_then(|frame| frame.child())
        else {
            return;
        };
        let titled = !label.text().is_empty();
        label.set_visible(titled);
        if titled {
            list.update_relation(&[gtk4::accessible::Relation::LabelledBy(
                &[label.upcast_ref()],
            )]);
        } else {
            list.reset_relation(gtk4::AccessibleRelation::LabelledBy);
        }
    }

    pub(super) fn set(&self, text: &str) {
        match self {
            Self::Label(label) => {
                label.set_text(text);
                Self::label_group(label);
            }
            Self::Row(label, control) => {
                label.set_text(text);
                // A title with no text names nothing: it is no mnemonic target, and a reader
                // that follows the relation would hear an empty name.
                if text.is_empty() {
                    label.set_mnemonic_widget(None::<&gtk4::Widget>);
                } else {
                    label.set_mnemonic_widget(Some(control));
                }
                // The title is the one name: the relation, never a `Label` property beside it.
                // A colour picker's inner button is the focus stop, so it carries the relation too.
                let inner = crate::preferences::widgets::colour_button(control);
                for named in
                    std::iter::once(control.upcast_ref::<gtk4::Widget>()).chain(inner.as_ref())
                {
                    named.reset_property(gtk4::AccessibleProperty::Label);
                    if text.is_empty() {
                        named.reset_relation(gtk4::AccessibleRelation::LabelledBy);
                    } else {
                        named.update_relation(&[gtk4::accessible::Relation::LabelledBy(&[
                            label.upcast_ref()
                        ])]);
                    }
                }
            }
            Self::Fold(fold) => {
                fold.title.set_text(text);
                // The header is named by the title alone: the summary describes it.
                fold.toggle
                    .update_property(&[gtk4::accessible::Property::Label(text)]);
            }
            Self::Titled(label, root) => {
                label.set_text(text);
                label.set_visible(!text.is_empty());
                name_control(root, text);
            }
            Self::Button(button) => {
                // A link keeps its caption in a box with the arrow after it;
                // a glyph button puts the glyph before the caption.
                let caption = match button.child().and_downcast::<gtk4::Box>() {
                    Some(content) => content
                        .first_child()
                        .and_downcast::<gtk4::Label>()
                        .or_else(|| content.last_child().and_downcast::<gtk4::Label>()),
                    None => None,
                };
                // A button that draws a glyph of its own keeps it: an empty text shows nothing.
                let glyph = text.is_empty()
                    && button.child().is_some_and(|child| {
                        !child.is::<gtk4::Label>() && !child.is::<gtk4::Box>()
                    });
                if let Some(label) = &caption {
                    label.set_text(text);
                } else if !glyph {
                    button.set_label(text);
                    if let Some(label) = button.child().and_downcast::<gtk4::Label>() {
                        label.set_wrap_mode(gtk4::pango::WrapMode::Word);
                    }
                }
                // The label of a plain button keeps the wrap the factory gave it, so a long
                // caption never sets the window's minimum width; a glyph caption stays on a line.
                if let Some(label) = caption {
                    label.set_wrap(false);
                }
            }
            Self::Toggle(button) => {
                if let Some(content) = button.child().and_downcast::<gtk4::Box>() {
                    if let Some(label) = content.first_child().and_downcast::<gtk4::Label>() {
                        label.set_text(text);
                    }
                } else {
                    button.set_label(text);
                    if let Some(label) = button.child().and_downcast::<gtk4::Label>() {
                        label.set_wrap(false);
                    }
                }
            }
            Self::Check(check) => {
                check.set_label(Some(text));
                // The text of a radio breaks at a word, so a narrow window never has to grow for it.
                if let Some(label) = check.last_child().and_downcast::<gtk4::Label>() {
                    label.set_wrap(true);
                    label.set_wrap_mode(gtk4::pango::WrapMode::Word);
                }
            }
            Self::Title(window) => window.set_title(Some(text)),
            Self::Name(widget) => name_control(widget, text),
            Self::Tooltip(widget) => {
                widget.set_tooltip_text(Some(text));
                name_control(widget, text);
            }
            Self::Related(widget) => widget.set_tooltip_text(Some(text)),
            Self::Entry(entry) => {
                entry.set_placeholder_text(Some(text));
                // The field is as wide as its placeholder, which is its only title.
                entry.set_width_chars(i32::try_from(text.chars().count()).unwrap_or(-1));
                name_control(entry, text);
            }
            Self::Search(search) => {
                search.set_placeholder_text(Some(text));
                name_control(search, text);
            }
            Self::Kept => {}
        }
    }

    /// The widget that carries the style class of the text role, when the text is a line of its own.
    pub(super) fn styled(&self) -> Option<gtk4::Widget> {
        match self {
            Self::Label(label) | Self::Row(label, _) | Self::Titled(label, _) => {
                Some(label.clone().upcast())
            }
            Self::Button(button) => Some(button.clone().upcast()),
            Self::Toggle(button) => Some(button.clone().upcast()),
            Self::Check(check) => Some(check.clone().upcast()),
            Self::Title(_)
            | Self::Fold(_)
            | Self::Name(_)
            | Self::Tooltip(_)
            | Self::Related(_)
            | Self::Entry(_)
            | Self::Search(_)
            | Self::Kept => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use tessera_ui_linux_test_support::gtk::audit::stop_labels;

    use super::*;

    fn wrap() -> (gtk4::FlowBox, Slots) {
        let flow = gtk4::FlowBox::builder().focusable(false).build();
        (flow.clone(), Slots::Wrap(flow))
    }

    fn column() -> (gtk4::Box, Slots) {
        let column = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        (column.clone(), Slots::Flow(column))
    }

    /// Places `widget` after the others, as a realized child is placed.
    fn put(slots: &Slots, widget: &impl IsA<gtk4::Widget>) -> gtk4::Widget {
        let after = match slots {
            Slots::Flow(flow) => flow.last_child(),
            _ => None,
        };
        slots.put(
            Slot::Content,
            widget.upcast_ref(),
            after.as_ref(),
            usize::MAX,
            false,
        )
    }

    /// `"before"`, `middle` and `"after"` in a window.
    fn window_around(middle: &impl IsA<gtk4::Widget>) -> gtk4::Window {
        let column = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        column.append(&gtk4::Button::with_label("before"));
        column.append(middle);
        column.append(&gtk4::Button::with_label("after"));
        let window = gtk4::Window::builder().child(&column).build();
        window.present();
        window
    }

    /// Tab meets `expected` all the way through, and Shift+Tab the same the other way round.
    fn assert_stops(window: &gtk4::Window, expected: &[&str], when: &str) {
        while gtk4::glib::MainContext::default().iteration(false) {}
        let mut expected = expected.to_vec();
        assert_eq!(
            stop_labels(window, gtk4::DirectionType::TabForward),
            expected,
            "Tab, {when}"
        );
        expected.reverse();
        assert_eq!(
            stop_labels(window, gtk4::DirectionType::TabBackward),
            expected,
            "Shift+Tab, {when}"
        );
    }

    /// For a cell of text that is a stop: Tab meets `expected`, and Shift+Tab gets all the way
    /// back. It may pass over a later cell, because a `GtkFlowBox` is entered backwards at the
    /// last cell that had the focus.
    fn assert_no_trap(window: &gtk4::Window, expected: &[&str], when: &str) {
        while gtk4::glib::MainContext::default().iteration(false) {}
        assert_eq!(
            stop_labels(window, gtk4::DirectionType::TabForward),
            expected,
            "Tab, {when}"
        );
        let back = stop_labels(window, gtk4::DirectionType::TabBackward);
        assert_eq!(
            (back.first(), back.last()),
            (Some(&"after".to_owned()), Some(&"before".to_owned())),
            "Shift+Tab, {when}: {back:?}"
        );
    }

    fn live(test: &str, body: impl FnOnce() + Send + std::panic::UnwindSafe + 'static) {
        if crate::preferences::display_available(test) {
            gtk4::test_synced(body);
        }
    }

    /// A wrapping box is passed while it holds text alone, and its stops follow each control
    /// that arrives, goes, is hidden or is off.
    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn a_wrapping_box_keeps_its_stops_as_its_controls_change() {
        live(
            "a_wrapping_box_keeps_its_stops_as_its_controls_change",
            || {
                let (flow, items) = wrap();
                let (line, parts) = column();
                put(&parts, &gtk4::Label::new(Some("Alt")));
                put(&items, &line);
                let window = window_around(&flow);
                assert_stops(&window, &["before", "after"], "text alone");

                let keep = gtk4::Button::with_label("keep");
                put(&items, &keep);
                let copy = gtk4::Button::with_label("copy");
                put(&parts, &copy);
                let both = ["before", "copy", "keep", "after"];
                let one = ["before", "Alt", "keep", "after"];
                assert_stops(&window, &both, "a control arrives");
                parts.take(Slot::Content, copy.upcast_ref());
                assert_no_trap(&window, &one, "the control goes");
                put(&parts, &copy);
                assert_no_trap(&window, &both, "it comes back");
                copy.set_visible(false);
                assert_no_trap(&window, &one, "it is hidden");
                copy.set_visible(true);
                assert_no_trap(&window, &both, "it is shown");
                copy.set_sensitive(false);
                assert_no_trap(&window, &one, "it is off");
                copy.set_sensitive(true);
                assert_no_trap(&window, &both, "it is on");
                keep.set_visible(false);
                assert_stops(
                    &window,
                    &["before", "copy", "after"],
                    "a whole child is hidden",
                );
                copy.set_visible(false);
                assert_stops(&window, &["before", "after"], "no control is shown");
                window.destroy();
            },
        );
    }

    /// The segments of a filter: a wrapping box in a child of another, filled after it is placed.
    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn a_nested_wrapping_box_adds_no_stop() {
        live("a_nested_wrapping_box_adds_no_stop", || {
            let (flow, items) = wrap();
            let (segments, inner) = wrap();
            put(&items, &segments);
            put(&inner, &gtk4::Button::with_label("All"));
            let window = window_around(&flow);
            assert_stops(&window, &["before", "All", "after"], "a nested box");
            window.destroy();
        });
    }

    /// A card the user presses is a focusable box: one stop, and Tab leaves it.
    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn a_card_in_a_wrapping_box_is_one_stop() {
        live("a_card_in_a_wrapping_box_is_one_stop", || {
            let (flow, items) = wrap();
            let card = gtk4::Box::builder().focusable(true).build();
            card.append(&gtk4::Label::new(Some("card")));
            put(&items, &card);
            let window = window_around(&flow);
            assert_stops(&window, &["before", "card", "after"], "a card");
            window.destroy();
        });
    }

    /// A list row moves Tab on only when it takes the focus or a control in it does.
    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn a_list_keeps_its_stops_as_a_control_is_hidden() {
        live("a_list_keeps_its_stops_as_a_control_is_hidden", || {
            let list = gtk4::ListBox::builder()
                .selection_mode(gtk4::SelectionMode::None)
                .focusable(false)
                .build();
            let rows = Slots::Rows(list.clone());
            let (line, parts) = column();
            put(&parts, &gtk4::Label::new(Some("Alt")));
            let copy = gtk4::Button::with_label("copy");
            put(&parts, &copy);
            put(&rows, &line);
            put(&rows, &gtk4::Button::with_label("keep"));
            let window = window_around(&list);
            let both = ["before", "copy", "keep", "after"];
            assert_stops(&window, &both, "two controls");
            copy.set_visible(false);
            assert_stops(
                &window,
                &["before", "Alt", "keep", "after"],
                "one is hidden",
            );
            copy.set_visible(true);
            assert_stops(&window, &both, "it is shown");
            line.set_visible(false);
            assert_stops(&window, &["before", "keep", "after"], "its row is hidden");
            window.destroy();
        });
    }
}
